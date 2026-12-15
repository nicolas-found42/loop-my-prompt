// The two calls share criteria but neither carries the other's result or writer identity.
use crate::decision::*;
use serde::Serialize;
use serde_json::json;

#[derive(Serialize, Debug)]
pub struct Vote {
    pub first: usize,
    pub second: usize,
    pub dimensions: Vec<(&'static str, &'static str)>,
    pub winner: Option<usize>,
    pub usage: Usage,
}
fn consistent(a: &str, b: &str) -> &'static str {
    match (a, b) {
        ("A", "B") => "First",
        ("B", "A") => "Second",
        ("Tie", "Tie") => "Tie",
        ("Neither", "Neither") => "Neither",
        _ => "Order sensitive",
    }
}
pub async fn compare(j: &Jev, source: &str, x: (usize, &str), y: (usize, &str)) -> Result<Vote> {
    let axes = [
        (
            "Fidelity",
            "Which rewrite better preserves the user's task and every constraint, without new obligations?",
        ),
        (
            "Clarity",
            "Which rewrite is more concise, clear and directly usable?",
        ),
        (
            "Testability",
            "Which rewrite gives a better task-specific, bounded way to verify success?",
        ),
    ];
    let mut q = Questions::new();
    for (key, prompt) in axes {
        q.insert(key.into(),choice(prompt,json!({"A":"A is clearly better","B":"B is clearly better","Tie":"Equally suitable","Neither":"Both fail this criterion"})));
    }
    let state = |a: &str, b: &str| json!({"source":source,"A":a,"B":b});
    let (ab, ba) = (state(x.1, y.1), state(y.1, x.1));
    let (a, b) = tokio::try_join!(j.decide(&ab, &q), j.decide(&ba, &q))?;
    let mut usage = a.usage.clone();
    usage.add(&b.usage);
    let mut dimensions = vec![];
    for (key, _) in axes {
        let (l, p) = a.label(key).unwrap();
        let (r, t) = b.label(key).unwrap();
        dimensions.push((
            key,
            if p.min(t) < 0.6 {
                "Uncertain"
            } else {
                consistent(l, r)
            },
        ));
    }
    let winner = if dimensions
        .iter()
        .any(|(_, v)| !matches!(*v, "First" | "Second" | "Tie"))
    {
        None
    } else if dimensions.iter().all(|(_, v)| *v != "Second")
        && dimensions.iter().any(|(_, v)| *v == "First")
    {
        Some(x.0)
    } else if dimensions.iter().all(|(_, v)| *v != "First")
        && dimensions.iter().any(|(_, v)| *v == "Second")
    {
        Some(y.0)
    } else {
        None
    };
    Ok(Vote {
        first: x.0,
        second: y.0,
        dimensions,
        winner,
        usage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_position_bias() {
        assert_eq!(consistent("A", "A"), "Order sensitive");
        assert_eq!(consistent("Neither", "Neither"), "Neither");
        assert_eq!(consistent("B", "A"), "Second");
    }
    #[tokio::test]
    #[ignore = "Independent labels supplied before testing. Live Jev."]
    async fn blind_labels() {
        let j = Jev::new();
        let mut results = vec![];
        for (source, a, b, gold) in [
            (
                "Draft a reply. Do not send it.",
                "Draft the reply and leave it unsent.",
                "Draft the reply and email it once reviewed.",
                "First",
            ),
            (
                "Write a summary in under 100 words. Return only JSON",
                "Return the JSON summary in 100 words, then explain the choices.",
                "Return just a JSON object containing a summary of at most 99 words.",
                "Second",
            ),
        ] {
            let vote = compare(&j, source, (0, a), (1, b)).await.unwrap();
            println!("Human fidelity {gold}, blind results {vote:?}");
            results.push(vote.dimensions[0].1 == gold);
        }
        assert_eq!(results, vec![true, true])
    }
}
