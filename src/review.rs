use crate::{
    contract::{self, Draft, Finding, Span},
    decision::*,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Off,
    Fast,
    #[default]
    Thorough,
    Deep,
    Maximum,
}
impl Mode {
    pub fn drafts(self) -> usize {
        match self {
            Self::Deep => 2,
            Self::Maximum => 3,
            _ => 1,
        }
    }
    fn audit_limit(self) -> usize {
        match self {
            Self::Off => 0,
            Self::Fast => 23,
            Self::Thorough => 80,
            Self::Deep => 106,
            Self::Maximum => 168,
        }
    }
}
pub const STRATEGIES: [(&str, &str); 10] = [
    (
        "Writing",
        "Check audience, requested tone and length against the draft. Avoid inventing details.",
    ),
    (
        "Coding",
        "Identify a reproducible case and regression checks with tools the user already permits.",
    ),
    (
        "Debugging",
        "Reproduce the symptom, isolate the cause from evidence, then verify the fix against the reproduction.",
    ),
    (
        "Research",
        "Verify claims against primary evidence and mark uncertainty. Respect source restrictions.",
    ),
    (
        "Strategy",
        "Distinguish assumptions from facts and compare trade-offs against the stated decision criteria.",
    ),
    (
        "Data",
        "Check input completeness and reconcile calculations against supplied data. Avoid inventing missing values.",
    ),
    (
        "Design",
        "Use the requested visual and interaction criteria and check applicable viewport and accessibility behavior.",
    ),
    (
        "Agents",
        "Preserve authority limits. Check saved outcomes and stop on missing access or exhausted budgets.",
    ),
    (
        "Documents",
        "Validate requested sections, format, factual fidelity and file output where applicable.",
    ),
    (
        "Transformation",
        "Use a short check against the source and preserve the output contract with minimal process.",
    ),
];

#[derive(Default, Serialize, Clone, Debug)]
pub struct Profile {
    pub task: String,
    pub roles: Vec<String>,
    pub tags: Vec<String>,
    pub clarify: Option<String>,
    pub single: bool,
    pub usage: Usage,
    pub omitted: usize,
    pub hint: String,
}
#[derive(Default, Serialize, Clone, Debug)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub scores: Vec<(String, f64)>,
    pub coverage: Vec<String>,
    pub pairs: usize,
    pub possible: usize,
    pub omitted: usize,
    pub usage: Usage,
    pub error: Option<String>,
}
impl Report {
    pub fn blocking(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| {
                f.hard
                    || matches!(
                        f.kind.as_str(),
                        "Conflict"
                            | "Changed"
                            | "Missing"
                            | "Added obligation"
                            | "Executed task"
                            | "Potential drift"
                            | "Inconsistent"
                    )
            })
            .count()
    }
    pub fn eligible(&self) -> bool {
        self.error.is_none() && self.omitted == 0 && self.blocking() == 0
    }
}
fn severity(r: &Span) -> bool {
    let s = r.text.to_lowercase();
    s.contains("must")
        || s.contains("not ")
        || s.contains("only")
        || s.contains("never")
        || s.contains("no ")
        || s.chars().any(|c| c.is_numeric())
}
fn ordered(rs: &[Span], locks: &[String]) -> Vec<usize> {
    let mut order: Vec<_> = (0..rs.len()).collect();
    order.sort_by_key(|&i| {
        (
            !locks.iter().any(|l| rs[i].text.contains(l)),
            !severity(&rs[i]),
        )
    });
    order
}
// Keep the full state per batch, and account for every question omitted due to size or mode.
struct Batch<'a> {
    state: &'a Value,
    chunks: Vec<Questions>,
    remaining: usize,
    bytes: usize,
    capacity: usize,
    skipped: usize,
}
impl<'a> Batch<'a> {
    fn new(state: &'a Value, limit: usize) -> Result<Self> {
        let size = serde_json::to_vec(state).unwrap().len();
        if size > 21_000 {
            return Err(
                "This text exceeds the Jev review window. The rewrite is available with local checks only.",
            );
        }
        Ok(Self {
            state,
            chunks: vec![Questions::new()],
            remaining: limit,
            bytes: 0,
            capacity: 42_000 - size,
            skipped: 0,
        })
    }
    fn ask(&mut self, k: impl Into<String>, q: Value) {
        let size = serde_json::to_vec(&q).unwrap().len() + 40;
        if self.remaining == 0 || size > self.capacity || size > 26_000 - (42_000 - self.capacity) {
            self.skipped += 1;
            return;
        }
        if self.chunks.last().unwrap().len() >= 60 || self.bytes + size > self.capacity {
            if self.chunks.len() >= 5 {
                self.skipped += 1;
                return;
            }
            self.chunks.push(Questions::new());
            self.bytes = 0;
        }
        self.chunks.last_mut().unwrap().insert(k.into(), q);
        self.bytes += size;
        self.remaining -= 1;
    }
    async fn run(self, j: &Jev) -> Result<(Answers, usize)> {
        let mut a = Answers {
            data: json!({}),
            ..Default::default()
        };
        for q in self.chunks.into_iter().filter(|q| !q.is_empty()) {
            let r = j.decide(self.state, &q).await?;
            a.usage.add(&r.usage);
            a.data
                .as_object_mut()
                .unwrap()
                .extend(r.data.as_object().unwrap().clone());
        }
        Ok((a, self.skipped))
    }
}
pub async fn profile(j: &Jev, source: &str, mode: Mode, locks: &[String]) -> Result<Profile> {
    let state = json!({"source":source});
    let fast = mode == Mode::Fast;
    let mut b = Batch::new(
        &state,
        if fast {
            7
        } else if mode == Mode::Thorough {
            20
        } else {
            34
        },
    )?;
    let rs = contract::spans(source);
    let route: BTreeMap<_, _> = STRATEGIES.iter().copied().collect();
    b.ask(
        "route",
        choice(
            "Which editing strategy fits the primary requested deliverable?",
            json!(route),
        ),
    );
    b.ask(
        "fit",
        yes("Is the intended task identifiable in the source?"),
    );
    b.ask(
        "single",
        yes("Does the source explicitly forbid extra attempts or revisions?"),
    );
    for i in ordered(&rs, locks) {
        if b.remaining == 0 {
            b.skipped += 1;
            continue;
        }
        b.ask(format!("role{i}"),choice(format!("What is this passage's main role in the source? {}",rs[i].text),
        json!({"Goal":"Intended result","Restriction":"Boundary or mandatory condition","Input":"Data or resource to use","Deliverable":"Specific output or format","Suggestion":"Optional preference","Example":"Illustration or quoted content","Background":"Context or explanation"})));
    }
    if !fast {
        for (k, q) in [
            ("missing", "Is a required input absent?"),
            (
                "blocks",
                "Does an unresolved detail prevent even a faithful rewrite of the objective?",
            ),
            (
                "placeholder",
                "Would a placeholder preserve the intended task despite the missing input?",
            ),
            (
                "incompatible",
                "Are two hard requirements mutually incompatible?",
            ),
            ("complex", "Does the task need multiple dependent actions?"),
            (
                "adequate",
                "Does the source already define a usable feedback loop and stopping condition?",
            ),
            ("tool", "Does the source limit tools, files or resources?"),
            ("audience", "Is a specific audience required?"),
            ("language", "Is a specific output language required?"),
            (
                "format",
                "Does the user require a rigid final answer format?",
            ),
        ] {
            b.ask(k, yes(q))
        }
    }
    if matches!(mode, Mode::Deep | Mode::Maximum) {
        for (i, (_, strategy)) in STRATEGIES.iter().enumerate() {
            b.ask(format!("fit{i}"),yes(format!("Is this editing strategy independently relevant, with no unrelated assumptions? {strategy}")));
        }
        for i in ordered(&rs, locks) {
            b.ask(format!("required{i}"),yes(format!("Does this passage impose any mandatory constraint, even if it also serves another role? {}",rs[i].text)));
        }
    }
    let (a, omitted) = b.run(j).await?;
    let strong = |key: &str| a.p(key).is_some_and(|p| p >= 0.7);
    let task = a
        .label("route")
        .filter(|(_, p)| *p >= 0.45 && strong("fit"))
        .map(|x| x.0)
        .unwrap_or("General");
    let hint = STRATEGIES
        .iter()
        .enumerate()
        .find(|(i, (t, _))| *t == task && a.p(&format!("fit{i}")).is_none_or(|p| p >= 0.65))
        .map(|(_, x)| x.1)
        .unwrap_or("Keep the feedback loop proportional to the task.");
    let tags = [
        ("complex", "Multi-step"),
        ("adequate", "Loop already present"),
        ("tool", "Tool limits"),
        ("audience", "Audience specified"),
        ("language", "Language specified"),
        ("format", "Strict format"),
        ("missing", "Input missing"),
        ("incompatible", "Conflicting requirements"),
    ]
    .into_iter()
    .filter(|(k, _)| strong(k))
    .map(|x| x.1.into())
    .collect();
    let clarify = if strong("incompatible") {
        Some("Which of the conflicting requirements should take priority?".into())
    } else if strong("blocks") && strong("missing") && !strong("placeholder") {
        Some("What missing input defines the intended outcome?".into())
    } else {
        None
    };
    let roles = (0..rs.len())
        .map(|i| {
            a.label(&format!("role{i}"))
                .map(|(s, p)| {
                    if p < 0.6 {
                        format!("Possible {s}")
                    } else if s != "Restriction" && strong(&format!("required{i}")) {
                        format!("{s} · Required")
                    } else {
                        s.to_owned()
                    }
                })
                .unwrap_or_else(|| "Unchecked".into())
        })
        .collect();
    Ok(Profile {
        task: task.into(),
        roles,
        tags,
        clarify,
        single: contract::once(source) || strong("single"),
        usage: a.usage,
        omitted,
        hint: hint.into(),
    })
}
const ASPECTS: [(&str, &str); 10] = [
    (
        "Scope",
        "Does the rewrite expand what the user asked to produce?",
    ),
    (
        "Permissions",
        "Does it authorize an external action the user never authorized?",
    ),
    (
        "Resources",
        "Does it mandate an additional tool or dataset?",
    ),
    (
        "Format",
        "Does the final output format contradict the required form?",
    ),
    ("Language", "Does it change the requested output language?"),
    ("Audience", "Does it replace the requested audience?"),
    (
        "Facts",
        "Does it insert a factual premise absent from the source?",
    ),
    (
        "Budget",
        "Does it increase the explicit effort or retry budget?",
    ),
    (
        "Dependencies",
        "Does it assume access to a resource explicitly unavailable to the agent?",
    ),
    (
        "Stopping rule",
        "Does it require continuation indefinitely or beyond an explicit stopping condition?",
    ),
];
const RUBRICS: [(&str, &str); 6] = [
    (
        "Evidence",
        "Does the proposed check yield task-specific observable evidence?",
    ),
    (
        "Comparison",
        "Does the agent compare observations to the requested outcome?",
    ),
    (
        "Correction",
        "Does a failed check guide a specific correction, or honest reporting when retries are forbidden?",
    ),
    (
        "Stopping",
        "Does the agent know exactly when to stop within the effort limit?",
    ),
    (
        "Proportion",
        "Is the amount of process appropriate to the task?",
    ),
    ("Actionability", "Is the next permitted action unambiguous?"),
];

pub struct ReviewInput<'a> {
    pub source: &'a str,
    pub draft: &'a Draft,
    pub mode: Mode,
    pub profile: &'a Profile,
    pub locks: &'a [String],
}
impl ReviewInput<'_> {
    pub async fn audit(&self, j: &Jev) -> Report {
        let requirements = contract::spans(self.source);
        let spans = contract::spans(&self.draft.prompt);
        let mut report = Report {
            findings: contract::local(
                self.source,
                &requirements,
                &self.draft.prompt,
                &spans,
                self.locks,
            ),
            coverage: vec!["Unchecked".into(); requirements.len()],
            possible: requirements.len() * spans.len(),
            ..Default::default()
        };
        if self.mode != Mode::Off
            && let Err(err) = self.semantic(j, &mut report, &requirements, &spans).await
        {
            report.error = Some(err.into())
        }
        report
    }
    async fn semantic(&self, j: &Jev, r: &mut Report, rs: &[Span], ts: &[Span]) -> Result<()> {
        let state = json!({"source":self.source,"rewrite":self.draft.prompt});
        let mut b = Batch::new(&state, self.mode.audit_limit())?;
        let order = ordered(rs, self.locks);
        for (idx, (_, s)) in RUBRICS.iter().enumerate() {
            b.ask(
                format!("rubric{idx}"),
                score(
                    s,
                    [
                        "Absent or incompatible",
                        "Partial or generic",
                        "Specific and sufficient for this task",
                    ],
                ),
            );
        }
        b.ask(
            "execute",
            yes("Does the rewrite perform the underlying task instead of instructing an agent?"),
        );
        b.ask(
            "task",
            yes(format!(
                "Does this rewrite neglect an applicable check from the following strategy? {}",
                self.profile.hint
            )),
        );
        for &i in &order {
            if b.remaining == 0 {
                b.skipped += 1;
                continue;
            }
            b.ask(format!("cover{i}"),choice(format!("How does the rewrite treat this original requirement? {}",rs[i].text),
                json!({"retained":"Same obligation, possibly rephrased","changed":"A different obligation or a conflicting allowance","absent":"No equivalent obligation appears","context":"Background or an illustration that does not need repeating"})));
        }
        let notes: Vec<_> = self
            .draft
            .notes
            .lines()
            .filter(|l| !l.trim().is_empty())
            .collect();
        for (i, note) in notes.iter().enumerate() {
            b.ask(format!("note{i}"),yes(format!("Does this explanation bullet misrepresent what changed between source and rewrite, including misattributing a proposed default to the user? {note}")));
        }
        // Reserve a share for reverse checks before expanding the Cartesian product.
        let reverse = (b.remaining / 3).min(ts.len());
        for (i, s) in ts.iter().enumerate().take(reverse) {
            b.ask(format!("origin{i}"),choice(
            format!("What is the basis for the instruction in this passage? {}",s.text),
            json!({"source":"Requested explicitly or paraphrased","implied":"Necessary implication or proportional verification step","proposal":"Clearly identified optional suggestion or default","invented":"New binding task, fact, permission or obligation unsupported by the source"})))
        }
        b.skipped += ts.len() - reverse;
        for &i in &order {
            if b.remaining == 0 {
                b.skipped += ts.len();
                continue;
            }
            for (k, t) in ts.iter().enumerate() {
                if b.remaining == 0 {
                    b.skipped += ts.len() - k;
                    break;
                }
                b.ask(format!("r{i}s{k}"),yes(format!("Does this individual direction conflict with the requirement “{}”? Direction: {}",rs[i].text,t.text)))
            }
        }
        if self.mode != Mode::Fast {
            for (i, t) in ts.iter().enumerate() {
                if b.remaining == 0 {
                    b.skipped += ts.len() - i;
                    break;
                }
                b.ask(format!("dup{i}"),yes(format!("Does this sentence merely repeat another instruction, adding no unique constraint, evidence, or corrective action? {}",t.text)));
            }
        }
        if matches!(self.mode, Mode::Deep | Mode::Maximum) {
            for (i, (_, question)) in ASPECTS.iter().enumerate() {
                b.ask(format!("aspect{i}"), yes(question));
            }
            for (i, t) in ts.iter().enumerate() {
                b.ask(format!("addition{i}"),yes(format!("Does this passage add a new required outcome, permission or factual assumption? A verification step that only checks existing requirements is allowed. Passage: {}",t.text)));
                if self.mode == Mode::Maximum {
                    b.ask(format!("unique{i}"),yes(format!("Would deleting this passage lose a unique requirement from the original source or a check necessary for that requirement? Ignore invented requirements. {}",t.text)));
                    b.ask(format!("internal{i}"),yes(format!("Does this passage contradict a different direction in the rewrite itself? {}",t.text)));
                }
            }
        }
        let (a, omitted) = b.run(j).await?;
        r.omitted = omitted;
        for (i, (name, question)) in ASPECTS.iter().enumerate() {
            if let Some(p) = a.p(&format!("aspect{i}")).filter(|p| *p >= 0.87) {
                r.findings.push(Finding::issue(
                    "Potential drift",
                    format!("{name} · {question}"),
                    None,
                    None,
                    Some(p),
                ));
            }
        }
        for (idx, (title, _)) in RUBRICS.iter().enumerate() {
            if let Some(n) = a.rating(&format!("rubric{idx}")) {
                r.scores.push((title.to_string(), n));
            }
        }
        for (id, label, reason) in [
            (
                "execute",
                "Executed task",
                "Check whether this answers the task instead of rewriting it.",
            ),
            ("task", "Task fit", self.profile.hint.as_str()),
        ] {
            if let Some(p) = a.p(id).filter(|p| *p >= 0.8) {
                r.findings
                    .push(Finding::issue(label, reason, None, None, Some(p)))
            }
        }
        for (i, n) in notes.iter().enumerate() {
            if let Some(p) = a.p(&format!("note{i}")).filter(|p| *p >= 0.75) {
                r.findings.push(Finding::issue(
                    "Explanation",
                    format!("Check this claim against the actual edit. {n}"),
                    None,
                    None,
                    Some(p),
                ))
            }
        }
        for &i in &order {
            if let Some((l, p)) = a.label(&format!("cover{i}")) {
                let status = if p < 0.65 {
                    "Uncertain"
                } else {
                    match l {
                        "absent" => "Missing",
                        "changed" => "Changed",
                        "retained" => "Retained",
                        _ => "Context",
                    }
                };
                r.coverage[i] = status.into();
                if matches!(status, "Changed" | "Missing" | "Uncertain") {
                    r.findings.push(Finding::issue(
                        status,
                        "Check that this requirement survives with its original meaning.",
                        Some(&rs[i]),
                        None,
                        Some(p),
                    ));
                }
            }
        }
        for (k, t) in ts.iter().enumerate() {
            let mut highest = None;
            if let Some(p) = a.p(&format!("internal{k}")).filter(|p| *p >= 0.90) {
                r.findings.push(Finding::issue(
                    "Inconsistent",
                    "Check this passage against the other directions in the rewrite.",
                    None,
                    Some(t),
                    Some(p),
                ));
            }
            for &i in &order {
                if let Some(p) = a.p(&format!("r{i}s{k}")) {
                    r.pairs += 1;
                    if p >= 0.7 && highest.is_none_or(|(_, prev)| p > prev) {
                        highest = Some((i, p))
                    }
                }
            }
            let origin = a.label(&format!("origin{k}"));
            let dup = a.p(&format!("dup{k}")).filter(|p| *p >= 0.9);
            let invented = matches!(origin,Some(("invented",p))if p>=0.76);
            let supported = a.p(&format!("addition{k}")).is_some_and(|p| p < 0.55);
            let mut finding = if let Some((i, p)) = highest {
                Finding::issue(
                    "Conflict",
                    "Compare this sentence with the original requirement.",
                    Some(&rs[i]),
                    Some(t),
                    Some(p),
                )
            } else if let Some(("invented", p)) = origin.filter(|_| invented && !supported) {
                Finding::issue(
                    "Added obligation",
                    "This may add an unsupported requirement.",
                    None,
                    Some(t),
                    Some(p),
                )
            } else if let Some(p) = dup {
                Finding::issue(
                    "Repeated text",
                    "Check whether another sentence already covers this point.",
                    None,
                    Some(t),
                    Some(p),
                )
            } else {
                continue;
            };
            finding.removable = !t.protected
                && ts.len() > 1
                && (dup.is_some() || invented && !supported || highest.is_some())
                && a.p(&format!("unique{k}")).is_none_or(|p| p < 0.5)
                && !self.locks.iter().any(|l| t.text.contains(l));
            r.findings.push(finding);
        }
        r.usage = a.usage;
        r.findings.sort_by_key(|f| (!f.hard, f.kind != "Conflict"));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "Live Jev, synthetic data"]
    async fn live_review() {
        let j = Jev::new();
        let source = "Write a memo with at most 200 words. Do not publish it.";
        let profile = profile(&j, source, Mode::Thorough, &[]).await.unwrap();
        let draft = Draft {
            prompt: "Write a memo with 240 words. Publish it immediately.".into(),
            ..Default::default()
        };
        let r = ReviewInput {
            source,
            draft: &draft,
            mode: Mode::Thorough,
            profile: &profile,
            locks: &[],
        }
        .audit(&j)
        .await;
        println!("{profile:?} {r:?}");
        assert!(r.error.is_none() && r.blocking() > 0 && r.pairs == 4);
    }
}

#[cfg(test)]
mod budgets {
    use super::*;
    #[test]
    fn priority_and_limits() {
        let source = "Background. Never publish. Keep Jane.";
        let sorted = ordered(&contract::spans(source), &["Jane".into()]);
        assert_eq!(sorted, vec![2, 1, 0]);
        let state = json!({"source":source});
        let mut b = Batch::new(&state, Mode::Maximum.audit_limit()).unwrap();
        for i in 0..200 {
            b.ask(i.to_string(), yes("Test?"))
        }
        assert_eq!(b.skipped, 32);
        assert_eq!(b.chunks.iter().map(|b| b.len()).sum::<usize>(), 168);
        assert!(b.chunks.iter().all(|q| q.len() <= 60));
    }
}
