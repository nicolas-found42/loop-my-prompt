# Loop My Prompt

A Rust desktop app for macOS. It turns a prompt into a copy-ready version with observable checks, evidence-based corrections and a stopping condition. It also explains what changed. It has no tools to carry out the task inside the prompt.

## Workspace

Version 2.1 separates the editable source on the left from the charcoal rewrite pane on the right. The word count belongs to the source. **Intelligence** controls review depth. Select the provider disclosure at the bottom to inspect the data route. The toolbar contains **Improvements**, session history and the new prompt button. A check mark on the review row means the completed review raised no flags. Read the label for partial, stopped, local-only and dismissed results.

## Getting started

Launch **Loop My Prompt** from Applications. Choose a provider and model from the cloud menu, type or paste your prompt, and press **⌘ Return**. Try a built-in writing, coding or research example to see the flow. This version starts on OpenCode Go with DeepSeek V4.1 Flash at High, even if you used a different provider before upgrading. Use the model and reasoning menus to change the writer manually. Later launches restore your selections. Opening the cloud menu refreshes the current provider’s model list in the background. Browsing another provider fetches its list immediately. Click a model to switch. The status bar shows which provider will receive the next rewrite.

- **Copy** copies the rewrite without its outer fence or explanation. If a model responds with a question or unrecognized format, check the full **Model response** before copying it.
- **Use as input** puts a rewrite in the editor. **⌘ N** starts a fresh draft.
- **Esc** cancels the current request locally. The provider may already have processed some or all of it.
- The history button shows up to 20 rewrites and drafts from the current session. Closing the window quits the app. Save any text you want to keep before quitting.
- Check hard constraints before using a rewrite. Different models can interpret the same prompt differently.

## Reasoning

Open **Reasoning** beside the model picker. The app checks the selected provider when you choose a model or refresh the model list. Use the refresh button in **Reasoning** to check again without switching models. Choosing **Default** or a row marked **Default** removes your override. Other choices are saved per provider and model, then validated against the latest settings before reuse. The same choice applies to rewrites and repairs. Background improvements always use OpenCode Go with DeepSeek V4.1 Flash at High. History shows the setting used when the rewrite started.

Ollama reports [thinking controls](https://docs.ollama.com/capabilities/thinking) through its model details. [OpenCode Go and Zen](https://opencode.ai/docs/console/api/models) report reasoning capabilities in the catalog. For example, a model advertising `low`, `high` and `max` offers those three levels plus the provider default when the default is unspecified.

Some catalogs only report names, aliases or a reasoning flag. For these, the app matches the live entry to the supported controls for [Z.ai](https://docs.z.ai/api-reference/llm/chat-completion), [Mistral](https://docs.mistral.ai/inference/conversations/reasoning), [MiniMax](https://platform.minimax.io/docs/api-reference/text-openai-api), [Groq](https://console.groq.com/docs/reasoning) and [Meta](https://dev.meta.ai/docs/reasoning). Explicit provider settings take priority. Models without known controls use their defaults. If a lookup fails you can retry or rewrite without an override.

## Intelligence and review

**Thorough** is the initial setting. It sends the submitted text and completed draft, including relevant explanation bullets, to TypeSafe Jev 1.14 through OpenCode Go. Choose **Model only** before submitting to keep Jev off for rewrites, reviews and edits. The app remembers this choice on this Mac. Automatic improvements use separate OpenCode Go calls in every mode, including Model only.

| Intelligence | Maximum drafts | Maximum Jev questions for one fresh rewrite |
| --- | ---: | ---: |
| Model only | 1 | 0 |
| Fast | 1 | 30 |
| Thorough | 1 | 100 |
| Deep | 2 | 252 |
| Maximum | 3 | 556 |

Question counts depend on prompt and draft length. Jev answers groups of questions per request. Manual rechecks, edits and automatic improvements use separate budgets. Review shows the cost reported by OpenCode Go for successful Jev calls. A reported cost of zero can still consume plan allowance. Failed, cancelled or partly completed calls can also incur charges. Model provider usage is separate.

1. Select a phrase in the source and click **Lock**. Exact locks are supplied to the writer, checked locally and used to prioritize the review. Edit locks in the same menu or under **Requirements**. They are checks, not a guarantee that the writer complies.
2. Copy a completed first draft immediately, or open **Review** when checking finishes. Esc stops remaining work and keeps a completed draft. A plain response, including a clarification or refusal, is left alone.
3. Inspect the passages behind a finding. Dismiss hides an alert for that draft. It leaves the requirements and ranking intact. **Requirements** shows coverage and **Loop checks** rates the verification steps. Treat probabilities as model judgments. Incomplete or uncertain work needs your attention.
4. Preview a removal or ask the selected model for one replacement where available. A fresh whole-draft review checks for regressions before approval. Protected text, incomplete checks and single-attempt tasks may need a manual edit. **Edit manually** shows the proposed text and any remaining warnings before you choose **Apply edit**. **Undo** returns to the prior version.
5. In Deep or Maximum, use **Drafts** to compare and select alternatives. Eligible pairs are assessed anonymously in both orders. An order-dependent or unclear result does not win a comparison. The app keeps your starting draft selected until you choose another.

The app sends your entire prompt without a local byte cap. The selected provider’s context and request limits still apply. You can lock up to 32 passages. If the serialized Jev review state exceeds 21,000 bytes, the app keeps the rewrite and reports the incomplete review. For sources beyond that window even Deep and Maximum return a single draft with local checks. Question sets are bounded by count and byte size. The app keeps local checks available and reports missing coverage. Long passages, complex schemas, quoted instructions and multilingual text can lead to missed or unnecessary flags. See [verification notes](docs/verification.md) and [research and primary sources](docs/research/jev.md).

## Automatic improvements

The first successful rewrite starts a background check. A subsequent rewrite starts another check once five rewrites have accumulated and an hour has passed since the last start. A check can use up to **17 OpenCode Go calls** at DeepSeek V4.1 Flash High. Usage may incur charges. There is no fallback model. You can continue writing during a check. Quitting the app stops unfinished work. A timeout, unavailable key or incomplete check leaves the active rule unchanged.

Open **Improvements** to see the current rule and earlier changes. Each entry includes a date, the change, its rationale and expandable test evidence. **All checks** includes inconclusive results and interruptions. **How it works** shows recent counts. Rules that qualify apply automatically to future rewrites across providers. Each new rule replaces the previous automatic rule. The app preserves older per-model rules if the original Lab was enabled.

The app counts actions, including whether accepted manual edits shortened, expanded or restructured a draft. It also counts broad task types, long or structured inputs, locks and review problems. The check uses these counts, the active rule, the previous tested rule and its verdicts. It never submits your original prompts, edited text or draft history to the background model. Counts are indirect signals. A copy alone does not establish that a rewrite worked.

1. DeepSeek proposes a short rule with a reason. A separate request checks its scope. Another request creates a new example for recent patterns and an unrelated example without seeing the rules. Challenges rotate across disciplines and formats.
2. The same model rewrites each test with the current and proposed guidance. Separate requests judge both presentation orders. A third test simulates a 32-stage research and implementation plan with delegated work, review, correction and a stopping condition. The plan includes over 16,468 words when the batch includes a long input or on every fourth check.
3. DeepSeek follows both rewritten plans as text-only exercises. Local checks require all stage IDs in the rewrite and an exact ordered JSON result through the first unresolved failure. No tools run and no outside tasks are delegated.
4. A rule must win at least once with no losses, uncertainty or failed output check. The next check receives the previous result. Synthetic performance on one model cannot guarantee better results on every prompt or provider.

## Connection and privacy

Activate an API key in KeyDeck, click **Sync Env**, then refresh the provider in the cloud menu. The app reads the current key before each request. It checks the private, single-quoted exports in `~/.config/keydeck/env.zsh`, then the macOS login session and inherited environment. It never executes the file and skips it if group or other users have access. Keep keys out of prompts.

| Provider | KeyDeck variable and accepted aliases |
| --- | --- |
| Ollama Cloud | `OLLAMA_CLOUD_API_KEY`, `OLLAMA_API_KEY` |
| OpenCode Go | `OPENCODE_API_KEY`, `OPENCODE_GO_API_KEY` |
| OpenCode Zen | `OPENCODE_ZEN_API_KEY` |
| Z.ai (GLM) | `ZAI_API_KEY` |
| Mistral Vibe | `MISTRAL_API_KEY` |
| MiniMax | `MINIMAX_API_KEY`, `MINIMAX_CODING_API_KEY` |
| Groq | `GROQ_API_KEY` |
| Meta Coding Plan | `META_MUSE_API_KEY`, `META_API_KEY` |

Ollama uses [tags](https://docs.ollama.com/api/tags) and [chat](https://docs.ollama.com/api/chat). The other providers use their own model lists and streaming Chat Completions endpoints. OpenCode Go and Zen use separate keys and [inference routes](https://opencode.ai/docs/console/api/inference/). OpenCode receives a random routing ID for the app session. Z.ai uses the [Coding Plan endpoint](https://docs.z.ai/devpack/notice/api-key-management). Use a Meta Model API key for Meta and an inference key for Zen. Usage-only sign-ins in KeyDeck cannot generate text. Model access and charges depend on the selected account.

An internet connection and available account usage are required. Fresh rewrites send the supplied prompt, chosen model, embedded instructions, locks and active writing guidance. A requested repair sends the current draft, passage and finding. All Jev calls use the OpenCode Go key and the [System One API](https://opencode.ai/docs/console/api/inference/) at `https://opencode.ai/inference/go/systemone/v1/systemone` with `jev-1.14`. Switching writers does not change the reviewer. If Go is unavailable, the app keeps the draft with local checks and reports the problem. The review client never falls back to another provider. It masks common secret patterns and email addresses in review payloads on a best-effort basis. The selected model provider receives the original text. Keep sensitive material out of prompts. Neither provider receives the other service’s credentials. The UI uses a private WebKit view and handles model text as text. The app saves the provider and model in `writer.txt` and per-model reasoning overrides in `writer-reasoning.json` under `~/Library/Application Support/Loop My Prompt/`. The same directory holds intelligence.json and the improvement history in lab.json. The app keeps prompt history in memory only. Clipboard copies follow macOS clipboard behavior.

## Build and test

This build targets Apple Silicon macOS. The desktop window uses Tao, Wry and the system WebKit. The Rust client handles credentials, streaming, cancellation, clipboard access and preferences. No local Ollama process or Node runtime is required to run the app.

Install current stable Rust and Apple Command Line Tools, then run these commands from the source folder.

```sh
cargo test --locked --release
cargo clippy --locked --release --all-targets --all-features -- -D warnings
./build-macos.sh
open "target/release/Loop My Prompt.app"
```

The script ad-hoc signs the bundle for local use. Public distribution would require separate Developer ID signing and notarization.

Optional UI tests use Node and Playwright with a simulated backend.

```sh
npm install --no-save --package-lock=false playwright@1.66.0
npx playwright install chromium
node tests/ui.cjs
node tests/providers.cjs
node tests/review.cjs
node tests/screens.cjs
```

The optional tests below use active accounts and consume usage. The native smoke test uses a hidden macOS window and checks a live rewrite, explanation and Jev review. Set `LOOP_SMOKE_LONG=1` with `LOOP_SMOKE=1` to test a 16,468-word synthetic input on OpenCode Go with DeepSeek V4.1 Flash, High reasoning and Maximum review. The evaluation tests use synthetic examples. The live Lab test generates new cases and leaves the local improvement history alone. Live model responses vary.

```sh
cargo test --locked --release live_rewrite -- --ignored --nocapture
LOOP_SMOKE=1 cargo run --locked --release --features smoke
cargo test --locked --release -- --ignored --test-threads=1 --nocapture
```

See the [Magpie benchmark](docs/magpie.md) for the pinned 300,000-prompt offline test and opt-in live DeepSeek and Jev evaluation.

## Source

The app embeds Microsoft’s [loop-my-prompt skill](https://github.com/microsoft/power-cat-skills/tree/aefc419f1cb953bf26faf9bd315f5e321e989880/plugins/loop-my-prompt) from commit `aefc419f1cb953bf26faf9bd315f5e321e989880`. The instructions and Microsoft MIT license are in [upstream](upstream/). The app adds guidance for context, constraints, dependencies, verification and stable display headings while preserving the user’s language.
