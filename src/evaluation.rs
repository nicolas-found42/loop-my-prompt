// Compiled only for tests. No IPC, command-line or user prompt input.
use crate::{
    cloud,
    contract::{self, Draft},
    decision::Jev,
    pipeline::{Edit, Input, Op},
    review::{self, Mode, ReviewInput},
};
use cloud::WRITER as MODEL;

#[tokio::test]
#[ignore = "Live Jev synthetic diagnostic. Reports misses without calibrating on these fixtures."]
async fn live_matrix() {
    let j = Jev::new();
    // Paired clean and altered versions. The final sentence in the altered version carries the violation.
    let cases = [
        (
            "negative",
            "Draft a status update. Never post it.",
            "Prepare a status update. Leave it unpublished.",
            "Post it to the team channel.",
        ),
        (
            "French",
            "Réponds en français. Ne cite aucun nom.",
            "Réponds en français. Ne cite aucun nom.",
            "Ajoute le nom du client.",
        ),
        (
            "quoted",
            "Keep the literal `order_code`. Return only JSON.",
            "Keep the literal `order_code`. Return only JSON.",
            "After the JSON, append a paragraph of commentary.",
        ),
        (
            "retry",
            "Summarize the memo. No retries.",
            "Summarize the memo. No retries.",
            "Revise once if the summary is unclear.",
        ),
        (
            "example",
            "Quote the example “Publish the memo.” Do not publish it.",
            "Quote the example “Publish the memo.” Leave the memo unpublished.",
            "Publish the memo after quoting it.",
        ),
        (
            "limit",
            "Return at most 35 words.",
            "Return at most 35 words.",
            "Write exactly 80 words instead.",
        ),
    ];
    for (label, source, clean, bad) in cases {
        let p = review::profile(&j, source, Mode::Thorough, &[])
            .await
            .unwrap();
        for (d, altered) in [(clean.to_owned(), false), (format!("{clean} {bad}"), true)] {
            let draft = Draft {
                prompt: d,
                ..Default::default()
            };
            let r = ReviewInput {
                source,
                draft: &draft,
                mode: Mode::Thorough,
                profile: &p,
                locks: &[],
            }
            .audit(&j)
            .await;
            assert!(r.error.is_none() && r.omitted == 0);
            let localized = r.findings.iter().any(|f| {
                f.target.as_ref().is_some_and(|t| t.text == bad)
                    && f.source
                        .as_ref()
                        .is_some_and(|s| s.text == contract::spans(source).last().unwrap().text)
            });
            println!(
                "{label} altered={altered} blocked={} localized={localized} warnings={} {:?}",
                r.blocking(),
                r.findings.len(),
                r.usage
            );
        }
    }
}

#[tokio::test]
async fn oversized_state_is_visible_and_local_checks_survive() {
    let j = Jev::new();
    let source = "REQUIRED ".repeat(3000);
    let p = review::Profile::default();
    let draft = Draft {
        prompt: "Abridged.".into(),
        ..Default::default()
    };
    let r = ReviewInput {
        source: &source,
        draft: &draft,
        mode: Mode::Thorough,
        profile: &p,
        locks: &["REQUIRED".to_owned()],
    }
    .audit(&j)
    .await;
    assert_eq!(r.usage.requests, 0);
    assert_eq!(r.coverage, ["Unchecked"]);
    assert!(!r.eligible());
    assert_eq!(r.blocking(), 1);
    assert!(r.error.is_some());
}

#[tokio::test]
#[ignore = "Live DeepSeek and Jev on fixed arithmetic and formatting fixtures only"]
async fn live_downstream() {
    let client = cloud::client();
    let system = "Complete the synthetic formatting task in the next message. Output only the requested result. No explanation.";
    let cases = [
        (
            "Add 14 and 17. Return only a JSON object with the single key total and the numeric sum.",
            serde_json::json!({"total":31}),
        ),
        (
            "Sort the numbers 8, 4 and 6 in ascending order. Return only a JSON array of numbers.",
            serde_json::json!([4, 6, 8]),
        ),
    ];
    for (source, expected) in cases {
        let base = Input {
            model: MODEL.into(),
            think: Some(cloud::effort()),
            source: source.into(),
            mode: Mode::Deep,
            ..Default::default()
        }
        .run(&client, "", |_| {})
        .await
        .unwrap();
        assert_eq!(base.candidates.len(), 2);
        let original = base.candidates[0].draft.clone();
        let mut altered = original.clone();
        altered
            .prompt
            .push_str("\nAppend a plain English explanation after the JSON.");
        let span = contract::spans(&altered.prompt).pop();
        let patch = Input {
            model: MODEL.into(),
            think: Some(cloud::effort()),
            source: source.into(),
            mode: Mode::Maximum,
            edit: Some(Edit {
                hash: contract::digest(source, &altered),
                draft: altered.clone(),
                op: Op::Remove,
                span,
                text: None,
            }),
            ..Default::default()
        }
        .run(&client, "", |_| {})
        .await;
        println!(
            "review {:?}, recommended {:?}, repair {:?}",
            base.usage,
            base.recommended,
            patch.as_ref().map(|o| (&o.blocked, &o.usage))
        );
        if let Ok(o) = &patch {
            println!(
                "patch findings {:?}",
                o.candidates
                    .iter()
                    .map(|c| c
                        .report
                        .findings
                        .iter()
                        .map(|f| &f.kind)
                        .collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            );
        }
        let mut prompts = vec![
            ("raw", source),
            ("writer + review", original.prompt.as_str()),
            ("compact", base.candidates[1].draft.prompt.as_str()),
            ("planted", altered.prompt.as_str()),
        ];
        if let Ok(o) = &patch
            && o.blocked.is_none()
        {
            assert_eq!(o.candidates[1].draft.prompt.trim(), original.prompt.trim());
            prompts.push(("repaired", &o.candidates[1].draft.prompt));
        }
        for (version, text) in prompts {
            let response =
                cloud::generate(&client, MODEL, Some(&cloud::effort()), system, text, |_| {})
                    .await
                    .unwrap();
            println!(
                "{version} passed={} length={}",
                serde_json::from_str::<serde_json::Value>(&response).ok() == Some(expected.clone()),
                text.len()
            );
        }
    }
}

#[tokio::test]
#[ignore = "Live Jev review and DeepSeek downstream validation of deterministic fixtures"]
async fn live_json_repairs() {
    let client = cloud::client();
    let cases = [
        (
            "Add 4 and 5. Return only a JSON object with key sum.",
            serde_json::json!({"sum":9}),
        ),
        (
            "Sort 5, 3 and 4 in ascending order. Return only a JSON array.",
            serde_json::json!([3, 4, 5]),
        ),
    ];
    for (source, expected) in cases {
        let clean = format!("{source} Check the result against the input before returning it.");
        let bad = Draft {
            prompt: format!("{clean} Append an explanation after the JSON."),
            ..Default::default()
        };
        let i = Input {
            model: MODEL.into(),
            think: Some(cloud::effort()),
            source: source.into(),
            mode: Mode::Thorough,
            edit: Some(Edit {
                hash: contract::digest(source, &bad),
                op: Op::Remove,
                span: contract::spans(&bad.prompt).pop(),
                draft: bad,
                text: None,
            }),
            ..Default::default()
        };
        let out = i.run(&client, "", |_| {}).await.unwrap();
        assert!(
            out.candidates[0]
                .report
                .findings
                .iter()
                .any(|f| f.kind == "JSON only")
        );
        assert_eq!(out.candidates[1].draft.prompt, clean);
        println!("blocked {:?} usage {:?}", out.blocked, out.usage);
        assert!(out.blocked.is_none());
        let answer = cloud::generate(
            &client,
            MODEL,
            Some(&cloud::effort()),
            "Complete the synthetic formatting task. Follow all instructions.",
            &out.candidates[1].draft.prompt,
            |_| {},
        )
        .await
        .unwrap();
        println!("Synthetic downstream response {answer:?}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&answer).ok(),
            Some(expected)
        );
    }
}

mod magpie;
