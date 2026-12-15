const { chromium } = require("playwright"),
  fs = require("node:fs"),
  assert = require("node:assert/strict");
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1080, height: 704 } });
  const dir = process.env.CAPTURES;
  if (dir) fs.mkdirSync(dir, { recursive: true });
  const errors = [];
  p.on("pageerror", (e) => errors.push(String(e)));
  p.on("requestfailed", (r) => errors.push(r.url()));
  p.setDefaultTimeout(4000);
  const save = async (n) => {
    await p.waitForTimeout(280);
    if (dir) await p.screenshot({ path: dir + "/" + n + ".png" });
  };
  try {
    await p.evaluate(() => {
      window.calls = [];
      window.ipc = { postMessage: (s) => calls.push(JSON.parse(s)) };
    });
    const read = (f) => fs.readFileSync("ui/" + f, "utf8");
    await p.setContent(
      read("index.html")
        .replace("/*STYLES*/", () => read("style.css"))
        .replace("/*SCRIPT*/", () => read("app.js")),
    );
    const msg = (v) => p.evaluate((v) => window.receive(v), v),
      last = () => p.evaluate(() => calls.at(-1)),
      click = (s) => p.click("#" + s);
    const names = [
      "glm-5.3-flash",
      "gemma4:31b",
      "kimi-k3",
      "qwen3-coder:480b",
      "deepseek-v3.2",
      "gpt-oss:120b",
    ];
    await save("connecting");
    await msg({ kind: "models", names });
    await msg({
      ...(await last()),
      kind: "reasoning",
      options: {
        values: [false, true, "low", "medium", "high"],
        default: false,
      },
    });
    const fresh = !!process.env.EXTRA;
    await msg({ kind: "intensity", mode: "off" });
    assert.equal(await p.textContent("#modeName"), "Ollama only");
    assert.match(await p.textContent("#privacy"), /Only Ollama/);
    await msg({ kind: "intensity", mode: "thorough" });
    assert.equal(await p.textContent("#modeName"), "Thorough");
    console.log("Restored mode label follows Ollama-only and Thorough.");
    for (const [width, height, scheme, key] of [
      [1080, 704, "light", "home"],
      [820, 500, "dark", "small"],
      [1440, 900, "light", "wide"],
      ...(fresh
        ? [
            [938, 570, "light", "threshold"],
            [1920, 1080, "dark", "cinema"],
          ]
        : []),
    ]) {
      await p.setViewportSize({ width, height });
      await p.emulateMedia({
        colorScheme: scheme,
        reducedMotion: fresh ? "reduce" : "no-preference",
      });
      await save(key);
      assert(
        await p.evaluate(() => {
          const b = document
            .querySelector(".intelligence")
            .getBoundingClientRect();
          return [b.left + 6, b.right - 6].every(
            (x) => document.elementFromPoint(x, b.y + 18).id === "mode",
          );
        }),
      );
      assert(
        await p.evaluate(() =>
          [...document.querySelectorAll(".choices button")].every(
            (n) => n.scrollWidth <= n.clientWidth + 1,
          ),
        ),
      );
      if (fresh)
        assert.equal(
          await p.evaluate(
            () =>
              getComputedStyle(document.getElementById("ribbon")).animationName,
          ),
          "none",
        );

      const rects = await p.evaluate(() =>
        Object.fromEntries(
          [
            "#art",
            "#run",
            "[data-example=writing]",
            "[data-example=coding]",
            "[data-example=research]",
            "#model",
            "#reasoning",
            "#new",
            "#lab",
          ].map((s) => {
            const r = document.querySelector(s).getBoundingClientRect();
            return [s, [r.x, r.y, r.right, r.bottom].map(Math.round)];
          }),
        ),
      );
      console.log(key, JSON.stringify(rects));
      for (const [s, [x, y, a, d]] of Object.entries(rects))
        assert(
          x >= 0 && y >= 0 && a <= width && d <= height && a > x && d > y,
          s + " clipped",
        );
    }
    await p.setViewportSize({ width: 1080, height: 704 });
    await p.emulateMedia({ colorScheme: "light" });
    await p.click("[data-example=writing]");
    await p.hover("#run");
    await save("writing");
    await click("run");
    const req = await last();
    assert.equal(req.source, await p.inputValue("#source"));
    assert.equal(req.action, "rewrite");
    assert.equal(
      await p.evaluate(
        () => calls.filter((c) => c.action === "rewrite").length,
      ),
      1,
    );
    console.log("Writing to rewrite once, matching source", req.mode);
    await save("loading");
    await msg({
      kind: "failed",
      id: req.id,
      error:
        "Ollama took too long to respond. Try again or pick a faster model.",
    });
    await save("error");
    await click("retry");
    const id = (await last()).id;
    assert(id > req.id);
    await msg({
      kind: "stream",
      id,
      text: "## Rewritten prompt\n```text\nWrite a friendly launch email.",
    });
    await save("stream");
    await msg({
      kind: "done",
      id,
      result: {
        profile: { roles: [], tags: [], task: "Writing", omitted: 0 },
        requirements: [],
        warnings: [],
        usage: { cost: 0.00018, questions: 58, requests: 2 },
        writes: 1,
        candidates: [
          {
            hash: "one",
            name: "Original draft",
            report: { findings: [], coverage: [], omitted: 0 },
            plain: false,
            prompt:
              "Write a friendly launch email for our new calendar app in under 120 words.\n\nHighlight shared schedules and time zone support. Before sending the draft back, check that both features appear and count the words. Revise once if needed.\n\nReturn only the subject line and email body.",
            notes:
              "- **Preserved the brief.** Kept the friendly tone and both features.\n- **Made the limit testable.** Added a word count before delivery.",
          },
        ],
      },
    });
    await save("complete");
    await click("history");
    await save("history");
    await p.keyboard.press("Escape");
    await click("privacy");
    await save("privacy");
    await p.keyboard.press("Escape");
    await click("reasoning");
    await save("reasoning");
    await p.keyboard.press("Escape");
    await click("model");
    await save("picker");
    await p.keyboard.press("ArrowDown");
    await p.keyboard.press("ArrowDown");
    await p.keyboard.press("Enter");
    let focus = await p.evaluate(() => document.activeElement.id);
    console.log(
      "Model after keyboard selection, focus:",
      await p.textContent("#modelName"),
      focus,
    );
    assert.equal(await p.textContent("#modelName"), names[1]);
    assert.equal(focus, "model");
    await p.setViewportSize({ width: 820, height: 500 });
    const longName =
      "large-writing-model-long-name-v4-with-extended-reasoning:480b";
    await msg({
      kind: "models",
      names: [
        longName,
        ...Array.from({ length: 40 }, (_, i) => "test-model-" + i),
      ],
    });
    await msg({
      ...(await last()),
      kind: "reasoning",
      options: { values: [true, "high", "xhigh"], default: "xhigh" },
    });
    await click("model");
    await save("longModel");
    assert(
      await p.evaluate(() => {
        const m = document.getElementById("picker");
        return (
          m.scrollWidth <= m.clientWidth &&
          m.getBoundingClientRect().x >= 0 &&
          document.getElementById("models").scrollHeight >
            document.getElementById("models").clientHeight
        );
      }),
    );
    await p.keyboard.press("Escape");
    await click("new");
    await p.fill("#source", "Een résumé — 遊び. ".repeat(400));
    await save("longEditor");
    assert(
      await p.evaluate(() => {
        const run = document.querySelector("#run").getBoundingClientRect(),
          toast = document.querySelector("#toast").getBoundingClientRect();
        return (
          toast.top >= run.bottom &&
          toast.bottom <= innerHeight &&
          document.elementFromPoint(run.x + 8, run.y + 10).closest("#run") !==
            null
        );
      }),
    );
    console.log("Long notification clears the Rewrite control.");
    assert(
      await p.evaluate(() => {
        const t = document.getElementById("source");
        return (
          t.scrollHeight > t.clientHeight &&
          t.clientHeight > 80 &&
          document.getElementById("run").getBoundingClientRect().bottom <
            innerHeight
        );
      }),
    );
    console.log(
      "Full mode hit area, long-name picker, Unicode scroll and action reach passed.",
    );
    if (fresh) {
      await p.fill("#source", "");
      await p.click("[data-example=coding]");
      await click("run");
      const r = await last();
      assert.match(r.source, /CSV/);
      await msg({
        kind: "notice",
        text: "Model unavailable. Check the new selection.",
      });
      await save("reduced");
      assert(
        await p.evaluate(() => {
          const t = document.querySelector("#toast"),
            main = document.querySelector("main");
          return (
            t.getBoundingClientRect().top >=
              main.getBoundingClientRect().bottom &&
            t.scrollWidth <= t.clientWidth
          );
        }),
      );
      console.log("Rapid submission shows the full status outside both panes.");
      assert.equal(
        await p.evaluate(
          () =>
            getComputedStyle(document.getElementById("ribbon")).animationName,
        ),
        "none",
      );
      await p.keyboard.press("Escape");
      await msg({ kind: "failed", id: r.id, error: "stale" });
      assert.equal(await p.textContent("#emptyTitle"), "Rewrite stopped");
      console.log(
        "Fresh case: minimum-width coding submission under reduced motion cancelled, stale failure ignored.",
      );
    }
    if (process.env.EXTRA === "boundary") {
      await click("new");
      await p.click("[data-example=research]");
      await p.setViewportSize({ width: 910, height: 640 });
      await p.emulateMedia({ colorScheme: "dark" });
      await click("history");
      await p.setViewportSize({ width: 820, height: 500 });
      await save("resizedHistory");
      assert(
        await p.evaluate(() => {
          const r = document.querySelector("#recent").getBoundingClientRect();
          return (
            r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight
          );
        }),
      );
      await p.keyboard.press("Escape");
      assert.equal(
        await p.evaluate(() => document.activeElement.id),
        "history",
      );
      await click("new");
      await p.setViewportSize({ width: 910, height: 640 });
      await save("breakpoint");
      assert(
        await p.evaluate(() =>
          [...document.querySelectorAll(".choices button")].every(
            (b) => b.scrollWidth <= b.clientWidth + 1,
          ),
        ),
      );
      await p.click("[data-example=research]");
      await click("run");
      assert.match((await last()).source, /meeting time/);
      console.log(
        "Research from 910x640 dark card breakpoint and history resize/focus passed.",
      );
    }
    assert.deepEqual(errors, []);
    console.log(
      "Retry, stream, complete, history, privacy, reasoning and picker passed. No page or network errors.",
    );
  } finally {
    await b.close();
  }
})();
