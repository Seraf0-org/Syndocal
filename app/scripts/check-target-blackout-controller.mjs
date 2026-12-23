import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import ts from "typescript";
const source = await readFile(new URL("../src/createTargetBlackoutController.ts", import.meta.url), "utf8");
const appSource = await readFile(new URL("../src/App.tsx", import.meta.url), "utf8");
const calls = [];
let finish;
const exports = {};
const mock = {
  setLiveOutputLevel: async (_invoke, { kind, target, enabled }) => {
    assert.equal(kind, "blackout");
    calls.push([target, enabled]);
    await new Promise(resolve => { finish = resolve; });
  },
};
const transpileCommonJs = (text, fileName) => ts.transpileModule(text, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  fileName,
}).outputText;
const driveExports = {};
new Function("require", "exports", transpileCommonJs(
  await readFile(new URL("../src/outputDriveStatus.ts", import.meta.url), "utf8"), "outputDriveStatus.ts",
))(name => { assert.fail(`outputDriveStatus must stay dependency-free, required ${name}`); }, driveExports);
new Function("require", "exports", transpileCommonJs(source, "createTargetBlackoutController.ts"))(name => {
  if (name === "./outputDriveStatus") return driveExports;
  assert.equal(name, "./liveOutputLevel"); return mock;
}, exports);
const messages = [];
let refreshes = 0;
assert.doesNotMatch(source, /safety|executeBlackoutRelease/i, "operator blackout is the only blackout; there is no separate emergency latch");
const controller = exports.createTargetBlackoutController({
  invoke() { throw new Error("unexpected direct IPC"); },
  refreshSnapshot: async () => { refreshes++; },
  setMessage: message => messages.push(message),
});
const first = controller.setLightingBlackout(true);
await controller.setVideoBlackout(true);
assert.deepEqual(calls, [["lighting", true]], "pending ordinary operation must not race another target");
finish(); await first;
for (const [method, target] of [["setVideoBlackout", "video"], ["setAllBlackout", "both"]]) {
  const work = controller[method](false); finish(); await work;
  assert.deepEqual(calls.at(-1), [target, false]);
}
mock.setLiveOutputLevel = async () => { throw new Error("rejected"); };
await controller.setLightingBlackout(false);
assert.deepEqual(messages, ["Error: rejected"]);
assert.equal(refreshes, 3, "failed action must not pretend to refresh success; pending must reset");

// The saved project identity converges behind the blackout. A slow or failed
// read there must never hold the next press.
let failConvergence;
let orderedSnapshots = 0;
const orderedMessages = [];
const orderedCalls = [];
mock.setLiveOutputLevel = async (_invoke, { enabled }) => { orderedCalls.push(enabled); };
const orderedController = exports.createTargetBlackoutController({
  invoke() { throw new Error("unexpected direct IPC"); },
  refreshProjectAuthority: () => new Promise((_resolve, reject) => { failConvergence = reject; }),
  refreshSnapshot: async () => { orderedSnapshots += 1; },
  setMessage: message => orderedMessages.push(message),
});
await orderedController.setLightingBlackout(true);
await orderedController.setLightingBlackout(false);
assert.deepEqual(orderedCalls, [true, false], "a pending project read does not hold the next blackout press");
assert.equal(orderedSnapshots, 2);
failConvergence(new Error("canonical authority unavailable"));
await new Promise(resolve => setTimeout(resolve, 0));
assert.deepEqual(orderedMessages, ["Error: canonical authority unavailable"], "a failed project read stays visible");

// The one frontend payload every live level uses.
{
  const live = {};
  new Function("require", "exports", transpileCommonJs(
    await readFile(new URL("../src/liveOutputLevel.ts", import.meta.url), "utf8"), "liveOutputLevel.ts",
  ))(name => { assert.fail(`liveOutputLevel needs no runtime import, required ${name}`); }, live);
  const sent = [];
  await live.setLiveOutputLevel(async (...args) => { sent.push(args); }, { kind: "blackout", target: "both", enabled: true });
  await live.setLiveOutputLevel(async (...args) => { sent.push(args); }, { kind: "blackout", target: "both", enabled: false });
  assert.deepEqual(sent, [
    ["engage_live_blackout_v1", { target: "both" }],
    ["set_live_output_level_v1", { level: { kind: "blackout", target: "both", enabled: false } }],
  ], "engaging has its own command, the only live level a Full Lock admits");

  // One value in flight per fader; overtaken values are skipped, the last one wins.
  const levels = [];
  const releases = [];
  const slow = (_command, { level }) => new Promise((resolve) => { levels.push(level); releases.push(resolve); });
  const settle = () => new Promise(resolve => setTimeout(resolve, 0));
  const master = level => live.setLiveFaderLevel(slow, { kind: "lighting_master", level });
  const moves = [master(0.1), master(0.2), master(0.3)];
  const group = live.setLiveFaderLevel(slow, { kind: "group_submaster", group_id: "front", level: 0.5 });
  assert.deepEqual(levels.map(({ level }) => level), [0.1, 0.5], "faders do not wait for each other");
  releases[0](); releases[1]();
  await settle();
  assert.deepEqual(levels.map(({ level }) => level), [0.1, 0.5, 0.3], "0.2 was overtaken by 0.3");
  releases[2]();
  await Promise.all([...moves, group]);
  await assert.rejects(live.setLiveFaderLevel(async () => { throw new Error("refused"); }, { kind: "lighting_master", level: 1 }), /refused/);
  await live.setLiveFaderLevel(async () => undefined, { kind: "lighting_master", level: 1 });
}
for (const kind of ["lighting_master", "group_submaster", "video_master"]) {
  assert.ok(appSource.includes(`await setLiveFaderLevel(invoke, { kind: "${kind}"`), `${kind} moves at once`);
}

const convergenceSource = await readFile(
  new URL("../src/timelineFollowAuthorityConvergence.ts", import.meta.url),
  "utf8",
);
const convergenceOutput = ts.transpileModule(convergenceSource, {
  compilerOptions: {
    module: ts.ModuleKind.ESNext,
    target: ts.ScriptTarget.ES2022,
    importsNotUsedAsValues: ts.ImportsNotUsedAsValues.Remove,
  },
  fileName: "timelineFollowAuthorityConvergence.ts",
}).outputText;
const {
  createTimelineFollowAuthorityConvergence,
  timelineFollowRuntimeProjectChangedMessage,
} = await import(`data:text/javascript;base64,${Buffer.from(convergenceOutput).toString("base64")}`);
assert.equal(
  timelineFollowRuntimeProjectChangedMessage,
  "Project changed since this Timeline Follow runtime read was issued; retry",
  "Follow convergence is keyed to the exact native stale-read message",
);

const deferred = () => {
  let resolve;
  const promise = new Promise(resolvePromise => { resolve = resolvePromise; });
  return { promise, resolve };
};
const oldAuthority = { project_epoch: 3, project_revision: 10, checkpoint_hash: "a" };
const nextAuthority = { project_epoch: 3, project_revision: 11, checkpoint_hash: "b" };
let currentAuthority = oldAuthority;
let refreshAuthorityCalls = 0;
const pendingAuthorityRefresh = deferred();
const convergence = createTimelineFollowAuthorityConvergence({
  isCurrent: captured => captured.project_epoch === currentAuthority.project_epoch
    && captured.project_revision === currentAuthority.project_revision
    && captured.checkpoint_hash === currentAuthority.checkpoint_hash,
  inFlightAuthorityPoll: () => null,
  refreshAuthority: async () => {
    refreshAuthorityCalls += 1;
    await pendingAuthorityRefresh.promise;
  },
});
const staleReadA = convergence.converge(oldAuthority);
const staleReadB = convergence.converge(oldAuthority);
assert.strictEqual(staleReadA, staleReadB, "concurrent old Follow reads share one authority convergence");
assert.equal(refreshAuthorityCalls, 1, "one exact stale identity starts one canonical convergence");
pendingAuthorityRefresh.resolve();
assert.equal(
  await staleReadA,
  false,
  "a failed/current convergence does not claim that the old identity was superseded",
);
assert.equal(await staleReadB, false, "the concurrent stale read observes the same unsuperseded result");
currentAuthority = nextAuthority;
assert.equal(
  await convergence.converge(oldAuthority),
  true,
  "stale warning suppression becomes valid only after the current identity advances",
);

currentAuthority = oldAuthority;
let preCommitPoll = deferred();
let freshPollCalls = 0;
const freshConvergence = createTimelineFollowAuthorityConvergence({
  isCurrent: captured => captured.project_revision === currentAuthority.project_revision,
  inFlightAuthorityPoll: () => preCommitPoll.promise,
  refreshAuthority: async () => {
    freshPollCalls += 1;
    currentAuthority = nextAuthority;
  },
});
const freshAttempt = freshConvergence.converge(oldAuthority);
assert.equal(freshPollCalls, 0, "a pre-commit poll is allowed to settle before the fresh convergence poll");
preCommitPoll.resolve();
assert.equal(await freshAttempt, true, "the fresh poll advances the canonical authority");
assert.equal(freshPollCalls, 1, "the pre-commit poll cannot be mistaken for post-commit convergence");

let failedConvergenceCalls = 0;
const failedConvergence = createTimelineFollowAuthorityConvergence({
  isCurrent: captured => captured.project_revision === oldAuthority.project_revision,
  inFlightAuthorityPoll: () => null,
  refreshAuthority: async () => {
    failedConvergenceCalls += 1;
    throw new Error("canonical authority read failed");
  },
});
assert.equal(await failedConvergence.converge(oldAuthority), false, "failed authority read remains unsuperseded");
assert.equal(await failedConvergence.converge(oldAuthority), false, "the same stale identity is not retried repeatedly");
assert.equal(failedConvergenceCalls, 1, "failed canonical convergence is one-shot per stale identity");

assert.equal(await failedConvergence.suppressStaleReadError("transport unavailable", oldAuthority), false);
assert.equal(failedConvergenceCalls, 1, "unrelated errors must not start convergence");
assert.equal(await failedConvergence.suppressStaleReadError(timelineFollowRuntimeProjectChangedMessage, oldAuthority), false);
currentAuthority = nextAuthority;
assert.equal(await convergence.suppressStaleReadError(timelineFollowRuntimeProjectChangedMessage, oldAuthority), true);
assert.equal(await convergence.suppressStaleReadError("transport unavailable", oldAuthority), false,
  "even a superseded identity cannot turn unrelated errors into a stale-read match");
assert.match(appSource, /if \(await suppressStaleTimelineFollowReadError\(detail, authority\)\) return null;/,
  "the UI delegates the exact error and captured identity to the convergence policy");
assert.match(
  appSource,
  /if \(showError && isProjectAuthorityIdentityCurrent\(authority\) && detail !== timelineFollowRuntimeLastError\)/,
  "current or failed convergence retains the existing explicit Follow warning path",
);
// Standby / no output authority: the blackout is explained before any command is
// sent, and the refusal retires on state change.
{
  const standbyCalls = [];
  const standbyMessages = [];
  const cleared = [];
  let drive = driveExports.classifyOutputDrive({ state: "Ready", effective_role: "Standby", desired_role: "Standby" }, false);
  assert.deepEqual(drive, { kind: "blocked", reason: "standby", message: "Standby: this machine is not driving outputs" });
  assert.equal(driveExports.outputDriveBlockedMessage(drive), "Standby: this machine is not driving outputs");
  assert.equal(driveExports.classifyOutputDrive({ state: "Ready", effective_role: "Both", desired_role: "Both" }, false).reason, "no_lease");
  assert.equal(driveExports.classifyOutputDrive({ state: "Transitioning", effective_role: "Standby", desired_role: "Both" }, false).reason, "fenced");
  assert.deepEqual(
    driveExports.classifyOutputDrive({ state: "Ready", effective_role: "Standby", desired_role: "Standby" }, true),
    { kind: "driving" },
    "a held Lighting+Video lease always means this machine drives outputs",
  );
  mock.setLiveOutputLevel = async (_invoke, { target, enabled }) => { standbyCalls.push([target, enabled]); };
  const standby = exports.createTargetBlackoutController({
    invoke() { throw new Error("unexpected direct IPC"); },
    refreshSnapshot: async () => undefined,
    setMessage: (message, key) => standbyMessages.push([message, key]),
    clearMessage: key => cleared.push(key),
    checkOutputDrive: async () => drive,
  });
  for (const method of ["setLightingBlackout", "setVideoBlackout", "setAllBlackout"]) {
    await standby[method](true);
    await standby[method](false);
  }
  assert.deepEqual(standbyCalls, [], "no blackout command is sent while this machine cannot act");
  assert.equal(standbyMessages.length, 6);
  assert.ok(standbyMessages.every(([message, key]) => key === "blackout-unavailable"
    && message === "No blackout was applied. Standby: this machine is not driving outputs."),
  "every refusal is one clear keyed message");
  assert.deepEqual(cleared, [], "a refused blackout never claims success");
  // Driving machines are never blocked, and unknown never blocks.
  for (const reachable of [{ kind: "driving" }, { kind: "unknown" }]) {
    drive = reachable;
    await standby.setVideoBlackout(true);
  }
  assert.deepEqual(standbyCalls, [["video", true], ["video", true]]);
  assert.deepEqual(cleared, ["blackout-unavailable", "blackout-unavailable"], "success retires a stale refusal");
  // A refusal that still happens after the pre-check explains the role instead of the raw error.
  standbyMessages.length = 0;
  let checks = 0;
  const racing = exports.createTargetBlackoutController({
    invoke() { throw new Error("unexpected direct IPC"); },
    refreshSnapshot: async () => undefined,
    setMessage: (message, key) => standbyMessages.push([message, key]),
    checkOutputDrive: async () => (++checks === 1 ? { kind: "driving" } : driveExports.classifyOutputDrive({ state: "Ready", effective_role: "Standby", desired_role: "Standby" }, false)),
  });
  mock.setLiveOutputLevel = async () => { throw new Error("Lighting output is blocked"); };
  await racing.setVideoBlackout(true);
  assert.deepEqual(standbyMessages, [["No blackout was applied. Standby: this machine is not driving outputs.", "blackout-unavailable"]]);
}
const standbyWiring = {
  app: appSource,
  workspace: await readFile(new URL("../src/components/AppWorkspaceView.tsx", import.meta.url), "utf8"),
  chrome: await readFile(new URL("../src/components/WorkspaceChrome.tsx", import.meta.url), "utf8"),
  desk: await readFile(new URL("../src/components/VideoPerformDesk.tsx", import.meta.url), "utf8"),
};
assert.match(standbyWiring.app, /checkOutputDrive: readOutputDriveForAction,/, "the one blackout controller receives the fresh output-authority check (after a pending automatic take)");
assert.match(standbyWiring.app, /const drive = await readOutputDriveForAction\(\);\s*if \(drive\.kind === "blocked"\)[\s\S]*?return setVideoBlackout\(enabled\);/, "the role is explained in-app; otherwise Blackout acts at once");
// 2b0424df extracted workspace JSX; the controller still owns the accessor.
assert.match(standbyWiring.app, /const appWorkspaceModel = \{[^}]*\bblackoutBlockedReason,/,
  "the workspace model receives the controller-owned blocked-reason accessor");
assert.match(standbyWiring.app, /<AppWorkspaceView model=\{appWorkspaceModel\}/,
  "the rendered workspace receives the authoritative model");
assert.match(standbyWiring.workspace, /const \{[^}]*\bblackoutBlockedReason,[\s\S]*?\} = props\.model;/,
  "the workspace consumes the model's blocked-reason accessor");
assert.match(standbyWiring.workspace, /<WorkspaceChrome\b[^>]*blackoutBlockedReason=\{blackoutBlockedReason\(\)\}/,
  "top-bar DMX/VID/ALL keys receive the reason");
assert.equal((standbyWiring.chrome.match(/aria-disabled=\{props\.blackoutBlockedReason \? "true" : undefined\}/g) ?? []).length, 3, "DMX, VID and ALL keys expose the reason without disappearing");
assert.match(standbyWiring.desk, /aria-disabled=\{blackoutBlockedReason\(\) \? "true" : undefined\}/, "Perform desk Blackout exposes the reason");
assert.doesNotMatch(standbyWiring.chrome + standbyWiring.desk, /\sdisabled=\{[^}]*blackoutBlockedReason/, "emergency keys are never removed from the tab order");
console.log("target blackout controller: PASS (immediate blackout, failure visibility, and bounded Timeline Follow stale-read convergence)");
