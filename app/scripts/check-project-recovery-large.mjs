import assert from "node:assert/strict";
import {
  createProjectRecoveryCheckpoint,
  loadProjectRecoveryStorageState,
  prepareProjectRecoveryCheckpoint,
  prepareStoredProjectRecovery,
  registerProjectRecoveryIntent,
  saveProjectRecoveryCheckpoint,
  tombstoneProjectRecoveryCheckpoint,
} from "../src/projectRecoveryStorage.ts";

// A large show must still fit browser storage, which holds ~5M characters.
const QUOTA = 5_000_000;
const KEY = "syndocal.projectRecovery.v1";
let values = new Map();
globalThis.window = {
  localStorage: {
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => {
      if (value.length > QUOTA) throw new Error("quota exceeded");
      values.set(key, value);
    },
    removeItem: (key) => values.delete(key),
  },
};
const project = (cueCount) => ({
  version: 2, app: "Syndocal",
  snapshot: {
    fixtures: [],
    cues: Array.from({ length: cueCount }, (_, id) => ({ id, label: `シーン ${id}`, values: Array(40).fill(id % 255) })),
  },
});
const large = createProjectRecoveryCheckpoint(project(60_000), "C:/show/large.sdc", "large");
assert.ok(JSON.stringify(large).length > QUOTA);
assert.equal(saveProjectRecoveryCheckpoint(large, 4), false, "uncompressed, the project cannot be stored");
await prepareProjectRecoveryCheckpoint(large);
assert.equal(saveProjectRecoveryCheckpoint(large, 4), true);
assert.equal(saveProjectRecoveryCheckpoint(large, 4), true, "its own compressed envelope is replaceable");

// A restarted renderer has none of the in-memory state: load a fresh module.
const stored = values.get(KEY);
const restarted = await import("../src/projectRecoveryStorage.ts?restart");
assert.throws(() => restarted.loadProjectRecoveryStorageState(4), /Stored data was kept/);
await restarted.prepareStoredProjectRecovery();
const reloaded = restarted.loadProjectRecoveryStorageState(4);
assert.deepEqual(reloaded, { kind: "checkpoint", recovery_authority_serial: 4, checkpoint: large });
assert.equal(restarted.loadProjectRecoveryStorageState(5).kind, "none");
// The synchronous recovery handoff can store the reloaded project again.
const intent = restarted.registerProjectRecoveryIntent(reloaded.checkpoint, 4, 1);
assert.ok(intent);
assert.equal(restarted.loadProjectRecoveryStorageState(5).kind, "intent");
assert.deepEqual(restarted.loadProjectRecoveryStorageState(5).intent.checkpoint, large);
assert.equal(tombstoneProjectRecoveryCheckpoint(6), true, "a compressed intent can be retired");

// Damaged or foreign compressed data is reported and never overwritten.
for (const broken of [
  stored.replace(/"project_gzip":"[^"]{200}/, '"project_gzip":"'),
  stored.replace('"signature":"large"', '"signature":null'),
  stored.replace('"version":3', '"version":9'),
]) {
  assert.notEqual(broken, stored);
  values = new Map([[KEY, broken]]);
  const fresh = await import(`../src/projectRecoveryStorage.ts?broken=${broken.length}${broken.includes('"version":9')}`);
  await assert.rejects(async () => {
    await fresh.prepareStoredProjectRecovery();
    fresh.loadProjectRecoveryStorageState(4);
  }, /Stored data was kept/);
  assert.equal(values.get(KEY), broken);
}

// Small projects keep the plain format older versions can read.
values = new Map();
const small = createProjectRecoveryCheckpoint(project(3), null, "small");
await prepareProjectRecoveryCheckpoint(small);
assert.equal(saveProjectRecoveryCheckpoint(small, 0), true);
assert.deepEqual(JSON.parse(values.get(KEY)).checkpoint.project, small.project);
await prepareStoredProjectRecovery();
assert.deepEqual(loadProjectRecoveryStorageState(0).checkpoint, small);
assert.ok(registerProjectRecoveryIntent(small, 0, 1));

console.log("large project recovery ok");
