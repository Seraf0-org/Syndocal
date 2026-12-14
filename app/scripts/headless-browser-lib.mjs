// Start-up and clean-up shared by the checks that spawn a headless browser.
//
// Chromium's --headless=new relaunches itself: the spawned process exits while
// a re-parented one keeps running. Neither the child handle nor its exit code
// says whether the browser is gone, so ownership is proven by the run's unique
// profile directory on the command line. Nothing is ever ended by name alone.
import { spawnSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";

// Edge signs a new profile in with the Windows account by itself and syncs the
// owner's extensions. Their welcome tabs then open in front of the page under
// test, which counts as hidden and stops drawing, so a screenshot times out.
// A test browser must not use the owner's account or extensions at all.
export const isolatedBrowserArguments = Object.freeze([
  "--disable-sync",
  "--disable-extensions",
  "--disable-component-extensions-with-background-pages",
  "--disable-background-networking",
  "--allow-browser-signin=false",
  "--disable-features=msImplicitSignin,msForceBrowserSignIn",
]);

const ownerFile = "syndocal-owner.json";
const delay = (ms) => new Promise((done) => setTimeout(done, ms));

// Every process as { pid, startedAt (ms, Windows only), command }.
export function listProcesses() {
  if (process.platform === "win32") {
    const result = spawnSync("powershell.exe", ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command",
      "$ErrorActionPreference='Stop'\n"
        + "[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)\n"
        + "$rows=@(Get-CimInstance Win32_Process -Property ProcessId,CreationDate,CommandLine | ForEach-Object { [pscustomobject]@{ pid=[int64]$_.ProcessId; startedAt=$(if($_.CreationDate){([DateTimeOffset]$_.CreationDate).ToUnixTimeMilliseconds()}else{0}); command=[string]$_.CommandLine } })\n"
        + "[Console]::Out.Write((ConvertTo-Json -InputObject $rows -Compress))\n",
    ], { encoding: "utf8", windowsHide: true, timeout: 60_000, maxBuffer: 32 * 1024 * 1024 });
    if (result.error || result.status !== 0) throw new Error("Could not list processes: " + (result.error?.message ?? result.stderr));
    return JSON.parse(result.stdout);
  }
  const result = spawnSync("ps", ["-axww", "-o", "pid=,args="], { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 });
  if (result.error || result.status !== 0) throw new Error("Could not list processes: " + (result.error?.message ?? result.stderr));
  return result.stdout.split("\n").flatMap((line) => {
    const match = /^\s*(\d+)\s+(.*)$/u.exec(line);
    return match ? [{ pid: Number(match[1]), startedAt: 0, command: match[2] }] : [];
  });
}

// Only a whole --user-data-dir value counts, so one profile never matches
// another whose name starts the same way.
export function usesProfile(command, profile) {
  const fold = (value) => (process.platform === "win32" ? value.toLowerCase() : value);
  const text = fold(command);
  const option = fold("--user-data-dir=");
  const wanted = fold(profile);
  for (let at = text.indexOf(option); at !== -1; at = text.indexOf(option, at + 1)) {
    const rest = text.slice(at + option.length).replace(/^"/u, "");
    if (rest.startsWith(wanted) && /^(?:["\s]|$)/u.test(rest.slice(wanted.length))) return true;
  }
  return false;
}

const browsersUsing = (profile) => listProcesses().filter(({ pid, command }) => pid !== process.pid && usesProfile(command, profile));

async function endBrowsersUsing(profile, patienceMs) {
  const limit = Date.now() + patienceMs;
  let left = browsersUsing(profile);
  while (left.length > 0 && Date.now() < limit) {
    await delay(250);
    left = browsersUsing(profile);
  }
  for (let attempt = 0; left.length > 0 && attempt < 5; attempt += 1) {
    for (const { pid } of left) {
      try { process.kill(pid, "SIGKILL"); } catch (error) { if (error.code !== "ESRCH") console.error(`Could not end test browser PID ${pid}: ${error.message}`); }
    }
    await delay(400);
    left = browsersUsing(profile);
  }
  if (left.length > 0) throw new Error(`Test browser still running for ${profile}: PID ${left.map(({ pid }) => pid).join(", ")}`);
}

const removeProfile = (profile) => rm(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });

// The run that made the profile is alive only if its PID still belongs to it.
function ownerAlive(owner, processes) {
  const found = processes.find(({ pid }) => pid === owner.pid);
  if (!found) return false;
  return !found.startedAt || Math.abs(found.startedAt - owner.startedAt) < 10_000;
}

// A run that was itself killed cannot clean up, so the next one does. Profiles
// without an owner record, or whose run is still alive, are left alone.
export async function sweepAbandonedProfiles(root, prefix) {
  const owned = [];
  for (const entry of await readdir(root, { withFileTypes: true })) {
    if (!entry.isDirectory() || !entry.name.startsWith(prefix)) continue;
    const profile = join(root, entry.name);
    const owner = await readFile(join(profile, ownerFile), "utf8").then(JSON.parse).catch(() => null);
    if (Number.isInteger(owner?.pid) && Number.isFinite(owner?.startedAt)) owned.push({ profile, owner });
  }
  if (owned.length === 0) return [];
  const processes = listProcesses();
  const swept = [];
  for (const { profile, owner } of owned) {
    if (ownerAlive(owner, processes)) continue;
    await endBrowsersUsing(profile, 0);
    await removeProfile(profile);
    swept.push(profile);
  }
  return swept;
}

export async function createBrowserProfile(root, prefix) {
  const profileRoot = resolve(root);
  await mkdir(profileRoot, { recursive: true });
  const swept = await sweepAbandonedProfiles(profileRoot, prefix);
  if (swept.length > 0) console.log(`Cleaned up ${swept.length} test browser profile(s) left by an interrupted run.`);
  const profile = await mkdtemp(join(profileRoot, prefix));
  await writeFile(join(profile, ownerFile), JSON.stringify({ pid: process.pid, startedAt: Math.round(Date.now() - process.uptime() * 1000) }));
  return profile;
}

// Ask through CDP first, then end whatever still uses this run's profile.
export async function closeHeadlessBrowser({ profile, socket, requestClose }) {
  const asked = socket?.readyState === WebSocket.OPEN;
  if (asked) await Promise.race([Promise.resolve(requestClose()).catch(() => {}), delay(5_000)]);
  socket?.close();
  if (!profile) return;
  await endBrowsersUsing(profile, asked ? 5_000 : 0);
  await removeProfile(profile);
}
