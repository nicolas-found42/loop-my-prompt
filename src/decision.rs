//! Only this module knows OpenRouter's transport or key. No free-form model or URL arguments.
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::LazyLock, time::Duration};

pub type Result<T> = std::result::Result<T, &'static str>;
const ENDPOINT: &str = "https://openrouter.ai/api/alpha/decisions";
const MODEL: &str = "typesafe/jev-1.14";
const VERSION: &str = "typesafe/jev-1.14-20261014";
const INVALID: &str = "Unexpected Jev response. Review the draft manually or retry.";
const LARGE: &str = "This review exceeds the context budget. Review a smaller section.";
pub type Questions = BTreeMap<String, Value>;
pub fn yes(s: impl AsRef<str>) -> Value {
    json!({"type":"noul","instructions":s.as_ref()})
}
pub fn choice(s: impl AsRef<str>, c: Value) -> Value {
    json!({"type":"choice","instructions":s.as_ref(),"criteria":c})
}
pub fn score(s: &str, c: [&str; 3]) -> Value {
    json!({"type":"score","instructions":s,"criteria":c})
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Usage {
    pub requests: usize,
    pub questions: usize,
    pub cost: f64,
    pub input: u64,
    pub output: u64,
}
impl Usage {
    pub fn add(&mut self, other: &Self) {
        self.requests += other.requests;
        self.questions += other.questions;
        self.cost += other.cost;
        self.input += other.input;
        self.output += other.output;
    }
}
#[derive(Default)]
pub struct Answers {
    pub data: Value,
    pub usage: Usage,
}
impl Answers {
    pub fn p(&self, k: &str) -> Option<f64> {
        self.data[k]["noul"].as_f64()
    }
    pub fn label(&self, k: &str) -> Option<(&str, f64)> {
        let a = &self.data[k];
        let l = a["choice"].as_str()?;
        Some((l, a["probabilities"][l].as_f64()?))
    }
    pub fn rating(&self, k: &str) -> Option<f64> {
        self.data[k]["score"].as_f64()
    }
}
fn probability(v: &Value) -> Result<f64> {
    v.as_f64()
        .filter(|p| (0.0..=1.0).contains(p))
        .ok_or(INVALID)
}
fn validate(mut v: Value, q: &Questions) -> Result<Answers> {
    let model = v["model"].as_str().ok_or(INVALID)?;
    if ![MODEL, VERSION].contains(&model) || v["provider"] != "TypeSafe" {
        return Err(INVALID);
    }
    let data = v["answers"].take();
    if data.as_object().map(|m| m.len()) != Some(q.len()) {
        return Err(INVALID);
    }
    for (key, question) in q {
        let a = &data[key];
        let c = &question["criteria"];
        if a["type"] != question["type"] {
            return Err(INVALID);
        }
        let kind = a["type"].as_str().ok_or(INVALID)?;
        if kind == "noul" {
            probability(&a["noul"])?;
            continue;
        }
        let probs = a["probabilities"].as_object().ok_or(INVALID)?;
        probability(&a["confidence"])?;
        let sum = probs
            .values()
            .map(probability)
            .collect::<Result<Vec<_>>>()?
            .iter()
            .sum::<f64>();
        if (sum - 1.).abs() > 0.006 * (probs.len() as f64) {
            return Err(INVALID);
        }
        match kind {
            "choice" => {
                let criteria = c.as_object().ok_or(INVALID)?;
                if !probs.keys().eq(criteria.keys())
                    || !criteria.contains_key(a["choice"].as_str().ok_or(INVALID)?)
                {
                    return Err(INVALID);
                }
            }
            "score" => {
                let levels = c.as_array().ok_or(INVALID)?;
                let n = levels.len();
                if probs.len() != n
                    || a["legend"].as_object().map(|v| v.len()) != Some(n)
                    || !(0.0..=(n - 1) as f64).contains(&a["score"].as_f64().ok_or(INVALID)?)
                {
                    return Err(INVALID);
                }
                for (i, level) in levels.iter().enumerate() {
                    if a["legend"][i.to_string()] != *level || !probs.contains_key(&i.to_string()) {
                        return Err(INVALID);
                    }
                }
            }
            _ => return Err(INVALID),
        }
    }
    let u = &v["usage"];
    let usage = Usage {
        requests: 1,
        questions: q.len(),
        cost: u["cost"].as_f64().filter(|n| *n >= 0.).ok_or(INVALID)?,
        input: u["input_tokens"].as_u64().ok_or(INVALID)?,
        output: u["output_tokens"].as_u64().ok_or(INVALID)?,
    };
    Ok(Answers { data, usage })
}

static SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:\b(?:sk-[\w-]{10,}|gh[pousr]_[\w-]{12,}|AKIA[A-Z0-9]{16})\b|(?:api[_ -]?key|passwd|password|secret|access[_ -]?token)\s*["']?\s*[:=]\s*["']?[^,\s"']+|bearer\s+[\w./+=-]{6,}|[\w.+-]+@[\w.-]+\.\w{2,})"#).unwrap()
});
fn mask(v: &mut Value, m: &mut BTreeMap<String, String>) {
    match v {
        Value::String(s) => {
            if SECRET.is_match(s) {
                *s = SECRET
                    .replace_all(s, |c: &regex::Captures| {
                        let next = format!("[private {}]", m.len() + 1);
                        m.entry(c[0].to_owned()).or_insert(next).clone()
                    })
                    .into_owned();
            }
        }
        Value::Object(o) => o.values_mut().for_each(|x| mask(x, m)),
        Value::Array(a) => a.iter_mut().for_each(|x| mask(x, m)),
        _ => (),
    }
}
fn envelope(state: Value, q: &Questions) -> Result<Vec<u8>> {
    let mut v = json!({"model":MODEL,"state":state,"questions":q});
    mask(&mut v, &mut BTreeMap::new());
    let body = serde_json::to_vec(&v).map_err(|_| INVALID)?;
    if body.len() > 48_000 || q.is_empty() || q.len() > 64 {
        return Err(LARGE);
    }
    Ok(body)
}

#[derive(Clone)]
pub struct Jev(reqwest::Client);
impl Jev {
    pub fn new() -> Self {
        Self(crate::cloud::client())
    }
    pub async fn decide(&self, state: &Value, q: &Questions) -> Result<Answers> {
        let key = crate::cloud::keydeck("OPENROUTER_API_KEY")
            .or_else(|| std::env::var("OPENROUTER_API_KEY").ok())
            .filter(|s| !s.trim().is_empty())
            .ok_or("Activate OpenRouter in KeyDeck and sync to enable Jev review.")?;
        let body = envelope(state.clone(), q)?;
        let res = self
            .0
            .post(ENDPOINT)
            .bearer_auth(key)
            .header("Content-Type", "application/json")
            .body(body)
            .timeout(Duration::from_secs(18))
            .send()
            .await
            .map_err(|_| "Couldn’t connect to Jev. Your Ollama draft is still available.")?;
        match res.status().as_u16() {
            200 => validate(res.json().await.map_err(|_| INVALID)?, q),
            401 | 403 => Err("OpenRouter denied Jev access. Check the active key in KeyDeck."),
            402 => Err("OpenRouter credits are unavailable for Jev."),
            413 => Err(LARGE),
            429 => Err("OpenRouter rate limit reached. Retry the review later."),
            _ => Err("Jev review unavailable. Try again later."),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masks_literals_in_state_and_questions() {
        let t = "password=abc1234 x@y.co";
        let b = String::from_utf8(
            envelope(
                json!({"text":t}),
                &Questions::from([("key".into(), yes(t))]),
            )
            .unwrap(),
        )
        .unwrap();
        assert!(!b.contains("abc1234") && !b.contains("x@y.co"));
        assert_eq!(b.matches("[private 1]").count(), 2);
        assert!(b.contains(MODEL));
        assert_eq!(ENDPOINT, "https://openrouter.ai/api/alpha/decisions");
    }
    #[test]
    fn rejects_wrong_identity_shape_and_values() {
        let questions = Questions::from([
            ("a".into(), choice("pick", json!({"one":"1","two":"2"}))),
            ("b".into(), yes("yes")),
        ]);
        let v = json!({"model":VERSION,"provider":"TypeSafe","usage":{"cost":0,"input_tokens":20,"output_tokens":12},"answers":{
            "a":{"type":"choice","choice":"one","probabilities":{"one":0.8,"two":0.2},"confidence":0.4},"b":{"type":"noul","noul":0.3}}});
        assert!(validate(v.clone(), &questions).is_ok());
        for (k, bad) in [
            ("/model", json!("typesafe/jev-latest")),
            ("/provider", json!("other")),
            ("/answers/b/noul", json!(2)),
            ("/answers/a/type", json!("score")),
            ("/answers/a/choice", json!("three")),
            ("/answers/a/probabilities", json!({"three":1})),
            ("/answers/b", Value::Null),
        ] {
            let mut w = v.clone();
            *w.pointer_mut(k).unwrap() = bad;
            assert!(validate(w, &questions).is_err());
        }
    }
}

#[cfg(test)]
mod strict_scores {
    use super::*;
    #[test]
    fn refuse_unverified_scores() {
        let q = Questions::from([("grade".into(), score("Check", ["a", "b", "c"]))]);
        let v = json!({"provider":"TypeSafe","model":MODEL,"usage":{"input_tokens":1,"output_tokens":2,"cost":0.0},"answers":{"grade":{"type":"score","legend":{"0":"a","1":"b","2":"c"},"probabilities":{"0":0.1,"1":0.8,"2":0.1},"confidence":0.8,"score":1.0}}});
        assert!(validate(v.clone(), &q).is_ok());
        for (key, val) in [
            ("/answers/grade/legend/0", json!("MISMATCH")),
            ("/answers/grade/score", json!(2.5)),
            ("/answers/grade/probabilities/0", json!(0.8)),
            ("/usage/cost", json!(-0.01)),
        ] {
            let mut w = v.clone();
            *w.pointer_mut(key).unwrap() = val;
            assert!(validate(w, &q).is_err());
        }
    }
}
