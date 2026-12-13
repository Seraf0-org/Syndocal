// Opening a scene for editing picks the fixtures it uses, marks the categories
// it holds values for, and returns to the earlier pick when the scene closes.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { existsSync } from "node:fs";
import { createServer } from "vite";

const require = createRequire(import.meta.url);
let chromium;
try { ({ chromium } = require("playwright")); }
catch { ({ chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH ?? "playwright")); }

let server, browser;
try {
  server = await createServer({ server: { host: "127.0.0.1", port: 0 }, logLevel: "error" });
  await server.listen();
  const url = `http://127.0.0.1:${server.httpServer.address().port}`;
  const executablePath = [
    "C:/Program Files/Google/Chrome/Application/chrome.exe",
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  ].find(existsSync);
  browser = await chromium.launch({ headless: true, ...(executablePath ? { executablePath } : {}) });
  const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
  const errors = [];
  page.on("pageerror", (error) => errors.push(String(error)));
  await page.goto(`${url}/?syndocalViewportFixture=scene-matrix`);
  await page.locator('[data-workspace-option="control"]').click();
  await page.locator('[data-edit-domain-navigation] [data-control-mode-option="edit"]').click();

  const readout = page.locator("[data-control-fader-compact-readout]");
  const written = () => page.locator("button.written").evaluateAll((nodes) => nodes.map((node) => node.innerText.trim().split(/\s/)[0]));
  const expectReadout = async (pattern, message) => {
    await page.waitForFunction(([source]) => new RegExp(source).test(
      document.querySelector("[data-control-fader-compact-readout]")?.textContent ?? ""), [pattern], { timeout: 5_000 })
      .catch(async () => assert.fail(`${message}: ${await readout.textContent()}`));
  };

  // A group filter hides other fixtures, so opening a scene returns to All.
  await page.locator('[data-group-tab="back"]').click();
  const before = await readout.textContent();
  assert.doesNotMatch(before, /U0 A1$/, "the operator starts on another fixture");
  await page.locator('[data-scene-matrix-edit-strip="302"]').click();
  await expectReadout("^1 fixture/\\d+ attrs · U0 A1$", "the scene's own fixture is picked");
  assert.equal(await page.locator('[data-group-tab="back"].active').count(), 0, "the group filter is cleared");
  assert.deepEqual(await written(), ["Dimmer", "Fader"], "only categories the scene holds values for are marked");

  // Setup's Delete and arrow keys act on the pick: the scene's pick stays behind.
  await page.locator('[data-workspace-option="setup"]').click();
  await page.locator('[data-workspace-option="control"]').click();
  await expectReadout("^1 fixture/", "the scene's pick returns with Edit");

  await page.locator("[data-scene-settings] button[aria-label^='Close']").first().click();
  await page.waitForFunction((text) => document.querySelector("[data-control-fader-compact-readout]")?.textContent === text, before, { timeout: 5_000 })
    .catch(async () => assert.fail(`closing the scene returns to the earlier pick: ${await readout.textContent()}`));
  assert.equal(await page.locator('[data-group-tab="back"].active').count(), 1, "the earlier group filter returns");
  assert.deepEqual(errors, []);
  console.log("Scene edit selection passed: scene fixtures picked, stored categories marked, earlier pick restored on close.");
} finally {
  await browser?.close();
  await server?.close();
}
