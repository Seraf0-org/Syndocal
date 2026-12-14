import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { closeHeadlessBrowser, createBrowserProfile, listProcesses, sweepAbandonedProfiles, usesProfile } from "./headless-browser-lib.mjs";

const prefix = "run-";
// A stand-in that carries the browser's argument and never exits by itself.
const standIn = (profile) => spawn(process.execPath, ["-e", "setInterval(()=>{},1000)", "--", `--user-data-dir=${profile}`], { stdio: "ignore", windowsHide: true });
const gone = async (child) => {
  for (let i = 0; i < 40 && child.exitCode === null && child.signalCode === null; i += 1) await new Promise((done) => setTimeout(done, 50));
  return child.exitCode !== null || child.signalCode !== null;
};

test("a profile is matched as a whole argument", () => {
  assert.equal(usesProfile("edge --user-data-dir=C:/p/run-ab --x", "C:/p/run-ab"), true);
  assert.equal(usesProfile("edge \"--user-data-dir=C:/p q/run-ab\" --x", "C:/p q/run-ab"), true);
  assert.equal(usesProfile("edge --user-data-dir=\"C:/p q/run-ab\"", "C:/p q/run-ab"), true);
  assert.equal(usesProfile("edge --user-data-dir=C:/p/run-abc", "C:/p/run-ab"), false);
  assert.equal(usesProfile("editor C:/p/run-ab", "C:/p/run-ab"), false);
  assert.equal(usesProfile("edge", "C:/p/run-ab"), false);
});

test("closing ends only this run's browser, and a swept run must be dead", async () => {
  // A non-ASCII folder, as in the owner's checkout path.
  const root = await mkdtemp(join(tmpdir(), "syndocal-ブラウザー-"));
  const children = [];
  try {
    const mine = await createBrowserProfile(root, prefix);
    const other = await createBrowserProfile(root, prefix);
    const [a, b] = [standIn(mine), standIn(other)];
    children.push(a, b);
    await closeHeadlessBrowser({ profile: mine });
    assert.equal(await gone(a), true);
    assert.equal(b.exitCode, null);
    assert.equal(existsSync(mine), false);

    // This process is alive, so its other profile stays.
    assert.deepEqual(await sweepAbandonedProfiles(root, prefix), []);
    assert.equal(b.exitCode, null);

    const dead = spawnSync(process.execPath, ["-e", ""], { windowsHide: true });
    const abandoned = join(root, prefix + "abandoned");
    const reused = join(root, prefix + "reused");
    const unknown = join(root, prefix + "unknown");
    for (const folder of [abandoned, reused, unknown]) await mkdir(folder);
    await writeFile(join(abandoned, "syndocal-owner.json"), JSON.stringify({ pid: dead.pid, startedAt: 1 }));
    await writeFile(join(reused, "syndocal-owner.json"), JSON.stringify({ pid: process.pid, startedAt: 1 }));
    const c = standIn(abandoned);
    children.push(c);
    const swept = await sweepAbandonedProfiles(root, prefix);
    // Start times are only known on Windows; elsewhere a live PID keeps the profile.
    assert.deepEqual(swept.sort(), (process.platform === "win32" ? [abandoned, reused] : [abandoned]).sort());
    assert.equal(await gone(c), true);
    assert.equal(b.exitCode, null);
    assert.equal(existsSync(unknown), true);
    assert.equal(existsSync(other), true);
  } finally {
    for (const child of children) child.kill("SIGKILL");
    await rm(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
  }
});

test("the process list includes this test", () => {
  assert.ok(listProcesses().some(({ pid }) => pid === process.pid));
});
