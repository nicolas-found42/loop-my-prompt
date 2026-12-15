use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, fs, io, path::Path};

// The wire type matters. Off is false, never the string "false".
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum Think {
    Toggle(bool),
    Level(String),
}

#[derive(Default, Serialize)]
pub struct Options {
    pub values: Vec<Think>,
    pub default: Option<Think>,
    pub note: Option<&'static str>,
}

impl Options {
    pub fn from_show(model: &str, show: &Value) -> Self {
        let mut result = Self::default();
        let thinking = &show["thinking"];
        if let Some(raw) = thinking["values"].as_array() {
            for value in raw {
                if let Ok(option) = serde_json::from_value::<Think>(value.clone())
                    && !matches!(&option,Think::Level(name) if name.trim().is_empty())
                    && !result.values.contains(&option)
                {
                    result.values.push(option);
                }
            }
            result.default = serde_json::from_value(thinking["default"].clone())
                .ok()
                .filter(|v| result.values.contains(v));
        }
        let can_think = show["capabilities"]
            .as_array()
            .is_some_and(|caps| caps.iter().any(|v| v == "thinking"));
        if result.values.is_empty() {
            // Live Ollama Cloud checks verified both boolean controls on Ergo, which
            // currently advertises the capability without listing its values.
            if model == "ergo" && thinking.is_null() && can_think {
                result.values = vec![Think::Toggle(false), Think::Toggle(true)];
                result.default = Some(Think::Toggle(true));
            } else {
                result.note = Some(if can_think {
                    "Ollama lists reasoning support but no adjustable settings. The model controls reasoning."
                } else {
                    "Ollama lists no reasoning controls for this model."
                });
            }
        } else if result.values.len() == 1 {
            result.default = Some(result.values[0].clone());
            result.note = Some(if result.default == Some(Think::Toggle(false)) {
                "This model does not support reasoning."
            } else {
                "Ollama offers only this setting for this model."
            });
        }
        result
    }
}

#[derive(Default)]
pub struct Preferences {
    overrides: BTreeMap<String, Think>,
    active: Option<(String, Options)>,
    pub revision: u64,
}

impl Preferences {
    pub fn load(path: Option<&Path>) -> Self {
        let overrides = path
            .and_then(|p| fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            overrides,
            ..Self::default()
        }
    }
    pub fn begin(&mut self, revision: u64) {
        self.revision = revision;
        self.active = None;
    }
    pub fn supports(&self, model: &str, think: &Think) -> bool {
        self.active
            .as_ref()
            .is_some_and(|(name, options)| name == model && options.values.contains(think))
    }
    pub fn activate(&mut self, model: &str, options: Options) -> Option<&Think> {
        self.active = Some((model.to_string(), options));
        self.overrides
            .get(model)
            .filter(|v| self.supports(model, v))
    }
    pub fn remember(
        &mut self,
        model: String,
        think: Option<Think>,
        file: Option<&Path>,
    ) -> io::Result<()> {
        if let Some(v) = think {
            if !self.supports(&model, &v) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            self.overrides.insert(model, v);
        } else {
            self.overrides.remove(&model);
        }
        let file = file.ok_or(io::ErrorKind::NotFound)?;
        fs::create_dir_all(file.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        let temp = file.with_extension("json.tmp");
        fs::write(&temp, serde_json::to_vec(&self.overrides)?)?;
        fs::rename(temp, file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn honor_exact_values_order_and_false_default() {
        let options = Options::from_show(
            "any",
            &json!({"thinking":{"values":[false,true,"low","xhigh","futureLevel","low",4,null,""],"default":false}}),
        );
        assert_eq!(
            json!(options.values),
            json!([false, true, "low", "xhigh", "futureLevel"])
        );
        assert_eq!(options.default, Some(Think::Toggle(false)));
    }
    #[test]
    fn no_guesses_for_missing_or_fixed_options() {
        let caps = json!({"capabilities":["thinking"]});
        assert!(
            Options::from_show("mistral-large-4", &caps)
                .values
                .is_empty()
        );
        assert!(Options::from_show("unknown", &caps).values.is_empty());
        assert_eq!(
            json!(Options::from_show("ergo", &caps).values),
            json!([false, true])
        );
        let fixed = Options::from_show(
            "ergo",
            &json!({"capabilities":["thinking"],"thinking":{"values":[false]}}),
        );
        assert_eq!(fixed.default, Some(Think::Toggle(false)));
        assert!(fixed.note.is_some());
    }
    #[test]
    fn preferences_are_validated_on_model_and_metadata_changes() {
        let path = std::env::temp_dir().join(format!("loop-test-{}.json", std::process::id()));
        let mut prefs = Preferences::default();
        let options = || Options::from_show("a", &json!({"thinking":{"values":[true,false]}}));
        prefs.activate("a", options());
        let off = Think::Toggle(false);
        assert!(!prefs.supports("b", &off));
        prefs
            .remember("a".into(), Some(off.clone()), Some(&path))
            .unwrap();
        let mut prefs = Preferences::load(Some(&path));
        assert_eq!(prefs.activate("a", options()), Some(&off));
        prefs.begin(2);
        assert!(!prefs.supports("a", &off));
        assert_eq!(prefs.activate("a", Options::default()), None);
        prefs.remember("a".into(), None, Some(&path)).unwrap();
        assert_eq!(
            Preferences::load(Some(&path)).activate("a", options()),
            None
        );
        fs::remove_file(path).unwrap();
    }
}
