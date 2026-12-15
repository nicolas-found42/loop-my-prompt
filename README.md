# Loop My Prompt

A Rust desktop app for macOS. It turns a prompt into a copy-ready version with observable checks, evidence-based corrections and a stopping condition. It also explains what changed. It has no tools to carry out the task inside the prompt.

## Workspace

Version 2.1 separates the editable source on the left from the charcoal rewrite pane on the right. The word count belongs to the source. **Intelligence** controls review depth. Select the provider disclosure at the bottom to inspect the data route. The toolbar contains **Lab**, session history and the new prompt button. A check mark on the review row means the completed review raised no flags. Read the label for partial, stopped, local-only and dismissed results.

## Getting started

Launch **Loop My Prompt** from Applications. Choose a provider and model from the cloud menu, type or paste your prompt, and press **⌘ Return**. Try a built-in writing, coding or research example to see the flow. On first launch the app looks for `glm-5.3-flash` on Ollama Cloud. On later launches it loads the last provider and model you selected. Opening the cloud menu refreshes the current provider’s model list in the background. Browsing another provider fetches its list immediately. Click a model to switch. The status bar shows which provider will receive the next rewrite.

- **Copy** copies the rewrite without its outer fence or explanation. If a model responds with a question or unrecognized format, check the full **Model response** before copying it.
- **Use as input** puts a rewrite in the editor. **⌘ N** starts a fresh draft.
- **Esc** cancels the current request locally. The provider may already have processed some or all of it.
- The history button shows up to 20 rewrites and drafts from the current session. Closing the window quits the app. Save any text you want to keep before quitting.
- Check hard constraints before using a rewrite. Different models can interpret the same prompt differently.

## Reasoning

Open **Reasoning** beside the model picker. The app checks the selected provider when you choose a model or refresh the model list. Use the refresh button in **Reasoning** to check again without switching models. Choosing **Default** or a row marked **Default** removes your override. Other choices are saved per provider and model, then validated against the latest settings before reuse. The same choice applies to rewrites, repairs and Lab. History shows the setting used when the rewrite started.

Ollama reports [thinking controls](https://docs.ollama.com/capabilities/thinking) through its model details. [OpenCode Go and Zen](https://opencode.ai/docs/console/api/models) report reasoning capabilities in the catalog. For example, a model advertising `low`, `high` and `max` offers those three levels plus the provider default when the default is unspecified.

Some catalogs only report names, aliases or a reasoning flag. For these, the app matches the live entry to the supported controls for [Z.ai](https://docs.z.ai/api-reference/llm/chat-completion), [Mistral](https://docs.mistral.ai/inference/conversations/reasoning), [MiniMax](https://platform.minimax.io/docs/api-reference/text-openai-api), [Groq](https://console.groq.com/docs/reasoning) and [Meta](https://dev.meta.ai/docs/reasoning). Explicit provider settings take priority. Models without known controls use their defaults. If a lookup fails you can retry or rewrite without an override.

## Intelligence and review

**Thorough** is the initial setting. It sends the submitted text and completed draft, including relevant explanation bullets, to TypeSafe Jev through OpenRouter. Choose **Model only** before submitting to keep Jev off for rewrites, reviews and edits. The app remembers this choice on this Mac. The separate Lab experiment always uses both services and requires an explicit start.

| Intelligence | Maximum drafts | Maximum Jev questions for one fresh rewrite |
| --- | ---: | ---: |
| Model only | 1 | 0 |
| Fast | 1 | 30 |
| Thorough | 1 | 100 |
| Deep | 2 | 252 |
| Maximum | 3 | 556 |

Question counts depend on prompt and draft length. Jev answers groups of questions per request. Manual rechecks, edits and Lab experiments use separate budgets. Charges can apply at both services. Review lists reported OpenRouter costs for successful checks. Failed, cancelled or partly completed calls can also incur charges. Model provider usage is separate.

1. Select a phrase in the source and click **Lock**. Exact locks are supplied to the writer, checked locally and used to prioritize the review. Edit locks in the same menu or under **Requirements**. They are checks, not a guarantee that the writer complies.
2. Copy a completed first draft immediately, or open **Review** when checking finishes. Esc stops remaining work and keeps a completed draft. A plain response, including a clarification or refusal, is left alone.
3. Inspect the passages behind a finding. Dismiss hides an alert for that draft. It leaves the requirements and ranking intact. **Requirements** shows coverage and **Loop checks** rates the verification steps. Treat probabilities as model judgments. Incomplete or uncertain work needs your attention.
4. Preview a removal or ask the selected model for one replacement where available. A fresh whole-draft review checks for regressions before approval. Protected text, incomplete checks and single-attempt tasks may need a manual edit. **Edit manually** shows the proposed text and any remaining warnings before you choose **Apply edit**. **Undo** returns to the prior version.
5. In Deep or Maximum, use **Drafts** to compare and select alternatives. Eligible pairs are assessed anonymously in both orders. An order-dependent or unclear result does not win a comparison. The app keeps your starting draft selected until you choose another.

The app sends your entire prompt without a local byte cap. The selected provider’s context and request limits still apply. You can lock up to 32 passages. If the serialized Jev review state exceeds 21,000 bytes, the app keeps the rewrite and reports the incomplete review. For sources beyond that window even Deep and Maximum return a single draft with local checks. Question sets are bounded by count and byte size. The app keeps local checks available and reports missing coverage. Long passages, complex schemas, quoted instructions and multilingual text can lead to missed or unnecessary flags. See [verification notes](docs/verification.md) and [research and primary sources](docs/research/jev.md).

## Lab

Lab starts disabled. Opt in to save aggregate action counts and approved guidance per provider, model and reasoning override. A default selection is grouped as default. Run an experiment to send those counts and the active rule to the selected model for a proposal. Lab evaluates current and proposed guidance on two fixed development fixtures, then two held-out fixtures if development passes. These tests use cloud calls and can consume up to nine generations plus Jev review. No session prompts or drafts enter this experiment.

A proposal needs at least one improvement with no losses, uncertain comparisons or incomplete checks. Read the proposal before adoption. Roll back one version, pause the lab, or erase its local data from Lab. Fixed examples do not guarantee the rule will work on your prompts. Human preference labels and the downstream test harness are kept separate.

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

An internet connection and available account usage are required. Fresh rewrites send the supplied prompt, chosen model, embedded instructions, locks and any approved guidance. A requested repair sends the current draft, passage and finding. The OpenRouter client reads OPENROUTER_API_KEY from the private KeyDeck export or inherited environment. Its sole operation posts decisions for typesafe/jev-1.14. It masks common secret patterns and email addresses in review payloads on a best-effort basis. The selected model provider receives the original text. Keep sensitive material out of prompts. Neither provider receives the other service’s credentials. The UI uses a private WebKit view and handles model text as text. The app saves the provider and model in `model.txt` and per-model reasoning overrides in `reasoning.json` under `~/Library/Application Support/Loop My Prompt/`. The same directory holds intelligence.json and optional lab.json. The app keeps prompt history in memory only. Clipboard copies follow macOS clipboard behavior.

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

The optional tests below use active accounts and consume usage. The native smoke test uses a hidden macOS window and checks a live rewrite, explanation and Jev review. Set `LOOP_SMOKE_LONG=1` with `LOOP_SMOKE=1` to test a 16,468-word synthetic input on OpenCode Go with DeepSeek V4.1 Flash, Low reasoning and Maximum review. The evaluation tests use only fixed synthetic examples. Live model responses vary.

```sh
cargo test --locked --release live_rewrite -- --ignored --nocapture
LOOP_TEST_MODEL='groq::openai/gpt-oss-20b' cargo test --locked --release live_rewrite -- --ignored
LOOP_SMOKE=1 cargo run --locked --release --features smoke
cargo test --locked --release -- --ignored --test-threads=1 --nocapture
```

## Source

The app embeds Microsoft’s [loop-my-prompt skill](https://github.com/microsoft/power-cat-skills/tree/aefc419f1cb953bf26faf9bd315f5e321e989880/plugins/loop-my-prompt) from commit `aefc419f1cb953bf26faf9bd315f5e321e989880`. The instructions and Microsoft MIT license are in [upstream](upstream/). The app adds a short instruction to keep both section labels stable for display while preserving the user's language in the content.
