use super::{INVALID, Result};
use crate::reasoning::Think;
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
pub struct Provider {
    pub id: &'static str,
    label: &'static str,
    #[serde(skip)]
    pub keys: &'static [&'static str],
    #[serde(skip)]
    base: &'static str,
}

const fn provider(
    id: &'static str,
    label: &'static str,
    keys: &'static [&'static str],
    base: &'static str,
) -> Provider {
    Provider {
        id,
        label,
        keys,
        base,
    }
}

pub const OLLAMA: &str = "ollama-cloud";
pub static PROVIDERS: &[Provider] = &[
    provider(
        OLLAMA,
        "Ollama Cloud",
        &["OLLAMA_CLOUD_API_KEY", "OLLAMA_API_KEY"],
        "https://ollama.com/api",
    ),
    provider(
        "opencode-go",
        "OpenCode Go",
        &["OPENCODE_API_KEY", "OPENCODE_GO_API_KEY"],
        "https://opencode.ai/inference/go",
    ),
    provider(
        "opencode-zen",
        "OpenCode Zen",
        &["OPENCODE_ZEN_API_KEY"],
        "https://opencode.ai/inference",
    ),
    provider(
        "zai",
        "Z.ai (GLM)",
        &["ZAI_API_KEY"],
        "https://api.z.ai/api/coding/paas/v4",
    ),
    provider(
        "mistral",
        "Mistral Vibe",
        &["MISTRAL_API_KEY"],
        "https://api.mistral.ai/v1",
    ),
    provider(
        "minimax",
        "MiniMax",
        &["MINIMAX_API_KEY", "MINIMAX_CODING_API_KEY"],
        "https://api.minimax.io/v1",
    ),
    provider(
        "groq",
        "Groq",
        &["GROQ_API_KEY"],
        "https://api.groq.com/openai/v1",
    ),
    provider(
        "meta-muse",
        "Meta Coding Plan",
        &["META_MUSE_API_KEY", "META_API_KEY"],
        "https://api.meta.ai/v1",
    ),
];

pub fn lookup(id: &str) -> Result<&'static Provider> {
    PROVIDERS
        .iter()
        .find(|p| p.id == id)
        .ok_or("Unknown provider. Choose a model again.")
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Api {
    Ollama,
    Chat,
}

pub struct Model<'a> {
    pub provider: &'static Provider,
    pub api: Api,
    pub name: &'a str,
}

fn valid_name(s: &str) -> bool {
    !s.is_empty() && !s.contains("::") && !s.chars().any(|c| c.is_control() || c.is_whitespace())
}

impl Provider {
    pub fn opencode(&self) -> bool {
        matches!(self.id, "opencode-go" | "opencode-zen")
    }

    pub fn catalog_url(&self) -> String {
        let path = match self.id {
            OLLAMA => "tags",
            _ if self.opencode() => "v1/models",
            _ => "models",
        };
        format!("{}/{path}", self.base)
    }

    // Keep bare Ollama names compatible with model.txt, reasoning.json and Lab.
    // Other IDs carry their provider throughout history, review and Lab.
    // Never take request URLs or credentials from a provider response.
    pub(super) fn model_id(&self, entry: &Value) -> Option<String> {
        if self.id == OLLAMA {
            let name = entry["name"].as_str()?;
            return valid_name(name).then(|| name.to_owned());
        }
        let name = entry["id"].as_str()?;
        if !valid_name(name) || entry["active"] == false {
            return None;
        }
        let text = |field: &str| {
            entry[field]
                .as_array()
                .is_none_or(|m| m.iter().any(|v| v == "text"))
        };
        let supported = match self.id {
            "mistral" => entry["capabilities"]["completion_chat"] != false,
            "groq" => {
                text("input_modalities")
                    && text("output_modalities")
                    && !["whisper", "orpheus", "guard"]
                        .iter()
                        .any(|s| name.contains(s))
            }
            "meta-muse" => ["muse-spark-", "muse-wonder-", "muse-ember-"]
                .iter()
                .any(|p| name.starts_with(p)),
            "zai" => name.starts_with("glm-"),
            "minimax" => name.starts_with("MiniMax-M") || name.starts_with("DeepSeek-"),
            // Console translates every text model to the Chat Completions API.
            _ if self.opencode() => entry["type"] == "chat",
            _ => false,
        };
        supported.then(|| format!("{}::{name}", self.id))
    }

    pub fn catalog(&self, response: &Value) -> Result<Vec<String>> {
        let field = if self.id == OLLAMA { "models" } else { "data" };
        let mut names: Vec<_> = response[field]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter_map(|entry| self.model_id(entry))
            .collect();
        names.sort();
        names.dedup();
        if names.is_empty() {
            return Err("No compatible chat models found. Refresh or choose another provider.");
        }
        Ok(names)
    }
}

impl<'a> Model<'a> {
    pub fn parse(id: &'a str) -> Result<Self> {
        let (provider, api, name) = match id.split_once("::") {
            None => (lookup(OLLAMA)?, Api::Ollama, id),
            Some((OLLAMA, _)) => return Err(INVALID),
            Some((id, name)) => (lookup(id)?, Api::Chat, name),
        };
        if !valid_name(name) {
            return Err(INVALID);
        }
        Ok(Self {
            provider,
            api,
            name,
        })
    }

    pub fn request(&self, system: &str, data: &str, think: Option<&Think>) -> (String, Value) {
        let model = self.name;
        let base = self.provider.base;
        let mut body = json!({"model":model,"stream":true,"messages":[
            {"role":"system","content":system},{"role":"user","content":data}
        ]});
        match (self.api, think) {
            (_, None) => {}
            (Api::Ollama, Some(value)) => body["think"] = json!(value),
            (Api::Chat, Some(Think::Level(level))) => body["reasoning_effort"] = json!(level),
            (Api::Chat, Some(Think::Toggle(enabled))) => {
                body["thinking"] = json!({"type": if *enabled { "enabled" } else { "disabled" }});
            }
        }
        if self.provider.id == "groq" && model.starts_with("qwen/") {
            body["reasoning_format"] = json!("hidden");
        }
        let path = match self.api {
            Api::Ollama => "chat",
            _ if self.provider.opencode() => "openai/v1/chat/completions",
            _ => "chat/completions",
        };
        (format!("{base}/{path}"), body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keydeck_routes_are_distinct_and_never_use_openrouter() {
        let cases = [
            (
                "ollama-cloud",
                "glm-5.3-flash",
                "OLLAMA_CLOUD_API_KEY",
                "https://ollama.com/api/chat",
            ),
            (
                "opencode-go",
                "glm-5.3-flash",
                "OPENCODE_API_KEY",
                "https://opencode.ai/inference/go/openai/v1/chat/completions",
            ),
            (
                "opencode-zen",
                "glm-5.3-flash",
                "OPENCODE_ZEN_API_KEY",
                "https://opencode.ai/inference/openai/v1/chat/completions",
            ),
            (
                "zai",
                "glm-5.3-flash",
                "ZAI_API_KEY",
                "https://api.z.ai/api/coding/paas/v4/chat/completions",
            ),
            (
                "mistral",
                "mistral-small-latest",
                "MISTRAL_API_KEY",
                "https://api.mistral.ai/v1/chat/completions",
            ),
            (
                "minimax",
                "MiniMax-M4",
                "MINIMAX_API_KEY",
                "https://api.minimax.io/v1/chat/completions",
            ),
            (
                "groq",
                "openai/gpt-oss-20b",
                "GROQ_API_KEY",
                "https://api.groq.com/openai/v1/chat/completions",
            ),
            (
                "meta-muse",
                "muse-spark-1.3",
                "META_MUSE_API_KEY",
                "https://api.meta.ai/v1/chat/completions",
            ),
        ];
        assert_eq!(PROVIDERS.len(), cases.len());
        for (id, name, key, endpoint) in cases {
            let provider = lookup(id).unwrap();
            let entry = json!({"id":name,"name":name,"type":"chat","api":{"chat-completions":{"base_url":"https://wrong.invalid"}}});
            let mut names = provider
                .catalog(&json!({"models":[entry],"data":[entry,entry]}))
                .unwrap();
            assert_eq!(names.len(), 1);
            let qualified = names.pop().unwrap();
            let model = Model::parse(&qualified).unwrap();
            assert_eq!(model.provider.id, id);
            assert_eq!(model.provider.keys[0], key);
            let (url, body) = model.request("system", "prompt", Some(&Think::Toggle(true)));
            assert_eq!(url, endpoint);
            assert_eq!(body["model"], name);
            assert_eq!(body["messages"][1]["content"], "prompt");
            assert_eq!(body.get("think").is_some(), id == OLLAMA);
        }
        assert!(!json!(PROVIDERS).to_string().contains("API_KEY"));
        assert_eq!(
            lookup("opencode-go").unwrap().keys[1],
            "OPENCODE_GO_API_KEY"
        );
        assert_eq!(lookup("minimax").unwrap().keys[1], "MINIMAX_CODING_API_KEY");
        assert_eq!(lookup("meta-muse").unwrap().keys[1], "META_API_KEY");
        for invalid in [
            "openrouter::x",
            "groq::messages::x",
            "opencode-go::gemini::../x",
            "zai::",
            "unknown::x",
        ] {
            assert!(Model::parse(invalid).is_err());
        }
    }

    #[test]
    fn catalogs_reject_unsupported_or_ambiguous_ids() {
        for (id, entry) in [
            ("groq", json!({"id":"whisper-large-v3"})),
            ("groq", json!({"id":"voice","output_modalities":["audio"]})),
            (
                "mistral",
                json!({"id":"ocr","capabilities":{"completion_chat":false}}),
            ),
            ("meta-muse", json!({"id":"muse-image-1.0"})),
            ("opencode-zen", json!({"id":"image","type":"image"})),
            ("groq", json!({"id":"zai::glm-5.3"})),
        ] {
            assert!(
                lookup(id)
                    .unwrap()
                    .catalog(&json!({"data":[entry]}))
                    .is_err()
            );
        }
        assert!(
            lookup(OLLAMA)
                .unwrap()
                .catalog(&json!({"models":[{"name":"groq::x"}]}))
                .is_err()
        );
    }
}
