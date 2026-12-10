import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import ts from "typescript";

const source = await readFile(new URL("../src/engineSnapshotLiveState.ts", import.meta.url), "utf8");
assert.doesNotMatch(source, /safety_blackout/, "the snapshot carries only the ordinary blackout");
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
});
const { mergeEngineSnapshotSyncResponse } = await import(
  `data:text/javascript;base64,${Buffer.from(outputText).toString("base64")}`
);
const current = {
  blackout: true, authored_blackout: true,
  video: { blackout: false, media_assets: [] },
};
let previous = current;
for (const enabled of [false, true]) {
  const merged = mergeEngineSnapshotSyncResponse(previous, {
    revision: 2, delta: { authored_blackout: enabled },
  });
  assert.equal(merged.authored_blackout, enabled, "authored_blackout must apply even when effective blackout is unchanged");
  assert.equal(merged.blackout, true);
  assert.strictEqual(merged.video, current.video, "a lighting delta must not clone or alter the video section");
  const unchanged = mergeEngineSnapshotSyncResponse(merged, { revision: 3, delta: {} });
  assert.deepEqual(unchanged, merged, "omitted fields must preserve the last accepted state");
  previous = merged;
}
console.log("blackout snapshot delta: authored changes and video reference preservation passed");
