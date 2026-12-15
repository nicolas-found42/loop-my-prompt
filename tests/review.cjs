const { chromium } = require("playwright"),
  fs = require("node:fs"),
  path = require("node:path"),
  assert = require("node:assert/strict");
const read = (f) => fs.readFileSync(path.join(__dirname, "../ui", f), "utf8");
(async () => {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({
      viewport: { width: 1080, height: 704 },
    });
    const errors = [];
    page.on("pageerror", (e) => {
      errors.push(e.message);
      console.log(e.message);
    });
    page.setDefaultTimeout(2500);
    const shot = async (name) => {
      await page.waitForTimeout(230);
      if (process.env.CAPTURES)
        await page.screenshot({
          path: path.join(process.env.CAPTURES, name + ".png"),
        });
    };
    await page.evaluate(() => {
      window.calls = [];
      window.ipc = { postMessage: (s) => calls.push(JSON.parse(s)) };
    });
    await page.setContent(
      read("index.html")
        .replace("/*STYLES*/", () => read("style.css"))
        .replace("/*SCRIPT*/", () => read("app.js")),
    );
    const receive = (msg) => page.evaluate((m) => window.receive(m), msg),
      last = () => page.evaluate(() => window.calls.at(-1)),
      click = (s) => page.click("#" + s),
      press = (name) => page.getByRole("button", { name, exact: true }).click();
    const model = "glm-5.3-flash";
    await receive({ kind: "models", names: [model] });
    await receive({
      ...(await last()),
      kind: "reasoning",
      options: { values: [false, true], default: false },
    });
    const indicator = () =>
      page.locator("#summary i").first().getAttribute("data-icon");
    await shot("home");
    await page.fill("#source", "Draft an invitation. Mention Friday lunch.");
    await page.evaluate(() =>
      document.getElementById("source").setSelectionRange(29, 41),
    );
    await click("lock");
    await press("Done");
    await page.selectOption("#mode", "deep");
    await click("run");
    const req = await last();
    assert.equal(req.locks[0], "Friday lunch");
    assert.equal(req.mode, "deep");
    const draft = {
      prompt:
        "Write a warm invitation. Mention Friday lunch. Publish it online.",
      notes: "- Preserved the details.",
      plain: false,
    };
    const target = {
      start: 46,
      end: 64,
      text: "Publish it online.",
      protected: false,
    };
    const report = {
      findings: [
        {
          kind: "Added obligation",
          reason: "This may add an unsupported requirement.",
          probability: 0.95,
          target,
          removable: true,
        },
      ],
      coverage: ["Retained", "Retained"],
      scores: [["Evidence", 1.2]],
      pairs: 6,
      possible: 6,
      omitted: 0,
    };
    const base = { name: "Original draft", ...draft, hash: "abc", report };
    const better = {
      ...base,
      eligible: true,
      name: "Compact",
      hash: "def",
      prompt: "Draft an invitation mentioning Friday lunch.",
      report: { ...report, findings: [] },
    };
    const result = {
      profile: {
        task: "Writing",
        tags: [],
        roles: ["Goal", "Restriction"],
        omitted: 0,
      },
      requirements: [
        { text: "Draft an invitation." },
        { text: "Mention Friday lunch." },
      ],
      candidates: [base, better],
      recommended: 1,
      votes: [],
      writes: 2,
      warnings: [],
      usage: { cost: 0.00043, requests: 3, questions: 95 },
    };
    await receive({ kind: "draft", id: req.id, draft, hash: "abc" });
    assert.equal(await page.isDisabled("#copy"), false);
    await page.keyboard.press("Escape");
    await receive({ kind: "done", id: req.id, result });
    assert.match(await page.textContent("#reviewText"), /stopped/);
    assert.equal(await indicator(), "search");
    await click("run");
    let id = (await last()).id;
    await receive({ kind: "done", id, result });
    assert.equal(await indicator(), "alert");
    await shot("result");
    await click("inspect");
    await shot("review");
    await press("Dismiss");
    await press("Restore");
    await press("Requirements");
    await shot("requirements");
    await press("Loop checks");
    assert.equal(await page.locator("#content meter").count(), 1);
    await shot("loopChecks");
    await press("Drafts");
    await shot("drafts");
    assert.equal(
      await page
        .locator("#content article blockquote small")
        .first()
        .textContent(),
      "1 flag",
    );
    await press("Use this draft");
    assert.equal(await indicator(), "check");
    assert.equal(await page.textContent("#answer"), better.prompt);
    await click("inspect");
    await press("Undo");
    await click("inspect");
    await press("Preview removal");
    assert.deepEqual((await last()).edit.span, target);
    id = (await last()).id;
    await receive({
      kind: "done",
      id,
      result: {
        ...result,
        change: [target.text, ""],
        blocked: "Possible regression",
      },
    });
    assert.equal(await page.getByText("Apply edit").count(), 0);
    await shot("blocked");
    await press("Keep previous");
    await click("inspect");
    await press("Edit manually");
    await page.fill("#content textarea", better.prompt);
    await press("Check edit");
    const patch = await last();
    assert.equal(patch.edit.hash, "abc");
    await receive({
      kind: "done",
      id: patch.id,
      result: { ...result, change: [base.prompt, better.prompt] },
    });
    await press("Apply edit");
    assert.deepEqual(await last(), { action: "lab", event: "shortened" });
    assert.equal(await page.textContent("#answer"), better.prompt);
    await click("inspect");
    await press("Undo");
    assert.equal(await page.textContent("#answer"), draft.prompt);
    await page.setViewportSize({ width: 820, height: 500 });
    await page.emulateMedia({ colorScheme: "dark" });
    await page.waitForTimeout(250);
    await shot("compact");
    await click("inspect");
    await press("Recheck");
    id = (await last()).id;
    await receive({
      kind: "done",
      id,
      result: {
        ...result,
        candidates: [
          { ...base, report: { ...report, error: "Jev unavailable" } },
        ],
      },
    });
    assert.match(await page.textContent("#content"), /unavailable/);
    assert.equal(await indicator(), "alert");
    await click("closeSheet");
    await click("copy");
    assert.equal((await last()).text, draft.prompt);
    await click("lab");
    assert.match(await page.textContent("#content"), /No changes yet/);
    const change = {
      at: 1797216000,
      applied: true,
      rule: "Keep explicit exceptions beside the requirements they qualify.",
      why: "Separating exceptions from the main instruction made them easy to overlook.",
      signals: { rewrites: 5, blocking: 2, locks: 1 },
      tests: [
        {
          name: "Recent patterns",
          verdict: "Better",
          evidence: "The new draft preserves both exceptions.",
        },
        {
          name: "Unrelated task",
          verdict: "Tie",
          evidence: "Both preserve the format.",
        },
        {
          name: "Long plan · 32 stages",
          verdict: "Tie",
          evidence: "32 IDs and exact output, passed → passed.",
        },
      ],
    };
    const state = {
      history: [
        change,
        {
          at: 1797219999,
          applied: false,
          rule: "",
          why: "Check timed out.",
          tests: [],
        },
      ],
      recent: { rewrites: 2, actions: { shortened: 3 } },
    };
    await receive({ kind: "lab", state });
    assert.match(
      await page.textContent("#content"),
      /Keep explicit exceptions/,
    );
    assert.doesNotMatch(await page.textContent("#content"), /timed out/);
    assert.match(
      await page.textContent("#actions"),
      /DeepSeek V4.1 Flash · High/,
    );
    assert.equal(
      await page.locator("#actions button,#content button").count(),
      0,
    );
    await shot("lab");
    await page.click("#content details summary");
    assert(await page.isVisible("#content details p"));
    await receive({ kind: "lab", state });
    assert(await page.isVisible("#content details p"));
    assert.match(
      await page.textContent("#content details"),
      /Previous guidance/,
    );
    await press("All checks");
    assert.match(await page.textContent("#content"), /Check timed out/);
    await press("How it works");
    assert.match(await page.textContent("#content"), /Shortened/);
    await click("closeSheet");
    await receive({
      kind: "lab",
      state: { ...state, in_flight: { rewrites: 1 } },
    });
    assert.equal(await page.isVisible("#sheet"), false);
    assert.equal(
      await page.evaluate(() => calls.some((c) => c.action === "trial")),
      false,
    );
    assert(
      await page.evaluate(() =>
        calls
          .filter((c) => c.action === "lab")
          .every(
            (c) => Object.keys(c).length === 2 && typeof c.event === "string",
          ),
      ),
    );
    await click("lab");
    await receive({
      kind: "labProgress",
      message: "Test 2 of 3 · Unrelated task",
    });
    assert.match(await page.textContent("#labProgress"), /Test 2 of 3/);
    await click("closeSheet");
    await click("new");
    await page.selectOption("#mode", "off");
    await page.fill("#source", "Test");
    await click("run");
    await receive({ kind: "lab", state });
    assert.equal(await page.isVisible("#sheet"), false);
    assert.equal(await page.isEnabled("#run"), true);
    assert.equal((await last()).mode, "off");
    assert.deepEqual((await last()).locks, []);
    assert.deepEqual(errors, []);
    console.log(
      "Passed partial draft, cancellation, lock, deep comparison, dismiss, preview, regression, undo, provider failure, lab isolation and off mode.",
    );
  } finally {
    await browser.close();
  }
})();
