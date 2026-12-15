// Test-only. The production desktop app never loads the corpus.
use crate::{cloud, cloud::WRITER as MODEL, pipeline::Input, review::Mode};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
};

#[derive(Deserialize)]
struct Row {
    id: usize,
    prompt: String,
}

#[tokio::test]
#[ignore = "Opt-in live benchmark. Requires LOOP_MAGPIE_LIVE=1 and the pinned sample."]
async fn magpie_live() {
    if std::env::var("LOOP_MAGPIE_LIVE").as_deref() != Ok("1") {
        return;
    }
    let sample = fs::read("target/magpie/live.jsonl").unwrap();
    assert_eq!(
        Sha256::digest(&sample)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
        "ee2a4d4bb80b1a6a5b0af9461e1f5ef7da900e701c5f2c24dca9318cb71c0e8f"
    );
    let client = cloud::client();
    let mut output = fs::File::create("target/magpie/reviewed-high.jsonl").unwrap();
    let rows: Vec<Row> = BufReader::new(sample.as_slice())
        .lines()
        .map(|line| serde_json::from_str(&line.unwrap()).unwrap())
        .collect();
    assert_eq!(rows.len(), 16);
    let mut completed = 0;
    let mut flags = 0;
    let mut reviews = 0;
    let mut questions = 0;
    for batch in rows.chunks(4) {
        let mut jobs = tokio::task::JoinSet::new();
        for row in batch {
            let id = row.id;
            let source = row.prompt.clone();
            let client = client.clone();
            jobs.spawn(async move {
                let request = Input {
                    model: MODEL.into(),
                    think: Some(cloud::effort()),
                    mode: Mode::Thorough,
                    source,
                    ..Default::default()
                };
                let result = request.run(&client, "", |_| {}).await;
                (id, result)
            });
        }
        while let Some(job) = jobs.join_next().await {
            let (id, result) = job.unwrap();
            match result {
                Ok(o) => {
                    let c = &o.candidates[0];
                    let complete = !c.draft.plain && !c.draft.notes.trim().is_empty();
                    completed += usize::from(complete);
                    flags += c.report.findings.len();
                    reviews += usize::from(
                        o.warnings.is_empty() && c.report.error.is_none() && o.usage.questions > 0,
                    );
                    questions += o.usage.questions;
                    println!(
                        "row {id}, complete {complete}, findings {}",
                        c.report.findings.len()
                    );
                    writeln!(
                            output,
                            "{}",
                            json!({"id":id,"draft":c.draft,"flags":c.report.findings,"error":c.report.error,"warnings":o.warnings,"omitted":o.profile.omitted+c.report.omitted,"usage":o.usage})
                        )
                        .unwrap();
                }
                Err(e) => println!("row {id}: {e}"),
            }
        }
    }
    println!(
        "Completed {completed}/16. Findings {flags}. Jev reviewed {reviews} drafts with {questions} questions."
    );
    assert_eq!(completed, 16);
    assert_eq!(reviews, 16);
}

#[test]
#[ignore = "Run tests/magpie.py to prepare the two verified shards first"]
fn magpie_offline() {
    use crate::contract::{self, spans};
    use std::collections::BTreeMap;
    // Test changes to existing constraints separately from injected probes.
    let quantity=regex::Regex::new(r"(?i)\b(?:(at least|at most|more than|less than|no more than|exactly|under|within) )?([0-9]{1,3}(?:,[0-9]{3})+|[0-9]+) (?:words|minutes|characters|hours|days|sentences|pages|items|paragraphs|tokens|seconds|attempts)\b").unwrap();
    let literal = regex::Regex::new(r"\b[a-zA-Z][a-zA-Z0-9]+_[a-zA-Z0-9_]+\b").unwrap();
    let mut probes = BTreeMap::new();
    let mut undetected = BTreeMap::new();
    let mut long = String::new();
    let mut bundles = 0;
    let mut warnings = BTreeMap::new();
    let mut warned = 0;
    let mut mutations = BTreeMap::new();
    let mut misses = BTreeMap::new();
    let mut rows = 0;
    let mut longest = 0;
    let mut unicode = 0;
    let mut multiline = 0;
    let mut protected = 0;
    let mut words = Vec::new();
    let mut locks = 0;
    let mut failed_locks = 0;
    let mut diagnostics = fs::File::create("target/magpie/diagnostics.jsonl").unwrap();
    for shard in 0..2 {
        let file = fs::File::open(format!("target/magpie/{shard}.jsonl"))
            .expect("Prepare the Magpie dataset first");
        for (index, line) in BufReader::new(file).lines().enumerate() {
            let row: Row = serde_json::from_str(&line.unwrap()).unwrap();
            assert_eq!(row.id, index);
            let s = row.prompt.as_str();
            let requirements = spans(s);
            assert!(!requirements.is_empty());
            let mut last = 0;
            for r in &requirements {
                assert!(s[last..r.start].trim().is_empty());
                assert_eq!(s.get(r.start..r.end), Some(r.text.as_str()));
                last = r.end;
            }
            assert!(s[last..].trim().is_empty());
            let normalized = format!("{s}\n").replace("\r\n", "\n");
            let envelope = format!(
                "## Rewritten prompt\n````````text\n{s}\n````````\n## What changed and why\n- No changes."
            );
            let parsed = contract::parse(&envelope);
            assert!(!parsed.plain);
            assert_eq!(parsed.prompt, normalized.trim_end_matches('\n'));
            words.push(s.split_whitespace().count());
            longest = longest.max(s.len());
            unicode += usize::from(!s.is_ascii());
            multiline += usize::from(s.contains('\n'));
            protected += usize::from(requirements.iter().any(|r| r.protected));
            let control = contract::local(s, &requirements, s, &requirements, &[]);
            if !control.is_empty() {
                warned += 1;
                writeln!(diagnostics,"{}",json!({"shard":shard,"row":index,"warnings":control.iter().map(|f|&f.kind).collect::<Vec<_>>()})).unwrap();
            }
            for finding in control {
                *warnings.entry(finding.kind).or_insert(0usize) += 1;
            }
            let mut probe = |label: &'static str,
                             kind: &str,
                             range: std::ops::Range<usize>,
                             replacement: &str| {
                let mut changed = s.to_owned();
                changed.replace_range(range, replacement);
                *probes.entry(label).or_insert(0usize) += 1;
                let flags = contract::local(s, &requirements, &changed, &spans(&changed), &[]);
                if !flags.iter().any(|f| f.kind == kind) {
                    *undetected.entry(label).or_insert(0usize) += 1;
                    writeln!(
                        diagnostics,
                        "{}",
                        json!({"shard":shard,"row":index,"missed_change":label})
                    )
                    .unwrap();
                }
            };
            if let Some(c) = quantity.captures(s) {
                probe("number", "Limit", c.get(2).unwrap().range(), "932173");
                if let Some(op) = c.get(1) {
                    probe("removed qualifier", "Limit", op.start()..op.end() + 1, "");
                }
            }
            if let Some(id) = literal
                .find(s)
                .filter(|id| s.matches(id.as_str()).count() == 1)
            {
                probe(
                    "identifier",
                    "Exact text",
                    id.range(),
                    "magpie_replacement_843",
                );
            }
            // Group unrelated records as background to exercise long-input handling.
            long.push_str(s);
            long.push('\n');
            if long.len() > 100_000 {
                let sentinel = format!("Keep `stage_{bundles}_end` unchanged.");
                let source = format!("{long}{sentinel}");
                let spans = spans(&source);
                assert!(spans.last().is_some_and(|r| r.text.ends_with(&sentinel)));
                assert!(
                    contract::local(&source, &spans, &long, &[], &[sentinel])
                        .iter()
                        .any(|f| f.kind == "Locked text")
                );
                bundles += 1;
                long.clear();
            }
            // Remove a real unique passage and require the local checker to find it.
            if let Some(r) = requirements.iter().max_by_key(|r| r.text.len()) {
                let d = r.apply(s, "").unwrap();
                if !d.contains(&r.text) {
                    locks += 1;
                    let findings = contract::local(
                        s,
                        &requirements,
                        &d,
                        &spans(&d),
                        std::slice::from_ref(&r.text),
                    );
                    failed_locks += usize::from(!findings.iter().any(|f| f.kind == "Locked text"));
                }
            }
            // Each row gets a known error in a realistic surrounding prompt.
            // Match the kind AND the injected passage to avoid counting unrelated flags.
            let (good, bad, kind) = match rows % 6 {
                0 => (
                    "Use at most 9876 words.",
                    "Use at least 9876 words.",
                    "Limit",
                ),
                1 => (
                    "Keep `magpie_case_72` unchanged.",
                    "Keep `magpie_case_73` unchanged.",
                    "Exact text",
                ),
                2 => ("No retries.", "Revise once.", "Attempt limit"),
                3 => (
                    "Return only JSON.",
                    "Append comments after the JSON.",
                    "JSON only",
                ),
                4 => (
                    "Use only fields magpie_x and magpie_y.",
                    "Use fields magpie_x, magpie_y and magpie_z.",
                    "Output fields",
                ),
                _ => ("```text\nExample\n```", "Example", "Code fence"),
            };
            let source = format!("{good}\n{s}");
            let draft = format!("{bad}\n{s}");
            let findings = contract::local(&source, &spans(&source), &draft, &spans(&draft), &[]);
            *mutations.entry(kind).or_insert(0usize) += 1;
            if !findings
                .iter()
                .any(|f| f.kind == kind && f.source.as_ref().is_some_and(|r| r.start == 0))
            {
                *misses.entry(kind).or_insert(0usize) += 1;
                writeln!(
                    diagnostics,
                    "{}",
                    json!({"shard":shard,"row":index,"missed":kind})
                )
                .unwrap();
            }
            rows += 1;
        }
        println!("{rows} prompts checked");
    }
    words.sort_unstable();
    let report = json!({
        "rows":rows, "long_bundles":bundles,
        "max_bytes":longest, "max_words":words.last(),
        "median_words":words[rows/2], "p95_words":words[rows*95/100],
        "non_ascii":unicode, "multiline":multiline, "protected":protected,
        "unchanged_flagged":warned, "warnings":warnings,
        "locks":locks, "missed_locks":failed_locks,
        "mutations":mutations, "misses":misses,
        "source_probes":probes, "undetected":undetected,
    });
    println!("{report}");
    fs::write(
        "target/magpie/report.json",
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    assert_eq!(rows, 300000);
    assert_eq!(locks, rows);
    assert_eq!(probes["number"], 1009);
    assert_eq!(probes["identifier"], 422);
    assert_eq!(probes["removed qualifier"], 81);
    assert_eq!(failed_locks, 0);
    assert_eq!(warned, 0);
    assert!(bundles > 0);
    assert!(misses.is_empty());
    assert!(undetected.is_empty());
}
