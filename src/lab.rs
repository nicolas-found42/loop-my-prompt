// Only aggregate signals and synthetic evaluation results persist across sessions.
pub mod experiment;
use crate::{decision::Result, pipeline::Output, reasoning::Think, review::STRATEGIES};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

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
    Shortened,
    Expanded,
    Restructured,
}

// No model-supplied labels, free text or user identifiers in the feedback path.
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Batch {
    pub rewrites: u64,
    long: u64,
    structured: u64,
    locks: u64,
    blocking: u64,
    missed_constraints: u64,
    extra_obligations: u64,
    tasks: BTreeMap<String, u64>,
    actions: BTreeMap<Action, u64>,
}
impl Batch {
    pub fn observe(source: &str, locks: usize, output: &Output) -> Option<Self> {
        let draft = output.candidates.first()?;
        if draft.draft.plain {
            return None;
        }
        let report = &draft.report;
        let mut b = Self {
            rewrites: 1,
            long: u64::from(source.len() >= 16000 || source.split_whitespace().count() >= 2500),
            structured: u64::from(
                source.contains("```")
                    || source.lines().count() > 10
                    || crate::contract::needs_raw_json(source),
            ),
            locks: locks as u64,
            blocking: report.blocking() as u64,
            ..Default::default()
        };
        for f in &report.findings {
            match f.kind.as_str() {
                "Changed" | "Missing" | "Conflict" => b.missed_constraints += 1,
                "Added obligation" => b.extra_obligations += 1,
                _ => {}
            }
        }
        if let Some((task, _)) = STRATEGIES
            .iter()
            .find(|(name, _)| *name == output.profile.task)
        {
            b.tasks.insert((*task).into(), 1);
        }
        Some(b)
    }
    fn merge(&mut self, b: Self) {
        self.rewrites += b.rewrites;
        self.long += b.long;
        self.structured += b.structured;
        self.locks += b.locks;
        self.blocking += b.blocking;
        self.missed_constraints += b.missed_constraints;
        self.extra_obligations += b.extra_obligations;
        for (task, n) in b.tasks {
            *self.tasks.entry(task).or_default() += n;
        }
        for (action, n) in b.actions {
            *self.actions.entry(action).or_default() += n;
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Test {
    name: String,
    verdict: String,
    evidence: String,
}
pub struct Outcome {
    rule: String,
    why: String,
    tests: Vec<Test>,
}
impl Outcome {
    fn passes(&self) -> bool {
        self.tests.len() == 3
            && self
                .tests
                .iter()
                .all(|t| matches!(t.verdict.as_str(), "Better" | "Tie"))
            && self.tests.iter().any(|t| t.verdict == "Better")
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    at: u64,
    applied: bool,
    rule: String,
    why: String,
    tests: Vec<Test>,
    signals: Batch,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    // Keep old opt-in rules scoped to their original provider and reasoning setting.
    #[serde(skip_serializing_if = "Option::is_none")]
    enabled: Option<bool>,
    counts: BTreeMap<String, BTreeMap<Action, u64>>,
    versions: BTreeMap<String, Vec<String>>,
    pub recent: Batch,
    history: Vec<Entry>,
    started: u64,
    pub in_flight: Option<Batch>,
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl State {
    pub fn load() -> Result<Self> {
        let p = crate::settings()
            .ok_or("Settings folder unavailable.")?
            .with_file_name("lab.json");
        let mut state: Self = match fs::read(p) {
            Ok(v) => serde_json::from_slice(&v)
                .map_err(|_| "Couldn’t read the improvement history. The file was left intact.")?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(_) => return Err("Couldn’t open the improvement history."),
        };
        if state.in_flight.is_some() {
            state.finish(
                Err("App closed during evaluation. The active guidance stayed the same."),
                now(),
            );
        }
        Ok(state)
    }
    pub fn save(&mut self, next: Self) -> Result<()> {
        let p = crate::settings()
            .ok_or("Settings folder unavailable.")?
            .with_file_name("lab.json");
        let tmp = p.with_extension(format!("tmp-{}", std::process::id()));
        fs::create_dir_all(p.parent().unwrap())
            .and_then(|_| fs::write(&tmp, serde_json::to_vec(&next).unwrap()))
            .and_then(|_| fs::rename(tmp, p))
            .map_err(|_| "Couldn’t save the improvement history.")?;
        *self = next;
        Ok(())
    }
    pub fn current(&self) -> &str {
        self.history
            .iter()
            .rev()
            .find(|e| e.applied)
            .map_or("", |e| &e.rule)
    }
    pub fn guidance(&self, model: &str, think: Option<&Think>) -> String {
        let mut rule = self.current().to_owned();
        if self.enabled == Some(true) {
            let setting = match think {
                Some(Think::Level(s)) => s,
                Some(Think::Toggle(true)) => "on",
                Some(Think::Toggle(false)) => "off",
                None => "default",
            };
            if let Some(old) = self
                .versions
                .get(&format!("{model} · {setting}"))
                .and_then(|v| v.last())
            {
                rule.push('\n');
                rule.push_str(old);
            }
        }
        rule
    }
    pub fn record(&mut self, event: Action) {
        *self.recent.actions.entry(event).or_default() += 1;
    }
    // Trigger only on completed foreground rewrites. No polling or recursive jobs.
    pub fn observe(&mut self, batch: Batch, at: u64) -> bool {
        self.recent.merge(batch);
        if self.in_flight.is_some()
            || (self.started != 0
                && (self.recent.rewrites < 5 || at.saturating_sub(self.started) < 3600))
        {
            return false;
        }
        self.started = at;
        self.in_flight = Some(std::mem::take(&mut self.recent));
        true
    }
    pub fn previous_check(&self) -> Option<serde_json::Value> {
        // Supply only the synthetic rule and verdicts, never session text or a previous judge's instructions.
        let e = self
            .history
            .iter()
            .rev()
            .find(|entry| !entry.tests.is_empty())?;
        let results: Vec<_> = e.tests.iter().map(|t| (&t.name, &t.verdict)).collect();
        Some(serde_json::json!({"rule":e.rule,"applied":e.applied,"results":results}))
    }
    pub fn round(&self) -> u64 {
        self.history.len() as u64 + 1
    }
    pub fn finish(&mut self, result: Result<Outcome>, at: u64) {
        let Some(signals) = self.in_flight.take() else {
            return;
        };
        let (applied, rule, why, tests) = match result {
            Ok(o) => (o.passes(), o.rule, o.why, o.tests),
            Err(err) => {
                self.recent.merge(signals.clone());
                (false, String::new(), err.into(), vec![])
            }
        };
        self.history.push(Entry {
            at,
            applied,
            rule,
            why,
            tests,
            signals,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn batch(n: u64) -> Batch {
        Batch {
            rewrites: n,
            ..Default::default()
        }
    }
    fn outcome(results: &[&str]) -> Outcome {
        Outcome {
            rule: "Keep exceptions adjacent to their conditions.".into(),
            why: "Separated exceptions can change meaning.".into(),
            tests: results
                .iter()
                .map(|s| Test {
                    name: "Synthetic".into(),
                    verdict: s.to_string(),
                    evidence: "Comparison".into(),
                })
                .collect(),
        }
    }
    #[test]
    fn auto_apply_is_persistent_and_keeps_new_feedback() {
        let mut s = State::default();
        assert!(s.observe(batch(1), 100));
        s.record(Action::Edited);
        assert!(!s.observe(batch(4), 4000));
        s.finish(Ok(outcome(&["Tie", "Better", "Tie"])), 4100);
        let mut restored: State = serde_json::from_value(json!(s)).unwrap();
        assert_eq!(restored.recent.actions[&Action::Edited], 1);
        assert_eq!(restored.recent.rewrites, 4);
        assert_eq!(restored.history[0].signals.rewrites, 1);
        assert_eq!(
            restored.guidance("other", None),
            "Keep exceptions adjacent to their conditions."
        );
        assert!(restored.observe(batch(1), 4200));
        restored.finish(Err("Unavailable"), 4300);
        assert_eq!(restored.current(), s.current());
        assert_eq!(restored.recent.rewrites, 5);
        assert!(!restored.observe(batch(1), 4301));
        assert!(restored.observe(batch(1), 7800));
    }
    #[test]
    fn no_unverified_rule_enters_rewrites() {
        for results in [
            vec!["Tie", "Tie", "Tie"],
            vec!["Better", "Worse", "Tie"],
            vec!["Better", "Uncertain", "Tie"],
            vec!["Better", "Better", "Output failed"],
            vec!["Better", "Better"],
            vec!["Better", "Lost a requirement", "Tie"],
        ] {
            let mut s = State::default();
            s.observe(batch(1), 1);
            s.finish(Ok(outcome(&results)), 2);
            assert_eq!(s.current(), "");
            assert_eq!(s.history.len(), 1);
            assert_eq!(s.previous_check().unwrap()["applied"], false);
        }
    }
    #[test]
    fn migrate_lab_without_reactivating_disabled_rules() {
        let mut s:State=serde_json::from_value(json!({"enabled":true,"versions":{"old · high":["old guidance"]},"counts":{"old · high":{"copied":3}}})).unwrap();
        let high = Some(Think::Level("high".into()));
        assert_eq!(s.guidance("old", high.as_ref()).trim(), "old guidance");
        assert_eq!(s.guidance("old", None), "");
        assert_eq!(s.guidance("other", high.as_ref()), "");
        s.enabled = Some(false);
        assert_eq!(s.guidance("old", high.as_ref()), "");
        assert!(s.observe(batch(1), 100));
    }
    #[test]
    fn observation_never_serializes_free_text() {
        use crate::{contract, pipeline::Candidate, review};
        let private = "do not persist this";
        let mut o = Output {
            profile: review::Profile {
                task: private.into(),
                ..Default::default()
            },
            requirements: vec![],
            candidates: vec![Candidate {
                name: private.into(),
                hash: private.into(),
                eligible: false,
                draft: contract::Draft {
                    prompt: private.into(),
                    ..Default::default()
                },
                report: review::Report {
                    findings: vec![contract::Finding::issue(
                        "Missing", private, None, None, None,
                    )],
                    ..Default::default()
                },
            }],
            votes: vec![],
            recommended: None,
            usage: Default::default(),
            warnings: vec![],
            writes: 1,
            change: None,
            blocked: None,
        };
        let b = Batch::observe(&private.repeat(2000), 2, &o).unwrap();
        assert_eq!((b.long, b.locks, b.missed_constraints), (1, 2, 1));
        assert!(!json!(b).to_string().contains(private));
        o.candidates[0].draft.plain = true;
        assert!(Batch::observe(private, 0, &o).is_none());
    }
}
