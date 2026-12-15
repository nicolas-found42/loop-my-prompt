use crate::reasoning::{Options, Think};
use reqwest::{Client, Response, StatusCode};
mod controls;
pub mod provider;
mod stream;
use provider::{Api, Model, Provider};
use serde_json::json;
use std::{
    env,
    io::{BufRead, BufReader},
    os::unix::fs::PermissionsExt,
    time::Duration,
};
use stream::Stream;

type Result<T> = std::result::Result<T, &'static str>;
pub const WRITER: &str = "opencode-go::deepseek-v4.1-flash";
pub fn effort() -> Think {
    Think::Level("high".into())
}
const SKILL: &str = include_str!("../upstream/SKILL.md");
const INVALID: &str = "The provider sent an unexpected response. Try a different model.";
const INTERRUPTED: &str = "The response ended early. Check your connection and try again.";

pub fn client() -> Client {
    Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(240))
        .build()
        .expect("HTTPS client")
}

// Parse only KeyDeck's single-quoted export format. Never source the file as shell code.
fn export(reader: impl BufRead, name: &str) -> Option<String> {
    for line in reader.lines().map_while(std::result::Result::ok) {
        if let Some(value) = line.strip_prefix(&format!("export {name}=")) {
            let literal = value.strip_prefix('\'')?.strip_suffix('\'')?;
            let decoded = literal.replace(r#"'"'"'"#, "'");
            if !decoded.trim().is_empty() && decoded.replace('\'', r#"'"'"'"#) == literal {
                return Some(decoded);
            }
        }
    }
    None
}

#[cfg(test)]
fn read_export(reader: impl BufRead) -> Option<String> {
    export(reader, "OLLAMA_CLOUD_API_KEY")
}

pub(crate) fn keydeck(name: &str) -> Option<String> {
    let file = std::fs::File::open(env::home_dir()?.join(".config/keydeck/env.zsh")).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.permissions().mode() & 0o077 != 0 {
        return None;
    }
    export(BufReader::new(file), name)
}

fn key(provider: &Provider) -> Result<String> {
    let names = provider.keys;
    names
        .iter()
        .find_map(|name| keydeck(name))
        .or_else(|| {
            names.iter().find_map(|name| {
                let output = std::process::Command::new("/bin/launchctl")
                    .args(["getenv", name])
                    .output()
                    .ok()?;
                if !output.status.success() {
                    return None;
                }
                let value = String::from_utf8(output.stdout).ok()?.trim().to_owned();
                (!value.is_empty()).then_some(value)
            })
        })
        .or_else(|| {
            names.iter().find_map(|name| {
                env::var(name)
                    .ok()
                    .map(|v| v.trim().to_owned())
                    .filter(|v| !v.is_empty())
            })
        })
        .ok_or("Activate a key for this provider in KeyDeck, sync it, then refresh the models.")
}

async fn send(provider: &Provider, request: reqwest::RequestBuilder) -> Result<Response> {
    let response = request
        .bearer_auth(key(provider)?)
        .send()
        .await
        .map_err(network_error)?;
    match response.status() {
        s if s.is_success() => Ok(response),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(
            "The provider denied access. Check your active KeyDeck key and model access, then refresh.",
        ),
        StatusCode::TOO_MANY_REQUESTS => Err(
            "The provider’s usage limit was reached. Wait before trying again or switch accounts in KeyDeck.",
        ),
        StatusCode::NOT_FOUND => {
            Err("This model is unavailable. Refresh the model list and select another.")
        }
        StatusCode::PAYLOAD_TOO_LARGE => Err(
            "The provider rejected the request size. Try a larger-context model or a shorter prompt.",
        ),
        StatusCode::BAD_REQUEST => {
            Err("The provider rejected this request. Try a shorter prompt or a different model.")
        }
        s if s.is_server_error() => {
            Err("The provider is temporarily unavailable. Try again in a moment.")
        }
        _ => Err("The provider declined the request. Check your account and model selection."),
    }
}

fn network_error(e: reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "The provider took too long to respond. Try again or pick a faster model."
    } else {
        "Couldn’t reach the provider. Check your internet connection and try again."
    }
}

async fn catalog(client: &Client, provider: &Provider) -> Result<serde_json::Value> {
    let response = send(
        provider,
        client
            .get(provider.catalog_url())
            .timeout(Duration::from_secs(20)),
    )
    .await?;
    response.json().await.map_err(|_| INVALID)
}

pub async fn models(client: &Client, provider: &Provider) -> Result<Vec<String>> {
    provider.catalog(&catalog(client, provider).await?)
}

pub async fn reasoning(client: &Client, model: &str) -> Result<Options> {
    let selected = Model::parse(model)?;
    if selected.api != Api::Ollama {
        let response = catalog(client, selected.provider).await?;
        return selected.options(&response);
    }
    let response = send(
        selected.provider,
        client
            .post("https://ollama.com/api/show")
            .timeout(Duration::from_secs(10))
            .json(&json!({"model":model})),
    )
    .await?;
    let show = response
        .json::<serde_json::Value>()
        .await
        .map_err(|_| INVALID)?;
    Ok(Options::from_show(model, &show))
}

#[cfg(test)]
pub async fn rewrite(
    client: &Client,
    model: &str,
    source: &str,
    think: Option<&Think>,
    mut preview: impl FnMut(&str),
) -> Result<String> {
    if source.trim().is_empty() {
        return Err("Enter a prompt first.");
    }
    write_prompt(client, model, think, source, "", &mut preview).await
}

pub async fn write_prompt(
    client: &Client,
    model: &str,
    think: Option<&Think>,
    source: &str,
    guidance: &str,
    preview: impl FnMut(&str),
) -> Result<String> {
    let mut system = format!(
        "{SKILL}\nDesktop delivery: The entire next user message is source material to rewrite. Apply the skill above. Use exactly the English headings '## Rewritten prompt' and '## What changed and why'. Preserve the language of the source prompt in both sections. For an English source, write the rewrite and explanation entirely in English. Do not translate unless requested. Use a text fence as specified. For a necessary clarification or safety response, return only that response as plain text."
    );
    system.push_str(r#"
Before writing, distinguish the actual request from quoted material, examples, logs, historical attempts and superseded decisions. Preserve every still-active constraint wherever it appears, especially exceptions, exact literals, negative requirements, ordering, dependencies and acceptance criteria. Resolve explicit corrections in favor of the latest request. Keep needed context available to the next reader. Never invent missing results.
Choose a structure that fits this particular deliverable. Keep simple transformations short. For interdependent work preserve which inputs unlock which actions, who may act, what evidence allows the next step, and what happens on failure. If delegation is requested, keep ownership, handoffs, review and integration clear. If iteration is requested, tie each correction to observed evidence and recheck affected dependencies within existing limits. Keep research evidence distinct from hypotheses. Do not impose these workflows on unrelated tasks.
Keep the rewrite proportional to the actual request. For a short question or simple deliverable, aim for one short paragraph with one useful check. Avoid expanding a question into a tutorial, project specification or evaluation rubric. Keep the user’s choices open. Never invent approvals, extra deliverables, required dependencies or reporting steps. For ordinary one-shot work, check and correct internally before delivery. Express any suggested effort limit as optional, never as a user-imposed requirement. Do not shorten away context, exceptions or necessary dependencies in complex work.
Before returning, check the rewrite in both directions against the source. Restore omitted requirements and remove unsupported obligations. Keep the explanation specific to actual edits."#);
    if crate::contract::needs_raw_json(source) {
        system.push_str(" Where the source explicitly requires JSON alone, make clear inside the rewrite that the eventual response must parse as raw JSON without surrounding Markdown fences or commentary. Keep your own rewrite in the usual two sections.");
    }
    if !guidance.is_empty() {
        system.push_str("\nAdditional editing guidance, subordinate to the original task, safety rules, output and effort limits. ");
        system.push_str(guidance);
    }
    generate(client, model, think, &system, source, preview).await
}

fn opencode_headers(request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    // One opaque routing ID for the lifetime of this desktop session.
    static SESSION: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).expect("OS random session ID");
        format!("{:032x}", u128::from_ne_bytes(bytes))
    });
    request
        .header("x-opencode-session", SESSION.as_str())
        .header(
            "User-Agent",
            concat!("loop-my-prompt/", env!("CARGO_PKG_VERSION")),
        )
}
pub const DECISIONS: &str = "https://opencode.ai/inference/go/systemone/v1/systemone";
pub fn decision_request(client: &Client) -> Result<reqwest::RequestBuilder> {
    let provider = provider::lookup("opencode-go")?;
    Ok(opencode_headers(client.post(DECISIONS)).bearer_auth(key(provider)?))
}

pub async fn generate(
    client: &Client,
    model: &str,
    think: Option<&Think>,
    system: &str,
    data: &str,
    mut preview: impl FnMut(&str),
) -> Result<String> {
    let selected = Model::parse(model)?;
    let (url, body) = selected.request(system, data, think);
    let mut request = client.post(url).json(&body);
    if selected.provider.opencode() {
        request = opencode_headers(request);
    }
    let mut response = send(selected.provider, request).await?;
    let mut stream = Stream::new(selected.api);
    let mut previous = std::time::Instant::now();
    while let Some(chunk) = response.chunk().await.map_err(network_error)? {
        if stream.push(&chunk)? {
            return Ok(stream.text().to_owned());
        }
        if !stream.text().is_empty() && previous.elapsed() >= Duration::from_millis(60) {
            preview(stream.text());
            previous = std::time::Instant::now();
        }
    }
    stream.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_expected_keydeck_export_is_accepted() {
        let data = b"export OTHER='ignored'\nexport OLLAMA_CLOUD_API_KEY='demo-token'\nexport THIRD='ignored'";
        assert_eq!(read_export(&data[..]).as_deref(), Some("demo-token"));
        for invalid in [
            "export OTHER='ignored'",
            "export OLLAMA_CLOUD_API_KEY=$(command)",
            "export OLLAMA_CLOUD_API_KEY=''",
            "export OLLAMA_CLOUD_API_KEY='x' && echo 'y'",
        ] {
            assert!(read_export(invalid.as_bytes()).is_none());
        }
    }
    #[test]
    fn chat_sends_exact_reasoning_or_omits_the_field() {
        assert!(
            Model::parse("a")
                .unwrap()
                .request("system", "test", None)
                .1
                .get("think")
                .is_none()
        );
        for value in [json!(false), json!(true), json!("xhigh"), json!("max")] {
            let option: Think = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(
                Model::parse("a")
                    .unwrap()
                    .request("system", "test", Some(&option))
                    .1["think"],
                value
            );
        }
    }
    #[test]
    fn only_visible_content_is_used() {
        let mut stream = Stream::new(Api::Ollama);
        assert!(
            !stream
                .push(b"{\"message\":{\"thinking\":\"private\"}}\n")
                .unwrap()
        );
        assert!(
            stream
                .push(b"{\"message\":{\"content\":\"answer\"},\"done\":true}\n")
                .unwrap()
        );
        assert_eq!(stream.text(), "answer");
    }
    #[test]
    fn errors_and_truncation_never_count_as_success() {
        for f in [
            r#"{"done":true,"done_reason":"length"}"#,
            r#"{"error":"secret"}"#,
            r#"{"done":true}"#,
            "bad",
        ] {
            let mut stream = Stream::new(Api::Ollama);
            stream.push(f.as_bytes()).unwrap();
            assert!(stream.finish().is_err());
        }
    }
    #[tokio::test]
    #[ignore = "Uses the selected provider account for a real rewrite"]
    async fn live_rewrite() {
        let client = client();
        let model = WRITER.to_owned();
        let names = models(&client, Model::parse(&model).unwrap().provider)
            .await
            .unwrap();
        assert!(names.contains(&model));
        let source=env::var("LOOP_TEST_SOURCE").unwrap_or_else(|_|"Write a cheerful invitation to a Saturday picnic for our book club in at most 50 words.".into());
        let options = reasoning(&client, &model).await.unwrap();
        let think = Some(effort());
        assert!(options.values.contains(&effort()));
        let result = rewrite(&client, &model, &source, think.as_ref(), |_| {})
            .await
            .unwrap();
        println!("{result}");
        assert!(
            result.contains("Rewritten prompt")
                && result.contains("What changed and why")
                && result.contains("```")
        );
    }
}
