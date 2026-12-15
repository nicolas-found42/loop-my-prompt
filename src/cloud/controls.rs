// Model availability always comes from the provider. Prefer live settings.
// Some /models responses expose only IDs, aliases or a capability flag, so
// use the documented choices for those models, never a universal effort list.
use super::{INVALID, Result, provider::Model};
use crate::reasoning::{Options, Think};
use serde_json::Value;

fn levels(values: &[&str], default: Option<&str>) -> Options {
    Options {
        values: values.iter().map(|s| Think::Level((*s).into())).collect(),
        default: default
            .filter(|s| values.contains(s))
            .map(|s| Think::Level(s.into())),
        note: None,
    }
}

fn toggle() -> Options {
    Options {
        values: vec![Think::Toggle(false), Think::Toggle(true)],
        ..Options::default()
    }
}

fn fixed() -> Options {
    Options {
        note: Some("No reasoning controls are available for this model. It will use its default."),
        ..Options::default()
    }
}

fn advertised(entry: &Value) -> Option<Options> {
    let reasoning = &entry["capabilities"]["reasoning"];
    if *reasoning == false || reasoning["supported"] == false {
        return Some(fixed());
    }
    let efforts = &entry["reasoning_effort"];
    let list = reasoning["effort"]
        .as_array()
        .or_else(|| efforts["values"].as_array())
        .or_else(|| efforts.as_array());
    let switch = reasoning["toggle"] == true;
    if list.is_none() && !switch {
        return None;
    }
    // OpenCode's toggle adds the "none" variant. With no explicit levels,
    // Default leaves reasoning enabled and Off disables it.
    let mut values = vec![];
    if switch {
        values.push("none");
    }
    for s in list.into_iter().flatten().filter_map(Value::as_str) {
        if !s.trim().is_empty() && s != "default" && !values.contains(&s) {
            values.push(s);
        }
    }
    if values.is_empty() {
        return Some(fixed());
    }
    let default = reasoning["default"]["value"]
        .as_str()
        .or_else(|| reasoning["default"].as_str())
        .or_else(|| efforts["default"].as_str());
    Some(levels(&values, default))
}

impl Model<'_> {
    pub fn options(&self, catalog: &Value) -> Result<Options> {
        let entry = catalog["data"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .find(|m| m["id"] == self.name && self.provider.model_id(m).is_some())
            .ok_or("This model is no longer listed. Refresh the model list.")?;
        if let Some(options) = advertised(entry) {
            return Ok(options);
        }
        if self.provider.id == "groq"
            && entry["supported_features"]
                .as_array()
                .is_some_and(|features| !features.iter().any(|v| v == "reasoning"))
        {
            return Ok(fixed());
        }
        let name = self.name;
        let glm = &["low", "high", "max"];
        let standard = &["low", "medium", "high"];
        let extended = &["low", "medium", "high", "xhigh", "max"];
        Ok(match self.provider.id {
            "zai" => match name {
                "glm-5.4"
                | "glm-5.3"
                | "glm-5.3-flash"
                | "glm-5.3-flashx"
                | "glm-5.3-flashx-legal" => levels(glm, Some("max")),
                "glm-5.2" => levels(&["none", "high", "max"], Some("max")),
                "glm-5.1" | "glm-5" | "glm-5-turbo" | "glm-4.7" | "glm-4.6" | "glm-4.5"
                | "glm-4.5-air" => toggle(),
                _ => fixed(),
            },
            "mistral" => {
                // Aliases such as mistral-small-latest follow the current catalog.
                let matches = |prefix: &str| {
                    [
                        Some(name),
                        entry["name"].as_str(),
                        entry["billing_model_name"].as_str(),
                    ]
                    .into_iter()
                    .flatten()
                    .any(|s| s.starts_with(prefix))
                };
                if matches("mistral-large-4") {
                    levels(standard, Some("high"))
                } else if matches("mistral-medium-3-5") || matches("mistral-small-2603") {
                    levels(&["none", "high"], Some("none"))
                } else if matches("zai-glm-5-3")
                    || matches("zai-glm-5-4")
                    || matches("deepseek-v4-1-flash")
                {
                    levels(glm, None)
                } else {
                    fixed()
                }
            }
            "minimax" => match name {
                "MiniMax-M4" | "MiniMax-M4-Highspeed" | "MiniMax-M3.1-Flash" => {
                    levels(extended, Some("max"))
                }
                "MiniMax-M3" => toggle(),
                "DeepSeek-Flash" => levels(
                    &["none", "low", "medium", "high", "xhigh", "max"],
                    Some("high"),
                ),
                _ => fixed(),
            },
            "groq" => match name {
                "openai/gpt-oss-20b" | "openai/gpt-oss-120b" => levels(standard, Some("medium")),
                "qwen/qwen3.8-27b" => levels(&["none", "low", "medium", "high"], None),
                _ if name.contains("muse-spark-open") => {
                    levels(&["low", "medium", "high", "xhigh"], Some("xhigh"))
                }
                _ => fixed(),
            },
            "meta-muse" => {
                let max = matches!(
                    name,
                    "muse-wonder-1.0" | "muse-ember-1.0" | "muse-ember-1.1" | "muse-spark-1.3"
                );
                let default = if name.starts_with("muse-spark-") {
                    "high"
                } else {
                    "max"
                };
                let options = ["minimal", "low", "medium", "high", "xhigh", "max"];
                levels(&options[..if max { 6 } else { 5 }], Some(default))
            }
            _ => fixed(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn live_catalog_controls_override_fallbacks_and_reject_unlisted_models() {
        for provider in ["opencode-go", "opencode-zen"] {
            let id = format!("{provider}::deepseek-v4.1-flash");
            let model = Model::parse(&id).unwrap();
            let mut catalog = json!({"data":[{"type":"chat","id":model.name,"capabilities":{
                "reasoning":{"supported":true,"effort":["low","high","max"],"default":{"type":"effort","value":"high"}}
            }}]});
            let options = model.options(&catalog).unwrap();
            assert_eq!(json!(options.values), json!(["low", "high", "max"]));
            assert_eq!(json!(options.default), "high");
            catalog["data"][0]["capabilities"]["reasoning"] =
                json!({"toggle":true,"effort":["none","high","future","high",null,""]});
            assert_eq!(
                json!(model.options(&catalog).unwrap().values),
                json!(["none", "high", "future"])
            );
            catalog["data"][0]["capabilities"]["reasoning"] =
                json!({"supported":false,"effort":["high"]});
            assert!(model.options(&catalog).unwrap().values.is_empty());
            catalog["data"][0]["type"] = json!("image");
            assert!(model.options(&catalog).is_err());
        }
        let model = Model::parse("zai::glm-5.4").unwrap();
        assert!(model.options(&json!({"data":[]})).is_err());
        let catalog =
            json!({"data":[{"id":model.name,"reasoning_effort":{"values":["low","high"]}}]});
        assert_eq!(
            json!(model.options(&catalog).unwrap().values),
            json!(["low", "high"])
        );
    }

    #[test]
    fn supported_levels_and_wire_fields_are_model_specific() {
        for (id, values) in [
            ("groq::openai/gpt-oss-20b", json!(["low", "medium", "high"])),
            (
                "groq::qwen/qwen3.8-27b",
                json!(["none", "low", "medium", "high"]),
            ),
            ("groq::allam-2-7b", json!([])),
            ("mistral::mistral-large-4", json!(["low", "medium", "high"])),
            ("mistral::mistral-small-2603", json!(["none", "high"])),
            ("zai::glm-5.3-flash", json!(["low", "high", "max"])),
            ("zai::glm-4.7", json!([false, true])),
            (
                "minimax::MiniMax-M4",
                json!(["low", "medium", "high", "xhigh", "max"]),
            ),
            ("minimax::MiniMax-M3", json!([false, true])),
            (
                "meta-muse::muse-spark-1.3",
                json!(["minimal", "low", "medium", "high", "xhigh", "max"]),
            ),
            (
                "meta-muse::muse-spark-1.3-contributor",
                json!(["minimal", "low", "medium", "high", "xhigh"]),
            ),
        ] {
            let model = Model::parse(id).unwrap();
            let options = model.options(&json!({"data":[{"id":model.name}]})).unwrap();
            assert_eq!(json!(options.values), values, "{id}");
            let default = model.request("system", "text", None).1;
            assert!(default.get("reasoning_effort").is_none() && default.get("thinking").is_none());
            for choice in options.values {
                let body = model.request("system", "text", Some(&choice)).1;
                assert!(body.get("think").is_none());
                match choice {
                    Think::Level(level) => assert_eq!(body["reasoning_effort"], level),
                    Think::Toggle(on) => assert_eq!(
                        body["thinking"]["type"],
                        if on { "enabled" } else { "disabled" }
                    ),
                }
            }
        }
    }

    #[test]
    fn mistral_aliases_follow_live_capabilities() {
        let model = Model::parse("mistral::mistral-vibe-cli-fast").unwrap();
        let mut catalog = json!({"data":[{"id":model.name,"name":"mistral-small-2603","capabilities":{"reasoning":true}}]});
        assert_eq!(
            json!(model.options(&catalog).unwrap().values),
            json!(["none", "high"])
        );
        catalog["data"][0]["capabilities"]["reasoning"] = json!(false);
        assert!(model.options(&catalog).unwrap().values.is_empty());
    }
}
