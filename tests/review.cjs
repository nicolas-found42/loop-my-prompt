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
    await press("Enable lab");
    await receive({
      kind: "lab",
      state: { enabled: true, versions: {}, counts: {} },
    });
    await shot("lab");
    assert(
      await page.evaluate(() => {
        const cost = document.querySelector("#actions small");
        return (
          cost.textContent.includes("OpenRouter") &&
          cost.getBoundingClientRect().bottom < innerHeight
        );
      }),
    );
    console.log(
      "Lab cost visible at 820x500. Verified clean, flagged, interrupted and error review icons, singular flag label and blocked preview.",
    );
    await press("Run experiment");
    id = (await last()).id;
    assert.equal((await last()).source, undefined);
    await press("Stop");
    await click("closeSheet");
    await receive({ kind: "evaluated", id, trial: {} });
    assert.equal(await page.isVisible("#sheet"), false);
    await click("new");
    await page.selectOption("#mode", "off");
    await page.fill("#source", "Test");
    await click("run");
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
