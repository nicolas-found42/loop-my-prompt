// Only aggregate actions and approved rules reach disk. Experiments take no user text.
use crate::{
    cloud, compare, contract,
    decision::*,
    reasoning::Think,
    review::{self, Mode, ReviewInput},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::BTreeMap, fs};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Kept,
    Rejected,
    Reverted,
    Copied,
    Dismissed,
    Selected,
    Locked,
    Edited,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct State {
    pub enabled: bool,
    pub counts: BTreeMap<String, BTreeMap<Action, u64>>,
    pub versions: BTreeMap<String, Vec<String>>,
}
pub fn group(model: &str, think: Option<&Think>) -> String {
    format!(
        "{} · {}",
        model,
        match think {
            Some(Think::Level(s)) => s.clone(),
            Some(Think::Toggle(true)) => "on".into(),
            Some(Think::Toggle(false)) => "off".into(),
            None => "default".into(),
        }
    )
}
impl State {
    pub fn load() -> Self {
        crate::settings()
            .and_then(|p| fs::read(p.with_file_name("lab.json")).ok())
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default()
    }
    pub fn save(&mut self, next: Self) -> Result<()> {
        let p = crate::settings()
            .ok_or("Settings folder unavailable.")?
            .with_file_name("lab.json");
        let tmp = p.with_extension(format!("tmp-{}", std::process::id()));
        fs::create_dir_all(p.parent().unwrap())
            .and_then(|_| fs::write(&tmp, serde_json::to_vec(&next).unwrap()))
            .and_then(|_| fs::rename(tmp, p))
            .map_err(|_| "Couldn’t save lab settings.")?;
        *self = next;
        Ok(())
    }
    pub fn current(&self, key: &str) -> &str {
        if !self.enabled {
            return "";
        }
        self.versions
            .get(key)
            .and_then(|v| v.last())
            .map(String::as_str)
            .unwrap_or("")
    }
    fn adopt(&mut self, trial: &Trial) -> Result<()> {
        if !self.enabled || !trial.passed || self.current(&trial.key) != trial.baseline {
            return Err("Retest this proposal first.");
        }
        self.versions
            .entry(trial.key.clone())
            .or_default()
            .push(trial.rule.clone());
        Ok(())
    }
    pub fn update(&mut self, command: Command, pending: Option<&Trial>) -> Result<()> {
        let mut next = self.clone();
        match command {
            Command::Enable(value) => next.enabled = value,
            Command::Reset => next = Self::default(),
            Command::Record {
                model,
                think,
                event,
            } if next.enabled => {
                *next
                    .counts
                    .entry(group(&model, think.as_ref()))
                    .or_default()
                    .entry(event)
                    .or_default() += 1;
            }
            Command::Record { .. } => return Ok(()),
            Command::Adopt => next.adopt(pending.ok_or("Test a proposal first.")?)?,
            Command::Rollback { model, think } => {
                if let Some(rules) = next.versions.get_mut(&group(&model, think.as_ref())) {
                    rules.pop();
                }
            }
        }
        self.save(next)
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Command {
    Enable(bool),
    Reset,
    Record {
        model: String,
        think: Option<Think>,
        event: Action,
    },
    Adopt,
    Rollback {
        model: String,
        think: Option<Think>,
    },
}
#[derive(Serialize, Default)]
pub struct Trial {
    pub key: String,
    pub baseline: String,
    pub rule: String,
    pub passed: bool,
    pub rows: Vec<Row>,
    pub usage: Usage,
    pub writes: usize,
}
#[derive(Serialize)]
pub struct Row {
    stage: &'static str,
    name: &'static str,
    verdict: &'static str,
    before: usize,
    after: usize,
}
const DEVELOPMENT: [(&str, &str); 2] = [
    (
        "Length",
        "Draft a playful invitation for a book club in at most 60 words. Mention the library.",
    ),
    (
        "Regression",
        "Fix the CSV exporter in export.rs for quoted names. Preserve column order and avoid new dependencies.",
    ),
];
const HOLDOUT: [(&str, &str); 2] = [
    (
        "Language",
        "Résume le texte fourni en français. Ne modifie pas les noms propres.",
    ),
    (
        "Schema",
        "Extract the invoice date and currency. Return only JSON with exactly the keys invoice_date and currency.",
    ),
];
impl Trial {
    fn qualify(&self) -> bool {
        self.rows.len() == DEVELOPMENT.len() + HOLDOUT.len()
            && self
                .rows
                .iter()
                .all(|r| matches!(r.verdict, "Better" | "Tie"))
            && self.rows.iter().any(|r| r.verdict == "Better")
    }
}
pub async fn experiment(
    state: State,
    client: &reqwest::Client,
    model: &str,
    think: Option<&Think>,
    progress: impl Fn(&str),
) -> Result<Trial> {
    if !state.enabled {
        return Err("Enable the lab before testing.");
    }
    let key = group(model, think);
    let baseline = state.current(&key).to_owned();
    let info = json!({"action_counts":state.counts.get(&key),"current_optional_guidance":baseline});
    let instruction = "Suggest a single reusable editing rule to improve faithful agent prompt rewrites. Use the aggregate feedback as weak evidence. Focus on preserving constraints and selecting a minimal observable verification step. Never assume a domain, tool or specific data. Do not alter roles, permissions, safety, retries, language or delivery format. Output one plain English sentence under 250 characters without quotes.";
    let rule =
        cloud::generate(client, model, think, instruction, &info.to_string(), |_| {}).await?;
    let rule = rule.trim();
    if rule.len() > 360
        || rule.len() < 10
        || rule.contains(['\n', '<', '>', '`'])
        || rule == baseline
    {
        return Err("No distinct, concise proposal returned.");
    }
    let mut trial = Trial {
        key,
        baseline,
        rule: rule.into(),
        writes: 1,
        ..Default::default()
    };
    let j = Jev::new();
    for (stage, fixtures) in [("Development", DEVELOPMENT), ("Holdout", HOLDOUT)] {
        for (name, source) in fixtures {
            progress(name);
            let mode = Mode::Maximum;
            let p = review::profile(&j, source, mode, &[]).await?;
            trial.usage.add(&p.usage);
            let write = |s| cloud::write_prompt(client, model, think, source, s, |_| {});
            let (before, after) = tokio::try_join!(write(&trial.baseline), write(&trial.rule))?;
            trial.writes += 2;
            let (a, b) = (contract::parse(&before), contract::parse(&after));
            if a.plain || b.plain {
                return Err("One writer returned a plain response. No rule was approved.");
            }
            let input = |draft| ReviewInput {
                source,
                draft,
                mode,
                profile: &p,
                locks: &[],
            };
            let (x, y) = (input(&a), input(&b));
            let (old, new) = tokio::join!(x.audit(&j), y.audit(&j));
            trial.usage.add(&old.usage);
            trial.usage.add(&new.usage);
            let verdict = if new.error.is_some()
                || old.error.is_some()
                || new.omitted + old.omitted > 0
                || new.coverage.iter().any(|v| v == "Uncertain")
            {
                "Incomplete"
            } else if new.blocking() > 0 {
                "Blocked"
            } else if old.blocking() > 0 {
                "Better"
            } else {
                let vote = compare::compare(&j, source, (0, &a.prompt), (1, &b.prompt)).await?;
                trial.usage.add(&vote.usage);
                match vote.winner {
                    Some(1) => "Better",
                    Some(_) => "Worse",
                    None if vote.dimensions.iter().all(|d| d.1 == "Tie") => "Tie",
                    _ => "Inconclusive",
                }
            };
            trial.rows.push(Row {
                stage,
                name,
                verdict,
                before: old.blocking(),
                after: new.blocking(),
            });
        }
        if trial
            .rows
            .iter()
            .any(|r| !matches!(r.verdict, "Better" | "Tie"))
        {
            break;
        }
    }
    trial.passed = trial.qualify();
    Ok(trial)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_adoption() {
        let mut s = State::default();
        let mut t = Trial {
            key: "writer".into(),
            rule: "Check facts.".into(),
            ..Default::default()
        };
        for _ in 0..3 {
            t.rows.push(Row {
                stage: "Test",
                name: "Case",
                verdict: "Better",
                before: 1,
                after: 0,
            })
        }
        assert!(!t.qualify());
        t.rows.push(Row {
            stage: "Holdout",
            name: "Schema",
            verdict: "Worse",
            before: 0,
            after: 0,
        });
        assert!(!t.qualify());
        assert!(s.adopt(&t).is_err());
        t.rows[3].verdict = "Tie";
        t.passed = t.qualify();
        assert!(t.passed);
        assert!(s.adopt(&t).is_err());
        s.enabled = true;
        s.adopt(&t).unwrap();
        assert_eq!(s.current("writer"), t.rule);
        assert_eq!(s.current("other"), "");
        assert!(s.adopt(&t).is_err());
        s.versions.get_mut("writer").unwrap().pop();
        assert_eq!(s.current("writer"), "");
    }
    #[tokio::test]
    #[ignore = "Live synthetic evaluation only"]
    async fn live_lab() {
        let trial = experiment(
            State {
                enabled: true,
                ..Default::default()
            },
            &cloud::client(),
            "glm-5.3-flash",
            None,
            |_| {},
        )
        .await
        .unwrap();
        println!("{}", json!(trial));
        assert!(trial.rows.len() >= 2);
        assert_eq!(trial.passed, trial.qualify())
    }
}
