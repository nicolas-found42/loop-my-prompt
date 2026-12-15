use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

#[derive(Default, Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Draft {
    pub prompt: String,
    pub notes: String,
    pub plain: bool,
}
pub fn digest(source: &str, draft: &Draft) -> String {
    let bytes = serde_json::to_vec(&(source, draft)).unwrap();
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub fn parse(raw: &str) -> Draft {
    let raw = raw.replace("\r\n", "\n");
    let raw = raw.trim();
    let plain = || Draft {
        prompt: raw.into(),
        plain: true,
        ..Default::default()
    };
    let Some((heading, rest)) = raw.split_once('\n') else {
        return plain();
    };
    let title = |s: &str| s.trim_matches(['#', '*', ':', ' ']).to_ascii_lowercase();
    if title(heading) != "rewritten prompt" {
        return plain();
    }
    let Some((start, body)) = rest.trim_start().split_once('\n') else {
        return plain();
    };
    let c = start.chars().next().unwrap_or(' ');
    let fence: String = start.chars().take_while(|x| *x == c).collect();
    if !matches!(c, '`' | '~') || fence.len() < 3 {
        return plain();
    }
    let mut end = 0;
    for line in body.split_inclusive('\n') {
        if line.trim() == fence {
            let prompt = body[..end].trim_end_matches('\n');
            let tail = body[end + line.len()..].trim();
            let Some((head, notes)) = tail.split_once('\n') else {
                return plain();
            };
            if title(head) != "what changed and why"
                || notes.trim().is_empty()
                || prompt.trim().is_empty()
            {
                return plain();
            }
            return Draft {
                prompt: prompt.into(),
                notes: notes.trim().into(),
                plain: false,
            };
        }
        end += line.len();
    }
    plain()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub protected: bool,
}
impl Span {
    pub fn apply(&self, s: &str, replacement: &str) -> Option<String> {
        if s.get(self.start..self.end) != Some(self.text.as_str()) {
            return None;
        }
        let mut to = self.end;
        if replacement.is_empty() && s[to..].starts_with([' ', '\n']) {
            to += 1
        }
        let mut from = self.start;
        if replacement.is_empty()
            && to == s.len()
            && to == self.end
            && s[..from].ends_with([' ', '\n'])
        {
            from -= 1;
        }
        let mut edited = s.to_owned();
        edited.replace_range(from..to, replacement);
        Some(edited)
    }
}
fn push(v: &mut Vec<Span>, s: &str, begin: usize, end: usize, protected: bool) {
    let raw = &s[begin..end];
    let text = raw.trim();
    if text.is_empty() {
        return;
    }
    let start = begin + raw.len() - raw.trim_start().len();
    v.push(Span {
        start,
        end: start + text.len(),
        text: text.into(),
        protected,
    })
}
pub fn spans(s: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let (mut offset, mut start) = (0, 0);
    let mut fence = String::new();
    let mut close = None;
    let mut braces = 0usize;
    for line in s.split_inclusive('\n') {
        let leading = line.trim_start();
        let finish = offset + line.len();
        if !fence.is_empty() {
            if leading.trim() == fence {
                push(&mut out, s, start, finish, true);
                start = finish;
                fence.clear()
            }
        } else if leading.starts_with("```") || leading.starts_with("~~~") {
            push(&mut out, s, start, offset, true);
            start = offset;
            fence = leading
                .chars()
                .take_while(|c| leading.starts_with(*c))
                .collect();
        } else {
            let mut protected = close.is_some() || braces > 0;
            for (i, c) in line.char_indices() {
                let end = offset + i + c.len_utf8();
                if let Some(stop) = close {
                    if c == stop && !line[..i].ends_with('\\') {
                        close = None
                    }
                    continue;
                }
                if matches!(c, '"' | '“' | '‘' | '`' | '«')
                    || (c == '\''
                        && (i == 0 || line[..i].ends_with(' '))
                        && line[i + 1..].contains('\''))
                {
                    protected = true;
                    close = Some(match c {
                        '“' => '”',
                        '‘' => '’',
                        '«' => '»',
                        _ => c,
                    });
                    continue;
                }
                if matches!(c, '{' | '[') {
                    braces += 1;
                    protected = true
                }
                if matches!(c, '}' | ']') {
                    braces = braces.saturating_sub(1)
                }
                if !matches!(c, '.' | '!' | '?' | ';' | '。' | '！' | '？') {
                    continue;
                }
                let before = &s[start..end];
                let word = before.split_whitespace().next_back().unwrap_or("");
                if braces == 0
                    && (end == s.len()
                        || s[end..].starts_with(char::is_whitespace)
                        || !c.is_ascii())
                    && !["e.g.", "i.e.", "Dr.", "Mr.", "Ms.", "Mrs.", "vs.", "Prof."]
                        .contains(&word)
                    && !(word.trim_end_matches('.').parse::<usize>().is_ok()
                        && before.trim() == word)
                {
                    push(&mut out, s, start, end, protected);
                    start = end;
                    protected = false;
                }
            }
            if braces == 0 && close.is_none() {
                push(&mut out, s, start, finish, protected);
                start = finish
            }
        }
        offset = finish;
    }
    push(&mut out, s, start, s.len(), true);
    out
}
static NO_RETRY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:no (?:retries|retry|revisions?|corrections?)|(?:do not|don't|don’t|never|cannot) (?:retry|revise|try again|re-?draft)|(?:a |one )?single (?:attempt|pass)|(?:(?:only|exactly|just) )?(?:one|1) (?:attempt|pass|try)(?: only)?|(?:zero|0) (?:retries|revisions?))\b").unwrap()
});
pub fn once(s: &str) -> bool {
    NO_RETRY.is_match(s)
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Finding {
    pub kind: String,
    pub reason: String,
    pub source: Option<Span>,
    pub target: Option<Span>,
    pub hard: bool,
    pub probability: Option<f64>,
    pub removable: bool,
}
impl Finding {
    pub fn issue(
        kind: &str,
        reason: impl Into<String>,
        source: Option<&Span>,
        target: Option<&Span>,
        p: Option<f64>,
    ) -> Self {
        Self {
            kind: kind.into(),
            reason: reason.into(),
            source: source.cloned(),
            target: target.cloned(),
            hard: p.is_none(),
            probability: p,
            removable: false,
        }
    }
}
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:(at most|up to|no more than|fewer than|under|less than|at least|no fewer than|no less than|min(?:imum)?(?: of)?|more than|exactly|max(?:imum)?(?: of)?|below|within)\s+)?((?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?|one|two|three|four|five|ten)[- ]*(words?|characters?|sentences?|minutes?|hours?|seconds?|days?|retries|revisions?|(?:corrective )?pass(?:es)?|attempts?|tokens?|pages?|bullets?|paragraphs?|items?|%)(?:\b|$|[., ])").unwrap()
});
static POSTFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\s+or\s+(less|fewer|more|greater)\b").unwrap());
fn limits(s: &str) -> Vec<(String, String, String)> {
    NUMBER
        .captures_iter(s)
        .map(|c| {
            let mut unit = c[3].to_ascii_lowercase();
            unit = match unit.as_str() {
                "corrective passes" | "corrective pass" | "retries" | "revisions" | "revision" => {
                    "retries".into()
                }
                "passes" | "pass" => "pass".into(),
                _ => unit.trim_end_matches('s').to_owned(),
            };
            let mut n = match c[2].to_lowercase().as_str() {
                "one" => "1",
                "two" => "2",
                "three" => "3",
                "four" => "4",
                "five" => "5",
                "ten" => "10",
                x => x,
            }
            .replace(',', "");
            let op = match c.get(1).map(|v| v.as_str().to_lowercase()).as_deref() {
                Some("under" | "fewer than" | "less than" | "below")
                    if matches!(
                        unit.as_str(),
                        "word" | "character" | "sentence" | "token" | "page" | "paragraph" | "item"
                    ) && n.parse::<u64>().is_ok() =>
                {
                    n = n.parse::<u64>().unwrap().saturating_sub(1).to_string();
                    "max"
                }
                Some("under" | "less than" | "below" | "fewer than") => "lt",
                Some(
                    "at least" | "no fewer than" | "no less than" | "min" | "min of" | "minimum"
                    | "minimum of",
                ) => "min",
                Some("more than") => "gt",
                Some("exactly") => "exact",
                Some(_) => "max",
                None => match POSTFIX.captures(&s[c.get(3).unwrap().end()..]) {
                    Some(m) if matches!(m[1].to_ascii_lowercase().as_str(), "less" | "fewer") => {
                        "max"
                    }
                    Some(_) => "min",
                    None => "",
                },
            };
            (unit, n, op.into())
        })
        .collect()
}
fn limit_counts(
    limits: &[(String, String, String)],
) -> std::collections::HashMap<(&str, &str, &str), usize> {
    let mut counts = std::collections::HashMap::new();
    for (unit, n, op) in limits {
        *counts
            .entry((unit.as_str(), n.as_str(), op.as_str()))
            .or_default() += 1;
        // Unqualified numbers can still be retained by an explicit bound.
        *counts.entry((unit.as_str(), n.as_str(), "*")).or_default() += 1;
    }
    counts
}
static EXACT_CONTEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:verbatim|exact(?:ly)?|unchanged|identifiers?|literal(?:ly)?|fields?|keys?|preserve)\b").unwrap()
});
static IDENTIFIER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:[A-Za-z][a-zA-Z0-9]+_[A-Za-z0-9_]+|[a-zA-Z0-9_-]+\.(?:rs|ts|js|py|md|csv|json|toml|yaml|txt))\b").unwrap()
});
static LITERAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"`([^`\n]+)`|"([^"\n]+)"|“([^”\n]+)”"#).unwrap());
static RETRY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:retry|revise|correct|repeat|try again)(?: the (?:draft|output))? (?:once|twice|if|until|as needed)|\b(?:one|two|1|2) corrective (?:pass|revision)").unwrap()
});
static FIELDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:keys|fields)(?: named)?[ :,]+([a-zA-Z0-9_`"‘’“” ,]+)"#).unwrap()
});
fn keys(s: &str) -> Vec<String> {
    let mut fields = Vec::new();
    for c in FIELDS.captures_iter(s) {
        for label in c[1].replace(" and ", ",").split(',') {
            let label = label.trim_matches([' ', '"', '`', '‘', '’', '“', '”']);
            if !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || c == '_') {
                fields.push(label.to_string())
            }
        }
    }
    fields.sort();
    fields.dedup();
    fields
}
fn exact_identifier(haystack: &str, needle: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    haystack.match_indices(needle).any(|(i, _)| {
        !(needle.starts_with(word) && haystack[..i].ends_with(word)
            || needle.ends_with(word) && haystack[i + needle.len()..].starts_with(word))
    })
}
fn fenced(s: &str) -> (usize, bool) {
    let mut open = String::new();
    let mut pairs = 0;
    for l in s.lines().map(str::trim) {
        if open.is_empty() {
            if l.starts_with("```") || l.starts_with("~~~") {
                open = l.chars().take_while(|c| l.starts_with(*c)).collect();
            }
        } else if l == open {
            pairs += 1;
            open.clear()
        }
    }
    (pairs, !open.is_empty())
}
static JSON_ONLY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:only (?:a |an )?(?:valid |single |raw )?json|json(?: object| array)?[- ]only)\b",
    )
    .unwrap()
});
static OUTSIDE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:(?:then|also|finally)[, ]+)?(?:append|prepend|add|include|provide|write|print|output|give|put)\s+[^.!?\n]{0,160}\b(?:after|before|outside|following)\s+(?:of )?(?:the |your )?json\b").unwrap()
});
pub fn needs_raw_json(source: &str) -> bool {
    spans(source)
        .iter()
        .any(|s| !s.protected && JSON_ONLY.is_match(&s.text))
}

pub fn local(
    source: &str,
    requirements: &[Span],
    draft: &str,
    targets: &[Span],
    locks: &[String],
) -> Vec<Finding> {
    let mut found = vec![];
    let (pairs, unclosed) = fenced(draft);
    if unclosed || pairs < fenced(source).0 {
        found.push(Finding::issue(
            "Code fence",
            "Check the boundaries of the fenced examples.",
            requirements.iter().find(|s| s.protected),
            None,
            None,
        ));
    }
    for lock in locks
        .iter()
        .filter(|l| !l.is_empty() && source.contains(l.as_str()) && !draft.contains(l.as_str()))
    {
        let mut f = Finding::issue(
            "Locked text",
            format!("Restore “{lock}” exactly."),
            requirements.iter().find(|r| r.text.contains(lock)),
            None,
            None,
        );
        if f.source.is_none() {
            let start = source.find(lock).unwrap();
            f.source = Some(Span {
                start,
                end: start + lock.len(),
                text: lock.clone(),
                protected: true,
            })
        }
        found.push(f)
    }
    if let Some(req) = requirements
        .iter()
        .find(|r| JSON_ONLY.is_match(&r.text) && !r.protected)
    {
        for t in targets
            .iter()
            .filter(|t| !t.protected && OUTSIDE.is_match(&t.text) && !source.contains(&t.text))
        {
            let mut f = Finding::issue(
                "JSON only",
                "Extra text outside JSON violates the original output format.",
                Some(req),
                Some(t),
                None,
            );
            f.removable = targets.len() > 1 && !locks.iter().any(|l| t.text.contains(l));
            found.push(f);
        }
    }
    let original = limits(source);
    let revised = limits(draft);
    let before = limit_counts(&original);
    let after = limit_counts(&revised);
    // Deduplication is fine. A new value or qualifier alongside fewer
    // mentions of the old limit can mean one occurrence was changed.
    let changed_units: std::collections::HashSet<_> = after
        .keys()
        .filter(|key| !before.contains_key(*key))
        .map(|key| key.0)
        .collect();
    for r in requirements {
        for (unit, n, op) in limits(&r.text) {
            let key = (
                unit.as_str(),
                n.as_str(),
                if op.is_empty() { "*" } else { op.as_str() },
            );
            let count = after.get(&key).copied().unwrap_or_default();
            if count == 0
                || (changed_units.contains(unit.as_str())
                    && count < before.get(&key).copied().unwrap_or_default())
            {
                found.push(Finding::issue(
                    "Limit",
                    format!("Check the original {unit} limit ({n})."),
                    Some(r),
                    targets
                        .iter()
                        .find(|t| limits(&t.text).iter().any(|(u, _, _)| *u == unit)),
                    None,
                ));
            }
        }
        // Check identifiers independently. Quotation marks can surround an
        // entire error message containing multiple distinct identifiers.
        let lower = r.text.to_lowercase();
        let strict = EXACT_CONTEXT.is_match(&r.text);
        let quoted = LITERAL
            .captures_iter(&r.text)
            .filter(|caps| strict || caps.get(1).is_some())
            .filter_map(|caps| caps.iter().skip(1).flatten().next().map(|m| m.as_str()));
        let mut checked = std::collections::HashSet::new();
        for literal in quoted.chain(IDENTIFIER.find_iter(&r.text).map(|m| m.as_str())) {
            if checked.insert(literal) && !exact_identifier(draft, literal) {
                found.push(Finding::issue(
                    "Exact text",
                    format!("Missing “{literal}”."),
                    Some(r),
                    None,
                    None,
                ));
            }
        }
        if lower.contains("exactly") || lower.contains("only") {
            let original = keys(&r.text);
            let output = keys(draft);
            if !original.is_empty()
                && (original.iter().any(|k| !exact_identifier(draft, k))
                    || output.iter().any(|k| !original.contains(k)))
            {
                found.push(Finding::issue(
                    "Output fields",
                    format!("Keep only these fields: {}", original.join(", ")),
                    Some(r),
                    targets.iter().find(|t| FIELDS.is_match(&t.text)),
                    None,
                ));
            }
        }
        if once(&r.text) {
            let retry = targets
                .iter()
                .find(|t| RETRY.is_match(&t.text) && !once(&t.text));
            if !once(draft) || retry.is_some() {
                found.push(Finding::issue(
                    "Attempt limit",
                    "Preserve the single attempt. Remove any retry instruction.",
                    Some(r),
                    retry,
                    None,
                ))
            }
        }
    }
    found
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_and_quoted_identifiers_survive_rewording() {
        let flags = |s: &str, d: &str| local(s, &spans(s), d, &spans(d), &[]);
        for (s, d) in [
            ("Allow at least 1,000 words.", "Allow 1000 words."),
            (
                "A takes 12 days. B takes 12 days.",
                "A takes 13 days. B takes 12 days.",
            ),
            (
                "Under 30 minutes. Under 30 minutes.",
                "30 minutes. Under 30 minutes.",
            ),
            (
                "Log \"invalid account_key argument\".",
                "Log \"invalid account_id argument\".",
            ),
        ] {
            assert!(!flags(s, d).is_empty(), "{s}");
        }
        for (s, d) in [
            ("At least 1,000 words.", "1000 words or more."),
            ("At most 45 minutes.", "45 minutes or less."),
            ("At least 7 days.", "A minimum of 7 days."),
            ("Under 30 minutes. Under 30 minutes.", "Under 30 minutes."),
            (
                "Log \"invalid account_key argument\".",
                "Report an error about account_key.",
            ),
        ] {
            assert!(flags(s, d).is_empty(), "{s}");
        }
    }

    #[test]
    fn quotes_code_and_unicode_survive() {
        let s = "1. Explain “A. B.” now. Keep 0.5%. 山。\n```rs\nlet a=4; b();\n```\n{\"a\":\n 4}";
        let v = spans(s);
        assert_eq!(v.len(), 5, "{v:?}");
        for t in &v {
            assert_eq!(s.get(t.start..t.end), Some(t.text.as_str()))
        }
        assert_eq!(v[2].apply(s, "猫。").unwrap(), s.replace("山。", "猫。"));
        assert!(v[2].apply("short", "").is_none());
    }
    #[test]
    fn parse_only_complete_envelopes() {
        let s = "## Rewritten prompt\n````text\n```rust\nx\n```\n````\n## What changed and why\n- Preserved code.";
        assert_eq!(parse(s).prompt, "```rust\nx\n```");
        for text in [
            "Can you clarify?",
            "```text\nnot a prompt\n```",
            "## Rewritten prompt\n```text\ncut",
        ] {
            assert!(parse(text).plain)
        }
    }
    #[test]
    fn avoid_false_json_warnings() {
        assert!(needs_raw_json("Return only JSON."));
        assert!(!needs_raw_json(
            "Explain ‘Return only JSON.’ to a beginner."
        ));
        let src = "Return only JSON.";
        for d in [
            "Return JSON. Do not append anything after the JSON.",
            "Return JSON. Include the explanation in the JSON.",
            "Quote ‘Write more after the JSON.’",
        ] {
            assert!(local(src, &spans(src), d, &spans(d), &[]).is_empty())
        }
    }
    #[test]
    fn detects_mechanical_drift() {
        for (s, d) in [
            (
                "Return only JSON.",
                "Return JSON. Put comments outside the JSON.",
            ),
            ("Keep `order_id`.", "Keep order_id_2."),
            ("Exactly one attempt.", "Revise once."),
            ("```rs\nx\n```", "x"),
            ("Under 50 words.", "At most 50 words."),
            ("No retries.", "Revise once."),
            ("Keep `user_id`.", "Keep userId."),
            (
                "Exactly two keys, title and body.",
                "Return keys title, body and extra.",
            ),
            ("Use at most two revisions.", "Use three revisions."),
        ] {
            assert!(!local(s, &spans(s), d, &spans(d), &[]).is_empty(), "{s}");
        }
        assert!(
            local(
                "Under 100 words.",
                &spans("Under 100 words."),
                "At most 99 words.",
                &[],
                &[]
            )
            .is_empty()
        );
    }
}
