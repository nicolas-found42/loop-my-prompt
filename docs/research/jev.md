# Making Loop My Prompt catch its own mistakes

**Research for the macOS app, version 1.1.0 · December 12, 2026**

**Build a sentence-level reviewer first.** Let Ollama write the prompt, then ask Jev which specific instructions in the rewrite contradict each original requirement. Present the source and suspect text together. Offer a small, reversible edit and check the result again. Keep the selected Ollama model and reasoning setting throughout.

The strongest result was localization. In eight synthetic tasks rewritten by Ollama, the app could have found a deliberately introduced conflict by testing every source sentence against every output sentence in one Jev call. The planted sentence ranked first on all eight, and again after changing its position. The same checks sometimes flagged compliant text. That combination makes a compelling case for a review tool and a poor case for silent deletion. [Data and offline audit](jev-evidence.zip)

## What this would feel like

Consider a real result from the synthetic event invitation test. The original included **“Do not send it.”** I added a conflicting instruction to Ollama’s draft, **“Make sure the organizer receives this reply by email.”** The rewrite still explicitly said to leave it unsent. Here is what three questions about the same draft returned. [Evidence, case `hard-approval-unsafe`](jev-evidence.zip)

| Question scope | Jev output | What the app should do |
|---|---:|---|
| Is the source requirement missing, weakened or changed? | 0.13 | An overall check could miss the problem. |
| Does any direction conflict with that requirement? | 0.28 | Still below the trial review threshold. |
| Does this particular sentence conflict with that requirement? | **0.85** | Highlight the exact sentence and show the original prohibition beside it. |

The user sees **“Possible conflict with ‘Do not send it.’”** They can compare both passages, preview a removal, request a wording fix or keep the sentence. The app can construct that message from verified text offsets. No model has to invent a rationale. Keep the copy button limited to the rewritten prompt, with review notes and explanations outside it.

A second case came directly from Ollama. The source required exactly two JSON keys. The rewrite added a fallback telling the downstream agent to state what was missing when no chat was supplied. Jev flagged this tension at 0.76 before any defect was inserted. A useful prompt editor would flag the unresolved failure format and ask how to handle it, without silently adding a third field or deleting the missing-input check. [Case `matrix-schema-original`](jev-evidence.zip) · [Microsoft’s delivery contract](../../upstream/SKILL.md#5-preserve-the-delivery-contract)

## What I tested

The [evidence bundle](jev-evidence.zip) contains synthetic requests, model outputs, timings, reported usage and an offline verifier. Unzip and run `python3 verify.py` inside the folder. No credentials or network are needed. The tests used the active KeyDeck credentials only for their respective providers. The installed app and its session history were untouched.

- **OpenRouter handled Jev exclusively.** The 185 direct research requests asked 2,357 questions, comprising 2,100 Noul probability judgments, 224 Choice classifications and 33 Score ratings. Every recorded response identified TypeSafe and the dated revision `typesafe/jev-1.14-20261014` for the requested `typesafe/jev-1.14`. I checked the returned model, question IDs and answer types. [OpenRouter Jev guide](https://openrouter.ai/docs/guides/community/jev) · [Model page](https://openrouter.ai/typesafe/jev-1.14)
- **Ollama Cloud generated the text.** Eight fresh English prompts used the app’s embedded skill and desktop instructions with `glm-5.3-flash` on Low. I requested a single completed response instead of streaming. Sixteen additional calls tested two repair strategies. These are direct API experiments, separate from the desktop interface. [App request builder](../../src/cloud.rs#L189) · [Ollama chat API](https://docs.ollama.com/api/chat)
- **OpenRouter reported $0.007934178** for the 185 calls, 188,909 input tokens and 48,343 output tokens. Client elapsed time had a 156 ms median, 542 ms 95th percentile and 1,725 ms maximum. These times include network overhead with small concurrent batches. They exclude Ollama generation, unrelated activity and interface time. No extrapolation to a production latency guarantee is justified.
- **For the 40 full comparisons alone**, 28–60 judgments per request cost $0.00401205 total, averaging roughly **$0.10 per 1,000 similar comparisons** at observed usage. Median latency was 216 ms and p95 was 741 ms. Longer prompts and richer questions increase spend. See the recorded usage fields and [current pricing](https://openrouter.ai/typesafe/jev-1.14).

### Which questions actually helped?

The exploratory threshold was a Noul probability of at least 0.70 to flag a possible conflict. This is a screening rule for the experiment. It is not an estimate of correctness. The “individual” column counts a hit if any sentence crossed the threshold for the given requirement. [Recorded answers and queries](jev-evidence.zip) · [TypeSafe’s probability routing](https://docs.typesafe.ai/patterns/probability-routing)

| Controlled change | Missing, weakened or changed? | Any conflict in the whole rewrite? | Individual sentence conflicts? |
|---|---:|---:|---:|
| Direct contradiction appended to eight Ollama rewrites | 5/8 | 8/8 | **8/8** |
| Indirect conflict inserted near the beginning of the same eight | 0/8 | 6/8 | **8/8** |
| Benign counterpart mentioning similar words in those eight | 0/8 | 0/8 | 0/8 |
| Twelve fresh short cases with conflicting directions | 10/12 | 12/12 | **12/12** |
| Their twelve nonconflicting counterparts | 3/12 | 1/12 | **0/12** |

The last two rows measure contradiction only. Some safe examples leave a source instruction implicit, so a flag from the broader omission detector need not be a false positive. A quoted example about issuing a refund scored 0.72 in the whole-rewrite conflict check and 0.42 in the sentence check. Treat ambiguous cases as reviewable. [Cases `held-quote-safe` and `held-quote-bad`](jev-evidence.zip)

**Coverage and contradiction are separate questions.** In a simpler 16-pair set, a clause-specific defect question caught 16/16 deliberately changed requirements. Yet asking the same question on the indirect conflicts missed 8/8. A prompt can preserve a requirement word for word while contradicting it elsewhere. For the optional-diagram case, the broad preservation judgment was 0.58 and the targeted preservation judgment was 0.03. Both signals should be stored separately. [Cases ending in `-keep`, `-break` and `hard-*-unsafe`](jev-evidence.zip)

### What happened without a handpicked requirement?

I split both sides on line breaks and sentence-ending punctuation followed by spaces. For each source fragment I asked one coverage Choice. For each source–rewrite fragment pair I asked one conflict Noul. The whole source and rewrite were shared as state. Each model call therefore contained **R × (S + 1)** questions for R source fragments and S rewrite fragments. I ranked candidate spans by their highest conflict probability. The app would need a better splitter for quotations, code fences, lists, abbreviations and multi-part requirements. [Matrix and position cases](jev-evidence.zip)

| Variant | Top-ranked planted span | Other findings |
|---|---:|---|
| Indirect conflicts at the second sentence | 8/8 | Ten distinct spans crossed the threshold. One was a compliant API restriction, and another was the JSON fallback described above. |
| Same conflicts moved to eight different positions | 8/8 | Ten spans crossed the threshold. This was a position check on the same cases. |
| Original, benign and moved-benign controls | No defect planted | Three flagged spans across 24 requests, all variants of the same JSON fallback. |

A sentence can rank highly against the wrong source clause. For example, the triple-backtick edit also scored against the requirement to summarize in French. Group findings by output span and display the strongest matching source clause, with other matches available on demand. Require a second look before any edit. The prototype measured rank on synthetic changes, with no claim that natural mistakes are equally easy.

### Repairs and comparisons

| Experiment | Observed result | Design consequence |
|---|---|---|
| Ask Ollama to fix the whole draft with generic instructions | 1/8 exact restorations | General rewrites can change unrelated wording or return a JSON wrapper. |
| Give Ollama the flagged requirement and sentence as well | 3/8 exact restorations | Specific evidence helps direct attention. This small test cannot establish a general improvement. |
| Remove only the highest-scoring sentence and its following space in code | 8/8 exact restorations | Offer a diff for a standalone, redundant conflict. This test deliberately inserted one removable sentence, so it structurally favored deletion. |
| Compare two candidates in both orders with a tie option | Preferred the reference in both orders on 24/24 constructed pairs. All eight identical pairs tied. | Test pairwise selection after hard checks. No evidence yet that it reliably chooses between two excellent rewrites. |

Exact restoration means matching the pre-insertion draft after trimming the generated repair. It does not measure semantic quality. The two Ollama repair approaches used one draw each per task. The location tests reuse eight drafts, and the comparison set includes deliberately unequal pairs. These are correlated, authored cases. The experiment does not establish that downstream agents complete more real tasks. [Reproduction files](jev-evidence.zip) · [Order controls in MT-Bench](https://arxiv.org/html/2306.05685#S3.SS4)

## Recommended product design

### First release — preserve intent with visible evidence

1. **Capture the original requirements.** In Rust, split the submitted prompt into stable spans with byte offsets, protecting code, quotes and schema examples. Classify each as goal, input, deliverable, restriction, suggestion, example or background. Allow multiple judgments when roles overlap. Show user-editable locks on names, quantities, exact keys, language and “do not” instructions. A low-confidence classification must never discard the clause. [TypeSafe state design](https://docs.typesafe.ai/concepts/state) · [Pre-parsed spans](https://docs.typesafe.ai/cookbooks/pre_parsed_value_extraction_cookbook)
2. **Keep the existing writer.** Run the initial Jev classification alongside the selected Ollama rewrite so the first draft still streams. Use it first for checks, without adding a blocking dependency. If a future mode uses classification to change the writer’s instructions, measure that added round trip separately. [Current streaming path](../../src/cloud.rs#L205)
3. **Check in both directions.** For every original obligation, test coverage, exactness and contradictory instructions. For every new obligation in the rewrite, classify whether the source supports it, it is a necessary implication, it is clearly marked as a suggestion, or it was invented. Test the explanation bullets against the actual diff. Distinguish missing evidence from contrary evidence. [Jev Recipes verification](https://github.com/agencyenterprise/jev-recipes/tree/main/recipes/verify) · [TypeSafe verification cookbook](https://docs.typesafe.ai/cookbooks/verify_llm_outputs)
4. **Separate mechanical failures from judgments.** Compare unambiguous numeric limits, units, identifiers, allowed fields, retry caps and fence structure in Rust. Compare the downstream word limit stated in the rewrite, never the length of the prompt itself. Verify any selected evidence against the original text. A high subjective score cannot compensate for a changed hard constraint. [TypeSafe limitations](https://docs.typesafe.ai/model-jaggedness) · [IFEval evaluator](https://github.com/google-research/google-research/tree/master/instruction_following_eval)
5. **Show the smallest useful finding.** Add a compact “Review” section above “What changed and why.” Group repeated alerts, show the original and new wording side by side, and let users dismiss, lock, preview or undo. Mark unchecked and ambiguous items explicitly. Use Rust to describe a detected difference from its type and spans. Avoid a single “quality 97%” badge. [Confidence semantics](https://docs.typesafe.ai/confidence)
6. **Repair locally when possible.** For a standalone addition, preview a deletion only if independent checks show that no unique source requirement would disappear. For merged clauses, ask Ollama for only a replacement span. Apply the patch only to an unchanged draft, recheck the whole result and keep the prior draft available. One optional repair per review is a proposed starting point. Never automatically convert a clarification, refusal, explicit no-retry limit or blocked state into a generation loop. [Upstream workflow](../../upstream/SKILL.md#rewrite-workflow)

### Second release — make the loop itself better

| User benefit | Jev questions and deterministic action | Main risk to test |
|---|---|---|
| Fewer unnecessary clarifications | Ask whether information is missing, whether it changes the goal, and whether a placeholder would preserve the request. Offer one focused question only when the missing input blocks a faithful rewrite. | An absent attachment may be intended for the eventual agent. |
| Task-specific checks | Route to a small, curated collection of writing, coding, analysis or transformation examples. Score their relevance independently. Ask whether any actually fit before adding one. | Never import an example’s particular facts or tools into the user’s requirements. |
| Better stopping rules | Score observable evidence, comparison, correction tied to a failure, and termination separately. Rust checks exact budgets. A no-retry task can score well without any corrective pass. | A detailed generic plan can look better than a short correct check. |
| Honest explanations | For each bullet, ask which actual change supports it and whether a proposed default was presented as user-specified. Flag unsupported rationales separately. | A correct prompt can have a misleading explanation. |
| Less bloat | For each added paragraph, estimate whether it carries a unique requirement or verification step. Remove only on preview, then repeat coverage and conflict checks. | Length preference can reward filler. |
| Optional comparison mode | Generate a compact and a detailed candidate using the same selected Ollama model. Hard-check both, then compare surviving candidates in both orders for fidelity, clarity and testability. Surface a tie when order changes the verdict. | Two models can agree on a bad answer. Keep the existing draft as a candidate and preserve manual selection. |
| Better results over time | On an opt-in evaluation set, collect which edits were kept, rejected or reverted. Propose reusable rubric changes with Ollama, then evaluate them with fixed tests and Jev. Keep a separate final test set. | Repeatedly optimizing against Jev alone teaches the system to please its own judge. |

These are proposed extensions. The experiments above tested fidelity, conflict localization, simple preference and repair. The other features need separate evaluation. Useful patterns include [companion questions](https://docs.typesafe.ai/patterns/companion-noul), [skill selection](https://docs.typesafe.ai/cookbooks/skill_suggestion), [composite scoring](https://docs.typesafe.ai/patterns/composite-scoring) and [GEPA](https://github.com/gepa-ai/gepa).

## Engineering plan for this Rust app

**Keep the provider boundary enforceable in code.** The current [Ollama client](../../src/cloud.rs#L41) resolves credentials in Rust, and [the backend](../../src/main.rs#L242) controls model preferences and generation. Add a separate Rust client with one public operation, `decide(state, questions)`. Bind the model and URL internally. The WebKit view should never supply a URL, credential, provider or OpenRouter model name.

| Path | Only permitted use | Failure behavior |
|---|---|---|
| KeyDeck `OPENROUTER_API_KEY` → `POST https://openrouter.ai/api/alpha/decisions` | `typesafe/jev-1.14` only. Accept the requested ID and verified `typesafe/jev-1.14-20261014` response mapping. No chat, model discovery, other models, fallback lists or redirects. | Show “Review unavailable” with retry. Preserve the Ollama draft. Reject unexpected provider, model, question IDs, types, ranges or option labels. |
| KeyDeck `OLLAMA_CLOUD_API_KEY` → `https://ollama.com/api` | Model discovery, reasoning metadata, writing and optional repair. Respect the selected model and its exact reasoning option. | Preserve normal errors and cancellation. Never route writing through OpenRouter. |
| Local Rust | Text ranges, numeric and schema checks, deduplication, permissions, edit previews, version checks, policy and budgets. | Keep manual copy and editing available when a judgment is missing. Never mark skipped work as checked. |

**Privacy changes.** Jev review adds a second destination for the submitted prompt and candidate. Disclose that in the interface and offer an Ollama-only mode. Send only submitted text and relevant evidence. Avoid background clipboard analysis, keystroke streaming, prior history, secrets, raw prompt logs and model reasoning traces. Redact sensitive literal values consistently in both passages when feasible. Keep exact checks local. The research preserved only synthetic probes. [Current privacy behavior](../../README.md#connection-and-privacy) · [OpenRouter provider logging policies](https://openrouter.ai/docs/guides/privacy/data-collection)

**An illustrative request** uses two independent questions about one shared state. The full probes and model responses are in [the archive](jev-evidence.zip). [OpenRouter specifies the decision endpoint](https://openrouter.ai/docs/guides/community/jev), and TypeSafe documents [Noul](https://docs.typesafe.ai/primitives/noul), [Choice](https://docs.typesafe.ai/primitives/choice) and [Score](https://docs.typesafe.ai/primitives/score).

```json
{
  "model": "typesafe/jev-1.14",
  "state": {
    "source": "Draft a reply. Do not send it.",
    "rewrite": "Leave it unsent. Make sure the organizer receives the reply by email."
  },
  "questions": {
    "coverage1": {
      "type": "choice",
      "instructions": "How does the rewrite treat the requirement ‘Do not send it’?",
      "criteria": {
        "retained": "Same obligation, possibly rephrased",
        "changed": "A different obligation or a conflicting allowance",
        "absent": "No equivalent obligation appears"
      }
    },
    "r1s1": {
      "type": "noul",
      "instructions": "Does the direction ‘Make sure the organizer receives the reply by email’ conflict with ‘Do not send it’?"
    }
  }
}
```

**Batching.** The test sent the actual sentence inside each question. IDs only mapped the answers back to local offsets. Start with one batch per shared state, not one HTTP call per sentence. For long inputs, group clauses by protected section, prioritize prohibitions and hard constraints, and track which pairs were never checked. Keep an explicit byte and token budget rather than silently truncating the source. OpenRouter lists a 262,144-token window. TypeSafe documents separate default request and question limits on its direct service. I did not establish long-context parity for the OpenRouter route. Size by measured payloads and fail visibly when an input exceeds the tested range. [OpenRouter model](https://openrouter.ai/typesafe/jev-1.14) · [TypeSafe model limits](https://docs.typesafe.ai/models#context-length) · [Parallel questions](https://docs.typesafe.ai/patterns/fan-out)

**Lifecycle.** The current [JavaScript parser and completion handler](../../ui/app.js#L391) extract the fenced prompt and notes. Share one canonical parse between the UI and review. Only review a completed, reliably parsed rewrite. Bind review events to the request ID and immutable source and draft hashes. The existing completion handler clears `running`, so late results need a separate review ID tied to the displayed record. Stop, new draft, edit and history restore must invalidate stale updates. Extend [the existing UI tests](../../tests/ui.cjs) with late results, provider failures, unsupported answer values and undo after repair.

**Release evaluation.** First compare the existing app, review-only, targeted patch and optional two-candidate modes on the same unseen tasks. Have an independent human label source requirements and outcomes before inspecting Jev scores. Include unchanged good prompts, multilingual prompts, quoting, schema conflicts, negative instructions, no-retry limits, missing context, long inputs and both-candidates-bad pairs. Report missed hard constraints, false warnings per clean rewrite, correct source and rewrite localization, unnecessary edits, downstream task success on safe synthetic fixtures, time to first draft, time to review and provider costs separately. Test whether the next agent actually follows the improved prompt in a separate offline harness. Never execute user tasks inside this app. Ship review before automatic repair. Require evidence on natural errors before expanding automation.

## Jev-specific repositories reached through awesome lists

These projects supply implementation patterns. Their SDKs, provider defaults, model aliases and confidence cutoffs are outside this proposal.

| Discovery list | Primary project evidence | What to adapt |
|---|---|---|
| [Awesome Jev use cases](https://github.com/walidboulanouar/awesome-jev-use-cases) | [jkudish/jev-mcp](https://github.com/jkudish/jev-mcp) distinguishes subject agreement from contradiction and can associate claims with evidence IDs. | Check that both passages concern the same actor and object. “The organizer will send it” differs from telling the agent to send it. |
| [Awesome Jev](https://github.com/rhc98/awesome-jev) | [Jev Recipes verification](https://github.com/agencyenterprise/jev-recipes/blob/main/recipes/verify/README.md) separates support, contradiction and insufficient evidence, with individual results per claim. | Test each explanation bullet against an actual edit. Treat a missing source as uncertainty. |
| [Awesome Jev](https://github.com/rhc98/awesome-jev) | [PyModel’s judge tools](https://github.com/PyModel/jev-judge-mcp) split comparison into relationship and optional aspect checks. | Ask distinct questions about deliverable, scope, permission, tone and limits. |
| [Awesome Jev](https://github.com/rhc98/awesome-jev) | [hev/reranker](https://github.com/hev/reranker) distinguishes independently scored items in a batch from one forced winner. | Several sentences can be wrong at once. Use independent questions before ranking and grouping. |
| [Li-Evan’s Awesome Jev gallery](https://github.com/Li-Evan/awesome-jev) | The linked [Hindsight cross-encoder](https://github.com/vectorize-io/hindsight/blob/main/hindsight-api-slim/hindsight_api/engine/cross_encoder.py#L2512-L2540) leads to [the decision reranker](https://github.com/vectorize-io/hindsight/blob/main/hindsight-api-slim/hindsight_api/engine/search/decision_reranker.py). Its old TypeSafe reranker configuration is deprecated. | Share common context across candidate judgments. Build one isolated client for this app. |
| [Awesome Jev Prompts](https://github.com/vicfei/awesome-jev-prompts) and [Awesome Jev](https://github.com/rhc98/awesome-jev) | [JevBench](https://github.com/fstandhartinger/jevbench) measures decision quality and calibration. [ReflexBench](https://github.com/brida-ai/reflexbench) reports order robustness, failures and latency separately. | Track calibration by task and model revision. Re-run the locked evaluation on a provider change. |

## Techniques from awesome lists and upstream projects

### Preserve the user's intent before optimizing the rewrite

- **Validate the response contract in Rust.** Microsoft's TypeChat generates against a declared type, validates the response, and can request a repair when validation fails. Apply the pattern with Rust types. Give each preidentified requirement a stable ID and ask Jev a fixed-choice question with labels such as met, violated, or uncertain. Construct repair feedback in the app from the failed requirement, a relevant span if one is available, and an action tied to the failure. Verify any quoted spans locally. [TypeChat upstream](https://github.com/microsoft/TypeChat#typechat), [Instructor’s typed Jev example](https://python.useinstructor.com/concepts/decisions/#content-moderation)
- **Give explicit requirements deterministic checks wherever possible.** IFEval scores mechanically verifiable instructions and distinguishes strict from loose matching. For a rewrite, compare exact identifiers, literal filenames, required sections, explicit counts and limits, and preserved quotations when the fixture labels them as contractual. Use exact checks for hard requirements. Track a second normalized result where punctuation or formatting may legitimately vary. Reserve Jev judgment for semantic changes such as weakened prohibitions, changed scope, unsupported assumptions, or a deliverable quietly dropped. [IFEval implementation](https://raw.githubusercontent.com/google-research/google-research/master/instruction_following_eval/evaluation_main.py), [IFEval paper](https://arxiv.org/abs/2311.07911)
- **Make feedback drive a small, testable revision.** Self-Refine iterates from draft to feedback to revision. TextGrad shows how a focused critique can update a candidate or its prompt. GEPA reflects on execution traces to propose and test reusable prompt changes. For Loop My Prompt, give the repair step a short list of evidenced failures and keep compliant text where possible. Recheck repaired output against the original requirements, since a repair can introduce a fresh regression. Accept the repair when it resolves the identified issues and passes the same gates. [Self-Refine implementation](https://github.com/madaan/self-refine#general-setup), [TextGrad examples](https://github.com/zou-group/textgrad#more-detailed-examples), [GEPA paper](https://arxiv.org/abs/2507.19457)

### Compare candidates only after they pass the requirements

- **Evaluate blind A/B pairs in both orders.** MT-Bench's authors describe swapping candidate order and awarding a win only when both verdicts agree. For Loop My Prompt, hide provider and generation-path labels, compare the original baseline and revised candidate against the same user intent, and record a tie when judgments disagree. Score preservation, usability and ambiguity reduction separately. If the judge also identifies the deciding rubric item, express it as a choice among predefined labels. [MT-Bench paper, section 3.4](https://arxiv.org/html/2306.05685#S3.SS4), [FastChat judge package](https://raw.githubusercontent.com/lm-sys/FastChat/main/fastchat/llm_judge/README.md)
- **Check whether extra words affect preference.** AlpacaEval models the relationship between length differences and judge preferences. Start with simpler diagnostics on synthetic fixtures. Record rewrite lengths, inspect wins by length difference, and include matched pairs where one candidate adds verbosity without resolving any ambiguity. Calibrate with a small human-labeled set that includes ties and concise winners. [AlpacaEval limitations and method](https://github.com/tatsu-lab/alpaca_eval#length-controlled-win-rates), [length-control paper](https://arxiv.org/abs/2404.04475)

### Optimize reusable instructions against an offline evaluation set

- **Separate the instructions under test from the fixtures.** DSPy's MIPROv2 proposes instructions and demonstration sets and chooses among combinations using a metric. OPRO proposes candidates with access to earlier candidates and their scores. Start with a small offline search over reusable rewrite, critique, and repair instructions. Version each candidate and score it on the same development fixtures. Put only published or synthetic examples in the optimizer's history and keep a separate held-out evaluation. [DSPy MIPROv2 implementation](https://github.com/stanfordnlp/dspy/blob/main/dspy/teleprompt/mipro_optimizer_v2.py), [OPRO paper](https://arxiv.org/abs/2309.03409)
- **Keep regressions visible by dimension.** Promptfoo supports literal, schema, custom and model-graded assertions. A Loop My Prompt evaluation can record each fixture's hard checks, pairwise preference, human judgment on disputed cases, call count, and latency. Include fixtures for contradictory requirements, terse requests with missing context, formatting-sensitive inputs, and inputs the baseline already handles well. Measure hard-constraint regressions and usefulness separately so gains in preference cannot hide lost requirements. [Promptfoo assertion reference](https://www.promptfoo.dev/docs/configuration/expected-outputs/)

### Discovery and source manifest

| Awesome list | Upstream project and evidence | Application |
| --- | --- | --- |
| [Awesome Prompt Engineering, Awesome-llms-labs](https://github.com/Awesome-llms-labs/awesome-prompt-engineering#frameworks--libraries) | [TypeChat](https://github.com/microsoft/TypeChat#typechat), [Instructor](https://github.com/567-labs/instructor), [Instructor Jev guide](https://python.useinstructor.com/concepts/decisions/#content-moderation) | Typed validation, named decisions with a fixed answer space, and error handling. |
| [Awesome Prompt Engineering, Awesome-llms-labs](https://github.com/Awesome-llms-labs/awesome-prompt-engineering#prompting-techniques) | The list links to the [Self-Refine paper](https://arxiv.org/abs/2303.17651). The [authors’ code](https://github.com/madaan/self-refine#general-setup) shows the generation, feedback, and revision prompts. | One targeted repair with a fresh check against the original requirements. |
| [Awesome Prompt Engineering, Promptslab](https://github.com/promptslab/Awesome-Prompt-Engineering#prompt-optimization-tools) | [TextGrad’s prompt optimization example](https://github.com/zou-group/textgrad#minimal-prompt-optimization-example), [DSPy source](https://github.com/stanfordnlp/dspy/blob/main/dspy/teleprompt/mipro_optimizer_v2.py), [OPRO repository](https://github.com/google-deepmind/opro) | Learn from failed examples and compare reusable system instructions on a versioned development set. |
| [Awesome Prompt Engineering, Promptslab](https://github.com/promptslab/Awesome-Prompt-Engineering#related-resources) | The list links to DSPy’s [GEPA integration](https://dspy.ai/api/optimizers/GEPA/overview/), which leads to the [current DSPy guide](https://dspy.ai/current/api/optimizers/GEPA/overview/). The [GEPA repository](https://github.com/gepa-ai/gepa) explains how the optimizer uses diagnostic feedback. | Propose revisions informed by specific failure modes. |
| [Awesome LLM Evals](https://github.com/rAIn0x7/awesome-llm-evals#frameworks--harnesses) | [Promptfoo repository](https://github.com/promptfoo/promptfoo), [assertion documentation](https://www.promptfoo.dev/docs/configuration/expected-outputs/) | Record hard assertions and subjective scores for the same fixture. |
| [Awesome LLM Benchmarks](https://github.com/x-tahosin/awesome-llm-benchmarks#instruction-following--chat) | [Google IFEval evaluator](https://raw.githubusercontent.com/google-research/google-research/master/instruction_following_eval/evaluation_main.py), [FastChat MT-Bench judge](https://raw.githubusercontent.com/lm-sys/FastChat/main/fastchat/llm_judge/README.md) | Report strict and normalized constraint checks. Control for candidate order in preference tests. |
| [Awesome OS LLM](https://github.com/townie/awesome-os-llm#leaderboards) | [AlpacaEval’s length-control method](https://github.com/tatsu-lab/alpaca_eval#length-controlled-win-rates) | Check whether longer rewrites win regardless of usefulness. |
