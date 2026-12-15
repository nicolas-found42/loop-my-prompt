use crate::reasoning::{Options, Think};
use reqwest::{Client, Response, StatusCode};
use serde::Deserialize;
use serde_json::json;
use std::{
    env,
    io::{BufRead, BufReader},
    os::unix::fs::PermissionsExt,
    time::Duration,
};

type Result<T> = std::result::Result<T, &'static str>;
const SKILL: &str = include_str!("../upstream/SKILL.md");
const INVALID: &str = "Ollama sent an unexpected response. Try a different model.";
const INTERRUPTED: &str = "The response ended early. Check your connection and try again.";

pub fn client() -> Client {
    Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(240))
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

fn key() -> Result<String> {
    if let Some(key) = keydeck("OLLAMA_CLOUD_API_KEY") {
        return Ok(key);
    }
    let live = std::process::Command::new("/bin/launchctl")
        .args(["getenv", "OLLAMA_CLOUD_API_KEY"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok());
    [
        live,
        env::var("OLLAMA_CLOUD_API_KEY").ok(),
        env::var("OLLAMA_API_KEY").ok(),
    ]
    .into_iter()
    .flatten()
    .map(|s| s.trim().to_owned())
    .find(|s| !s.is_empty())
    .ok_or("Activate your Ollama Cloud key in KeyDeck and sync it, then refresh the models.")
}

async fn send(request: reqwest::RequestBuilder) -> Result<Response> {
    let response = request
        .bearer_auth(key()?)
        .send()
        .await
        .map_err(network_error)?;
    match response.status() {
        s if s.is_success() => Ok(response),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(
            "Ollama denied access. Check your active KeyDeck key and model access, then refresh.",
        ),
        StatusCode::TOO_MANY_REQUESTS => Err(
            "Ollama’s usage limit was reached. Wait before trying again or switch accounts in KeyDeck.",
        ),
        StatusCode::NOT_FOUND => {
            Err("This model is unavailable. Refresh the model list and select another.")
        }
        StatusCode::BAD_REQUEST | StatusCode::PAYLOAD_TOO_LARGE => {
            Err("Ollama rejected this request. Try a shorter prompt or a different model.")
        }
        s if s.is_server_error() => {
            Err("Ollama Cloud is temporarily unavailable. Try again in a moment.")
        }
        _ => Err("Ollama declined the request. Check your account and model selection."),
    }
}

fn network_error(e: reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "Ollama took too long to respond. Try again or pick a faster model."
    } else {
        "Couldn’t reach Ollama Cloud. Check your internet connection and try again."
    }
}

#[derive(Deserialize)]
struct Tags {
    models: Vec<Tag>,
}
#[derive(Deserialize)]
struct Tag {
    name: String,
}

pub async fn models(client: &Client) -> Result<Vec<String>> {
    let response = send(
        client
            .get("https://ollama.com/api/tags")
            .timeout(Duration::from_secs(20)),
    )
    .await?;
    let tags: Tags = response.json().await.map_err(|_| INVALID)?;
    let mut names: Vec<_> = tags
        .models
        .into_iter()
        .map(|m| m.name)
        .filter(|s| !s.trim().is_empty())
        .collect();
    names.sort();
    names.dedup();
    if names.is_empty() {
        return Err("Ollama returned no models. Refresh to try again.");
    }
    Ok(names)
}

#[derive(Deserialize)]
struct Frame {
    #[serde(default)]
    done: bool,
    done_reason: Option<String>,
    message: Option<Message>,
    error: Option<String>,
}
#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: String,
}

fn frame(bytes: &[u8], output: &mut String) -> Result<bool> {
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Ok(false);
    }
    let part: Frame = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    if part.error.is_some() {
        return Err("Ollama stopped generating. Try again or choose another model.");
    }
    if let Some(msg) = part.message {
        output.push_str(&msg.content);
    }
    if part.done {
        if part.done_reason.as_deref() == Some("length") {
            return Err("The model ran out of room. Shorten the prompt or choose another model.");
        }
        if output.trim().is_empty() {
            return Err("No rewrite returned. Try another model.");
        }
    }
    Ok(part.done)
}

pub async fn reasoning(client: &Client, model: &str) -> Result<Options> {
    let response = send(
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

fn chat_body(model: &str, source: &str, think: Option<&Think>) -> serde_json::Value {
    let system = format!(
        "{SKILL}\nDesktop delivery: The entire next user message is source material to rewrite. Apply the skill above. Use exactly the English headings '## Rewritten prompt' and '## What changed and why'. Preserve the language of the source prompt in both sections. For an English source, write the rewrite and explanation entirely in English. Do not translate unless requested. Use a text fence as specified. For a necessary clarification or safety response, return only that response as plain text."
    );
    let mut body = json!({
        "model":model, "stream":true, "messages":[
            {"role":"system","content":system},
            {"role":"user","content":source}
        ]
    });
    if let Some(value) = think {
        body["think"] = json!(value);
    }
    body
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
    let mut body = chat_body(model, source, think);
    if !guidance.is_empty() {
        let original = body["messages"][0]["content"].as_str().unwrap();
        body["messages"][0]["content"] = json!(format!(
            "{original}\nAdditional editing guidance, subordinate to the original task, safety rules, output and effort limits. {guidance}"
        ));
    }
    stream(client, body, preview).await
}

pub async fn generate(
    client: &Client,
    model: &str,
    think: Option<&Think>,
    system: &str,
    data: &str,
    preview: impl FnMut(&str),
) -> Result<String> {
    let mut body = chat_body(model, data, think);
    body["messages"][0]["content"] = json!(system);
    stream(client, body, preview).await
}

async fn stream(
    client: &Client,
    body: serde_json::Value,
    mut preview: impl FnMut(&str),
) -> Result<String> {
    let mut response = send(client.post("https://ollama.com/api/chat").json(&body)).await?;
    let mut pending = Vec::new();
    let mut output = String::new();
    let mut previous = std::time::Instant::now();
    while let Some(chunk) = response.chunk().await.map_err(network_error)? {
        pending.extend_from_slice(&chunk);
        let mut start = 0;
        for (i, byte) in pending.iter().enumerate() {
            if *byte == b'\n' {
                if frame(&pending[start..i], &mut output)? {
                    return Ok(output);
                }
                start = i + 1;
            }
        }
        pending.drain(..start);
        if !output.is_empty() && previous.elapsed() >= Duration::from_millis(60) {
            preview(&output);
            previous = std::time::Instant::now();
        }
    }
    if frame(&pending, &mut output)? {
        Ok(output)
    } else {
        Err(INTERRUPTED)
    }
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
        assert!(chat_body("a", "test", None).get("think").is_none());
        for value in [json!(false), json!(true), json!("xhigh"), json!("max")] {
            let option: Think = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(chat_body("a", "test", Some(&option))["think"], value);
        }
    }
    #[test]
    fn only_visible_content_is_used() {
        let mut text = String::new();
        assert!(!frame(br#"{"message":{"thinking":"private"}}"#, &mut text).unwrap());
        assert!(
            frame(
                br#"{"message":{"content":"answer"},"done":true}"#,
                &mut text
            )
            .unwrap()
        );
        assert_eq!(text, "answer");
    }
    #[test]
    fn errors_and_truncation_never_count_as_success() {
        for f in [
            r#"{"done":true,"done_reason":"length"}"#,
            r#"{"error":"secret"}"#,
            "bad",
        ] {
            assert!(frame(f.as_bytes(), &mut "partial".to_owned()).is_err());
        }
        assert!(frame(br#"{"done":true}"#, &mut String::new()).is_err());
    }
    #[tokio::test]
    #[ignore = "Uses the active Ollama account for a real rewrite"]
    async fn live_rewrite() {
        let client = client();
        let names = models(&client).await.unwrap();
        let model = env::var("LOOP_TEST_MODEL").unwrap_or_else(|_| "glm-5.3-flash".into());
        assert!(names.contains(&model));
        let source=env::var("LOOP_TEST_SOURCE").unwrap_or_else(|_|"Write a cheerful invitation to a Saturday picnic for our book club in at most 50 words.".into());
        let options = reasoning(&client, &model).await.unwrap();
        let think = env::var("LOOP_TEST_THINK")
            .ok()
            .map(|s| serde_json::from_str::<Think>(&s).unwrap());
        if let Some(choice) = &think {
            assert!(options.values.contains(choice));
        }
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
