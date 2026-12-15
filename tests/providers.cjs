const { chromium } = require("playwright");
const fs = require("node:fs");
const assert = require("node:assert/strict");
const read = (name) => fs.readFileSync(__dirname + "/../ui/" + name, "utf8");

(async () => {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({
      viewport: { width: 820, height: 500 },
      colorScheme: "dark",
    });
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    page.setDefaultTimeout(3000);
    await page.evaluate(() => {
      window.calls = [];
      window.ipc = { postMessage: (s) => calls.push(JSON.parse(s)) };
    });
    await page.setContent(
      read("index.html")
        .replace("/*STYLES*/", () => read("style.css"))
        .replace("/*SCRIPT*/", () => read("app.js")),
    );
    const reply = (msg) => page.evaluate((m) => window.receive(m), msg);
    const last = () => page.evaluate(() => window.calls.at(-1));
    const click = (id) => page.click("#" + id);
    const browse = async (provider) => {
      await page.selectOption("#provider", provider);
      const request = await last();
      assert.equal(request.action, "models");
      assert.equal(request.provider, provider);
      return request;
    };
    const catalog = (request, names) =>
      reply({ ...request, kind: "models", names });
    const saved = "zai::glm-5.3-flash";
    const initial = await last();
    await reply({
      kind: "providers",
      items: [
        { id: "ollama-cloud", label: "Ollama Cloud" },
        { id: "zai", label: "Z.ai (GLM)" },
        { id: "minimax", label: "MiniMax" },
        { id: "opencode-go", label: "OpenCode Go" },
        { id: "meta-muse", label: "Meta Coding Plan" },
      ],
      selected: "zai",
    });
    await reply({
      ...initial,
      kind: "models",
      provider: "zai",
      saved,
      error: "Offline",
    });
    await click("refreshError");
    await catalog(await last(), ["zai::glm-5", saved]);
    const old = await last();
    assert.equal(old.model, saved);
    assert.equal(await page.textContent("#modelName"), "glm-5.3-flash");
    await click("model");
    const background = await last();
    assert.equal(background.provider, "zai");
    await catalog(background, [saved, "zai::glm-5.4"]);
    assert.match(await page.textContent("#models"), /glm-5\.4/);
    const missing = await browse("minimax");
    await reply({
      ...missing,
      kind: "models",
      error: "Sync a key in KeyDeck.",
    });
    assert.match(await page.textContent("#models"), /KeyDeck/);
    await page.keyboard.press("Escape");
    assert.equal(await page.textContent("#connection"), "Z.ai (GLM)");
    await click("model");
    const late = await browse("meta-muse");
    const go = await browse("opencode-go");
    const model = "opencode-go::deepseek-v4.1-flash";
    await catalog(go, [
      model,
      "opencode-go::glm-5.3-flash",
      "opencode-go::kimi-k3",
    ]);
    await catalog(late, ["meta-muse::muse-spark-1.3"]);
    assert.equal(await page.locator("#models button").count(), 3);
    if (process.env.CAPTURES)
      await page.screenshot({
        animations: "disabled",
        path: process.env.CAPTURES + "/providers.png",
      });
    await page.fill("#search", "deepseek");
    await page.keyboard.press("Enter");
    const selected = await last();
    assert.equal(selected.model, model);
    await reply({
      ...selected,
      kind: "reasoning",
      options: { values: ["low", "high"] },
      saved: "high",
    });
    await reply({
      ...old,
      kind: "reasoning",
      options: { values: [true] },
      saved: true,
    });
    assert.equal(await page.textContent("#level"), "High");
    await click("reasoning");
    await click("refreshReasoning");
    const refresh = await last();
    assert.equal(refresh.action, "reasoning");
    assert.equal(refresh.model, model);
    assert(refresh.revision > selected.revision);
    await reply({
      ...refresh,
      kind: "reasoning",
      options: { values: ["low", "high", "max"] },
      saved: "high",
    });
    assert.equal(await page.locator("#levels button").count(), 4);
    if (process.env.CAPTURES)
      await page.screenshot({
        animations: "disabled",
        path: process.env.CAPTURES + "/live-reasoning.png",
      });
    await page.getByRole("button", { name: "Max", exact: true }).click();
    assert.deepEqual(await last(), { action: "remember", model, think: "max" });
    assert.match(await page.textContent("#privacy"), /Jev via OpenCode Go/);
    await page.selectOption("#mode", "off");
    assert.match(await page.textContent("#privacy"), /Only OpenCode Go/);
    await click("privacy");
    assert.match(await page.textContent("#content"), /OpenCode Go receives/);
    await page.keyboard.press("Escape");
    const source = "diagnostics ".repeat(16466) + "Rewrite this.";
    await page.fill("#source", source);
    assert.equal(await page.textContent("#count"), "16468 words");
    await click("run");
    const req = await last();
    assert.equal(req.model, model);
    assert.equal(req.think, "max");
    assert.equal(req.source, source);
    await reply({
      kind: "done",
      id: req.id,
      result: { candidates: [{ prompt: "Done", notes: "", plain: true }] },
    });
    assert.equal(
      await page.textContent("#credit"),
      "OpenCode Go · deepseek-v4.1-flash · Max",
    );
    await click("model");
    const current = await last();
    const ollama = await browse("ollama-cloud");
    await page.selectOption("#provider", "opencode-go");
    assert.match(await page.textContent("#models"), /deepseek/);
    await catalog(current, [model]);
    await page.selectOption("#provider", "ollama-cloud");
    assert.equal(await page.locator("#models button").count(), 0);
    await catalog(ollama, ["glm-5.3-flash"]);
    await page.click("#models button");
    assert.equal((await last()).model, "glm-5.3-flash");
    assert.equal(await page.textContent("#connection"), "Ollama Cloud");
    await click("history");
    assert.match(
      await page.textContent("#entries"),
      /OpenCode Go · deepseek-v4.1-flash · Max/,
    );
    assert.deepEqual(errors, []);
    console.log(
      "Passed provider restore, missing key, late catalogs, live reasoning refresh, disclosure, 16,468-word rewrite submission and history.",
    );
  } finally {
    await browser.close();
  }
})();
