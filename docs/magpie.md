# Magpie prompt benchmark

This test uses the human turns of [Magpie Air 300K Filtered](https://huggingface.co/datasets/Magpie-Align/Magpie-Air-300K-Filtered/tree/1c371498e39ea5968317559d564e98dd22541195). These are synthetic instructions. Model answers from the corpus are never used as rewrites or as reference answers.

The pinned dataset contains two Parquet files totaling 499,570,324 bytes. Hugging Face reports a decoded size of 972,992,281 bytes. Both are below 1 GB. The preparation script verifies both SHA-256 checksums and extracts the prompts in file order using DuckDB. Local data and generated outputs stay under the ignored `target/magpie/` directory. The app neither downloads nor ships the dataset.

## Reproduction

Run from the repository root with Python 3.11 or newer, uv, curl and Rust.

```sh
uv run --with duckdb==1.5.6 tests/magpie.py
cargo test --locked --release magpie_offline -- --ignored --nocapture
```

The offline test writes `report.json` and `diagnostics.jsonl`. Diagnostics identify the shard and zero-based row of each issue. A normal Cargo test run skips the dataset tests.

The following optional command consumes OpenCode Go usage. It runs the 16 manually reviewed prompts listed in `tests/magpie.py` through the normal Thorough pipeline. A checksum pins the exact sample. It uses DeepSeek V4.1 Flash High for writing and Jev 1.14 on Go for review. It bypasses personal rules and the background scheduler. Results go to `reviewed-high.jsonl`. Each row contains the rewrite, explanation, flags, review errors, omitted checks and usage. A successful request does not imply a clean review.

```sh
LOOP_MAGPIE_LIVE=1 cargo test --locked --release magpie_live -- --ignored --nocapture
```

## Offline results

All 300,000 prompts passed parsing and UTF-8 passage boundary checks. No unchanged prompt triggered a warning. The test removed a locked passage in each prompt. All 300,000 missing locks were detected.

Each prompt also received one deliberate violation, evenly split across altered limits, modified literals, retries, JSON-only instructions, output fields and code fences. The checker detected all 50,000 examples of each. These tests use a fixed template per violation. Their success does not establish general natural language accuracy.

The more demanding test modified existing numbers, qualifiers and unique identifiers in the prompts that contained them. The baseline used the checker from commit `c0772e6`. The same cases were rerun after the checker changed.

| Change to existing text | Cases | Missed before | Missed after |
| --- | ---: | ---: | ---: |
| Replace a number with a different value | 1,009 | 41 | 0 |
| Remove an explicit bound or qualifier | 81 | 78 | 0 |
| Replace an identifier containing an underscore | 422 | 34 | 0 |

Some rows contribute more than one case. The final run used a quantity matcher that includes comma-separated thousands. The change to the checker accounts for repeated quantities, distinguishes a bare number from an explicit bound, and checks identifiers inside quoted text.

Median input length was 20 words, the 95th percentile was 58 and the longest prompt was 295 words. A separate local stress test grouped rows into 460 inputs exceeding 100,000 bytes. It verified that the app could locate a final protected passage and flag its deletion in each group. The grouped records are synthetic long inputs, with no claim of being coherent long requests.

## Live results

On December 14, 2026, the same 16 reviewed rows went through the app twice with DeepSeek V4.1 Flash High and Thorough review by Jev 1.14 on OpenCode Go. Between runs the writing instructions changed to favor compact replies for simple requests and avoid unrequested approvals, dependencies and deliverables. Both runs used the updated local checker.

| Metric | Initial High run | Revised High run |
| --- | ---: | ---: |
| Complete rewrite with explanation | 16 | 16 |
| Rewrites with any finding | 9 | 6 |
| Total findings | 23 | 14 |
| Possible added obligations | 14 | 5 |
| Uncertain findings | 8 | 7 |
| Possible missing requirements | 1 | 1 |
| Numeric limit warnings | 0 | 1 |
| Drafts with omitted review checks | 5 | 1 |
| Median rewrite words | 168 | 122.5 |
| Median ratio of rewrite words to input words | 6.60 | 4.17 |
| Jev requests | 37 | 34 |
| Jev questions | 1,131 | 923 |

For example, the earlier GUI rewrite added process requirements. The shorter instruction reduced unnecessary detail in many responses, but the GUI rewrite still specified a corrective-pass budget. The numeric checker also flagged a selection of 20 out of 100 training sentences because the rewrite used a different construction. The numbers were present. This illustrates a limitation of matching quantities by adjacent units. The damaged-text fantasy map example exhausted part of the review budget.

The first exploratory run, before the change to High, used Max and local checks alone. It is excluded from the comparison. These are paired observations on a small, selected sample with variable model output. Flags are warnings to inspect. No human quality score or downstream success rate was measured.
