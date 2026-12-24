import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdir } from "node:fs/promises";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

// Control > Auto in a real browser with a browser fixture: no native backend, sound or output is involved.
const require = createRequire(import.meta.url);
let chromium;
try { ({ chromium } = require("playwright")); } catch {
  ({ chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH ?? "playwright"));
}
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const artifactDir = resolve(process.env.SYNDOCAL_AUTO_PANEL_ARTIFACT_DIR ?? resolve(root, "../target/qa/auto-panel"));
await mkdir(artifactDir, { recursive: true });
let server, browser;
try {
  server = await createServer({ root, server: { host: "127.0.0.1", port: 0 }, logLevel: "error" });
  await server.listen();
  const origin = `http://127.0.0.1:${server.httpServer.address().port}/?syndocalViewportFixture=audio-reactive`;
  const executablePath = [process.env.CHROME_PATH, "C:/Program Files/Google/Chrome/Application/chrome.exe",
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"].filter(Boolean).find(existsSync);
  browser = await chromium.launch({ headless: true, ...(executablePath ? { executablePath } : {}) });
  for (const [locale, width, height] of [["en", 1920, 1080], ["ja", 1366, 768], ["ja", 960, 640]]) {
    const label = `${locale}-${width}x${height}`;
    const context = await browser.newContext({ viewport: { width, height } });
    await context.addInitScript((value) => { try { localStorage.setItem("syndocal.uiLocale.v1", value); } catch {} }, locale);
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (error) => errors.push(String(error)));
    await page.goto(origin);
    const panel = page.locator("#control-domain-panel-auto.autoPanel");
    await panel.waitFor({ timeout: 60_000 });
    await page.evaluate(() => document.fonts.ready.then(() => true));
    const seen = await panel.evaluate((element) => ({
      mode: element.querySelector("[data-auto-lighting-mode]").getAttribute("data-auto-lighting-mode"),
      heard: [...element.querySelectorAll(".autoPanelPool.heard")].map((pool) => pool.getAttribute("data-auto-lighting-level")),
      scenes: [...element.querySelectorAll(".autoPanelPool")].map((pool) => pool.querySelectorAll("li:not(.autoPanelEmpty)").length),
      unusable: element.querySelectorAll(".autoPanelPool li.unusable small").length,
      links: [...element.querySelectorAll("[data-sound-link]")].map((row) => row.getAttribute("data-sound-link")),
      small: [...element.querySelectorAll("button, select, input:not([type=checkbox])")]
        .filter((control) => control.closest(".autoPanelCard:is(.autoPanelLighting, .autoPanelLinks)") && control.getBoundingClientRect().height > 0
          && control.getBoundingClientRect().height < 43).map((control) => control.textContent || control.type),
      wide: element.scrollWidth > element.clientWidth || element.querySelector(".autoPanelBody").scrollWidth > element.querySelector(".autoPanelBody").clientWidth,
      pageScroll: document.documentElement.scrollHeight > document.documentElement.clientHeight || document.documentElement.scrollWidth > document.documentElement.clientWidth,
      english: element.innerText.split("\n").filter((line) => /[a-z]{3}/.test(line)),
    }));
    await page.screenshot({ path: resolve(artifactDir, `auto-${label}.png`) });
    assert.equal(seen.mode, "Running");
    assert.deepEqual(seen.heard, ["Normal"], "the level that is heard now is marked");
    assert.deepEqual(seen.scenes, [1, 2, 3]);
    assert.equal(seen.unusable, 2, "a skipped scene says why");
    assert.deepEqual(seen.links, ["300", "301"], "every graph that listens to the sound is listed");
    assert.deepEqual(seen.small, [], `${label}: 44px targets`);
    assert.equal(seen.wide, false, `${label}: nothing is cut off sideways`);
    assert.equal(seen.pageScroll, false, `${label}: only the panel scrolls`);
    if (locale === "ja") console.log(label, "English left:", seen.english);
    // A light is offered only what it can do, the brightness first.
    const add = panel.locator(".autoPanelLinkForm button[type=submit]");
    assert.equal(await add.isDisabled(), true);
    await panel.locator(".autoPanelLinkForm select").first().selectOption("group:wash");
    assert.equal(await add.isDisabled(), false);
    assert.equal(await panel.locator(".autoPanelLinkForm select").nth(1).inputValue(), "Dimmer");
    assert.deepEqual(errors, []);
    await context.close();
  }
  console.log("Auto panel: 3 viewports verified.");
} finally {
  await browser?.close();
  await server?.close();
}
