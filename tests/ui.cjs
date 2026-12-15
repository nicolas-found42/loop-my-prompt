const { chromium } = require("playwright");
const fs = require("node:fs");
const assert = require("node:assert/strict");
const path = require("node:path");
const read = (f) => fs.readFileSync(path.join(__dirname, "../ui", f), "utf8");
(async () => {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({
      viewport: { width: 1080, height: 704 },
    });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.setDefaultTimeout(3500);
    await page.evaluate(() => {
      window.calls = [];
      window.ipc = { postMessage: (s) => calls.push(JSON.parse(s)) };
    });
    await page.setContent(
      read("index.html")
        .replace("/*STYLES*/", () => read("style.css"))
        .replace("/*SCRIPT*/", () => read("app.js")),
    );
    const reply = (msg) => page.evaluate((data) => window.receive(data), msg);
    const last = () => page.evaluate(() => window.calls.at(-1));
    const click = (s) => page.click("#" + s);
    assert.equal((await last()).action, "models");
    await reply({ kind: "models", error: "Unavailable" });
    await click("refreshError");
    const names = ["gemma4:31b", "glm-5.3-flash", "kimi-k3"];
    await reply({ kind: "models", names, saved: "kimi-k3" });
    assert.equal(await page.textContent("#modelName"), "kimi-k3");
    const stale = await last();
    assert.equal(stale.action, "reasoning");
    assert.equal(await page.isDisabled("#run"), true);
    await click("model");
    await page.fill("#search", "GEmma");
    await page.keyboard.press("Enter");
    assert.deepEqual(await page.evaluate(() => window.calls.at(-2)), {
      action: "select",
      model: names[0],
    });
    const fetch = await last();
    const apply = (req, options, saved = null) =>
      reply({ ...req, kind: "reasoning", options, saved });
    await apply(fetch, { values: [false, true], default: false });
    await apply(stale, { values: ["low", "high", "max"], default: "max" });
    assert.equal(await page.textContent("#level"), "Off");
    await click("reasoning");
    assert.equal(await page.locator("#levels button").count(), 2);
    assert.match(await page.textContent("#levels .active"), /OffDefault/);
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    assert.deepEqual(await last(), {
      action: "remember",
      model: names[0],
      think: true,
    });
    assert.equal(await page.textContent("#level"), "On");
    await click("paste");
    assert.equal((await last()).action, "paste");
    await reply({ kind: "paste", text: "Fix it." });
    await page.keyboard.press("Meta+Enter");
    const first = await last();
    assert.deepEqual(first, {
      action: "rewrite",
      mode: "thorough",
      locks: [],
      id: 1,
      source: "Fix it.",
      think: true,
      model: names[0],
    });
    assert.equal(await page.isDisabled("#reasoning"), true);
    await reply({
      kind: "stream",
      id: 1,
      text: "## Rewritten prompt\n```text\npartial",
    });
    assert.equal(await page.textContent("#answer"), "partial");
    await page.keyboard.press("Escape");
    assert.equal((await last()).action, "cancel");
    await reply({ kind: "done", id: 1, text: "late" });
    assert.equal(await page.textContent("#answer"), "");
    await click("retry");
    await reply({ kind: "failed", id: 2, error: "Offline" });
    assert.equal(await page.textContent("#hint"), "Offline");
    await click("retry");
    const prompt =
      'Check this code.\n```html\n<img src=x onerror="alert(1)">\n```\nStop after one attempt.';
    const done = (id, prompt, notes = "") =>
      reply({
        kind: "done",
        id,
        result: { candidates: [{ prompt, notes, plain: !notes }] },
      });
    await done(3, prompt, "- **Limited** retries.\n- Clarified scope.");
    assert.equal(await page.textContent("#answer"), prompt);
    assert.equal(await page.locator("#answer img").count(), 0);
    assert.equal(await page.locator("#reasons li").count(), 2);
    await click("copy");
    assert.deepEqual(await last(), { action: "copy", text: prompt });
    await click("reuse");
    assert.equal(await page.inputValue("#source"), prompt);
    await click("new");
    await click("history");
    await page.locator("#entries button").last().click();
    assert.equal(await page.textContent("#answer"), prompt);
    await click("clear");
    assert.equal(await page.inputValue("#source"), "");
    await page.setViewportSize({ width: 820, height: 500 });
    await page.emulateMedia({ colorScheme: "dark" });
    await page.click("[data-example=research]");
    await click("run");
    await done(4, "Which report do you mean?");
    assert.equal(await page.textContent("#outputTitle"), "Model response");
    assert.equal(
      await page.textContent("#answer"),
      "Which report do you mean?",
    );
    await click("history");
    await click("forget");
    assert.equal(await page.locator("#entries button").count(), 0);
    await page.keyboard.press("Escape");
    const switchTo = async (name) => {
      await click("model");
      await page.fill("#search", name);
      await page.keyboard.press("Enter");
      const req = await last();
      assert.equal(req.action, "reasoning");
      assert.equal(req.model, name);
      return req;
    };
    const checkRequest = async (expected) => {
      await click("run");
      const request = await last();
      assert.equal(request.action, "rewrite");
      assert.equal(request.think, expected);
      await page.keyboard.press("Escape");
    };
    const mixed = {
      values: [false, true, "low", "medium", "high", "xhigh", "max"],
      default: true,
    };
    const req = await switchTo(names[1]);
    await apply(req, mixed, false);
    assert.equal(await page.textContent("#level"), "Off");
    await checkRequest(false);
    await click("reasoning");
    await page.getByRole("button", { name: "Extra high" }).click();
    await checkRequest("xhigh");
    await apply(
      await switchTo(names[2]),
      { values: ["low", "high", "max"], default: "max" },
      "xhigh",
    );
    assert.equal(await page.textContent("#level"), "Max");
    await checkRequest(undefined);
    await apply(await switchTo(names[1]), mixed, "xhigh");
    assert.equal(await page.textContent("#level"), "Extra high");
    await click("reasoning");
    await page.locator("#levels button").nth(1).click();
    assert.equal((await last()).think, null);
    await checkRequest(undefined);
    const failed = await switchTo(names[0]);
    await reply({ ...failed, kind: "reasoning", error: "Unavailable" });
    await checkRequest(undefined);
    await click("reasoning");
    await page.locator("#levels .link").click();
    const retry = await last();
    assert.ok(retry.revision > failed.revision);
    await apply(retry, { values: [], note: "No controls." });
    await click("reasoning");
    assert.equal(await page.locator("#levels button").count(), 0);
    assert.match(await page.textContent("#levels"), /No controls/);
    assert.deepEqual(errors, []);
    console.log(
      "Passed reasoning menus, typed choices, defaults, stale replies, retry, model loading, recovery, selection, shortcuts, streaming, cancellation, retry, safe content, copy, reuse, history, clarification and clearing.",
    );
  } finally {
    await browser.close();
  }
})();
