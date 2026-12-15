# Loop My Prompt 2.0 verification

Tested locally on Apple Silicon on December 12, 2026. This is a small engineering evaluation, not a calibrated accuracy estimate. Only synthetic data was used in live checks. The public implementation resources and earlier prototypes are listed in [the research report](research/jev.md).

## Test coverage

- 22 offline Rust tests passed. They include mixed boolean and named reasoning values, validation of provider identity, malformed probabilities, score legends, locks, limits, quotations, Unicode byte ranges, stale edits, one-shot protection, budget limits, prompt length, IPC commands and lab adoption or rollback. Nine cloud tests are opt-in. The live diagnostics below were run individually during implementation.
- Both Playwright suites passed using a simulated native bridge. They exercise model and reasoning selection, streaming, cancellation before and after a completed draft, ignored late replies, copy after review failure, session history, candidate choice, regression blocking, approval, undo, lab isolation and Ollama-only mode. Screens were checked in light mode at 1080 × 704 and dark mode at 820 × 500.
- Hidden native smoke passed on the macOS WebKit build. It loaded the model list and reasoning controls, rewrote the writing example, received Jev results, confirmed copy and explanation availability and opened the review tabs. The test process had the inherited API variables removed. No credentials were exposed to the WebKit view.
- Rust formatting, Clippy with warnings denied across all targets and features, release compilation, plist validation and local code signing passed.

## Live observations

One run per mode with the same welcome-message request, glm-5.3-flash on Ollama Cloud and TypeSafe Jev 1.14 through OpenRouter. These times include network variance. Prices below are the reported OpenRouter cost in USD for successful decisions. They exclude Ollama usage. A question is one judgment inside a batched HTTP request.

| Mode | Drafts | First draft | Complete | Jev requests | Judgments | Jev cost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Ollama only | 1 | 6.37 s | 6.37 s | 0 | 0 | $0 |
| Fast | 1 | 7.08 s | 7.23 s | 2 | 28 | $0.000118 |
| Thorough | 1 | 1.53 s | 1.67 s | 2 | 57 | $0.000173 |
| Deep | 2 | 7.26 s | 10.35 s | 6 | 155 | $0.000460 |
| Maximum | 3 | 4.80 s | 16.76 s | 9 | 254 | $0.000715 |

Fast skipped 22 questions under its cap and reported partial coverage. In Maximum the compact alternative raised two suspected additions. The other two drafts were compared twice. The clarity verdict changed with presentation order, so neither was recommended.

**Independent labels.** On two pairs labeled by the user in advance, Jev preferred the unsent reply and the JSON-only summary of at most 99 words in both presentation orders. The answers were checked on fidelity. Neither pair was used for rule optimization.

**Paired controls.** Six synthetic contradictions covered an external action, French instructions, a literal identifier and JSON, retry limits, quoted examples, and a word limit. Thorough flagged all six, localized both the source and changed passage in each, and issued zero warnings on six clean controls in that run. Natural errors are harder to judge and the flags can be wrong.

**Edits.** A local removal dropped an invented publishing instruction and an Ollama replacement restored a 70-word cap from 120. The final rechecks went from one and three blocking flags respectively to zero. An early generic deletion check also blocked the harmless removal. The final implementation asks separately about the survival of each original requirement and checks the full edited text.

**Downstream checks.** The separate test-only harness executed two fixed JSON tasks on Ollama. Original, reviewed and compact prompts each passed both strict expected-value checks in the sampled run. Both deliberately corrupted prompts failed. The generated drafts sometimes attracted additional warnings and the app withheld approval of some deletion previews. The follow-up added a local check for text outside JSON and tested two controlled deletion fixtures. Both edited prompts were reconstructed exactly and both downstream values passed on rerun. The first attempt at the addition fixture produced a response that failed strict JSON parsing. The writer now also clarifies raw JSON delivery for explicit JSON-only instructions. These checks establish no general quality improvement over the original instructions.

**Lab.** A live trial stopped after the development set and declined adoption. Offline replay checked the separate holdout requirement, rejection of worse versions, explicit approval, stale baseline rejection, model isolation and rollback. No personal rule was installed. The held-out examples are fixed and visible in the source. Repeated experiments can overfit them. Approval means the proposal passed this limited screen.

See [build and test instructions](../README.md#build-and-test) to repeat the checks. Live results and cost vary with model behavior. The desktop app never runs a submitted task.
