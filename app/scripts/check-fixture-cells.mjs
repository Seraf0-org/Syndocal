import assert from "node:assert/strict";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

// Cell pick (Daslight): a multi-cell fixture's LIVE EDIT shows one set of
// cell controls, and a write lands on the matching control of every picked
// cell. Shared controls (master dimmer, pan) are written as they are.

const appRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");

const control = (attribute, offset) => ({
  attribute,
  channel_name: attribute,
  offsets: [offset],
  resolution: "EightBit",
  default_value: 0,
  functions: [],
});

const fixture = (controls) => ({
  id: 1,
  label: "Cell fixture",
  profile_source_path: "unit://fixture-cells",
  profile_name: "Cell fixture",
  manufacturer: "Syndocal QA",
  mode_name: "cells",
  universe: 0,
  address: 1,
  group_ids: [],
  position: { x: 0, y: 0, z: 0 },
  rotation: { pitch: 0, yaw: 0, roll: 0 },
  geometries: [],
  controls: controls.map((attribute, index) => control(attribute, index + 1)),
  attribute_values: [],
  highlighted: false,
  soloed: false,
  parked: false,
});

const bar = fixture([
  "Dimmer", "Red1", "Green1", "Blue1", "Red2", "Green2", "Blue2", "Red3", "Green3", "Blue3", "Strobe",
]);
// Daslight numbers channels, not cells: "Dimmer1" and "Strobe2" are shared.
const daslightBar = fixture([
  "Dimmer1", "Strobe2", "Red1", "Green1", "Blue1", "Red2", "Green2", "Blue2",
]);
const par = fixture(["Dimmer", "Red", "Green", "Blue"]);

const server = await createServer({
  root: appRoot,
  configFile: false,
  logLevel: "error",
  appType: "custom",
  optimizeDeps: { noDiscovery: true },
  server: { middlewareMode: true },
});

try {
  const {
    expandCellAttribute,
    fixtureCellCount,
    fixtureCellModel,
    fixturePickUnits,
    fixtureReferenceCellControls,
    expandPickUnitsToCells,
    collapsePickUnits,
    invertPickUnits,
    keepEveryPickUnit,
    stepPickUnits,
  } = await server.ssrLoadModule("/src/fixtureCells.ts");

  assert.equal(fixtureCellCount(bar), 3, "a three-pixel bar has three cells");
  assert.equal(fixtureCellCount(par), 1, "a par has no separate cells");
  assert.deepEqual(fixtureCellModel(bar).cellAttributes, [
    ["Red1", "Green1", "Blue1"],
    ["Red2", "Green2", "Blue2"],
    ["Red3", "Green3", "Blue3"],
  ]);
  assert.equal(fixtureCellModel(bar).cellOfAttribute.has("Dimmer"), false, "the master dimmer is shared");

  assert.deepEqual(
    fixtureReferenceCellControls(bar, 2).map((entry) => entry.attribute),
    ["Dimmer", "Red2", "Green2", "Blue2", "Strobe"],
    "LIVE EDIT shows the shared controls and one reference cell",
  );
  assert.deepEqual(
    fixtureReferenceCellControls(par, 1).map((entry) => entry.attribute),
    ["Dimmer", "Red", "Green", "Blue"],
  );

  assert.deepEqual(expandCellAttribute(bar, "Red1", [3, 1]), ["Red3", "Red1"], "writes follow pick order");
  assert.deepEqual(expandCellAttribute(bar, "Green2", null), ["Green1", "Green2", "Green3"], "a whole pick writes every cell");
  assert.deepEqual(expandCellAttribute(bar, "Dimmer", [2]), ["Dimmer"], "shared controls stay single");
  assert.deepEqual(expandCellAttribute(bar, "Strobe", [1, 2]), ["Strobe"]);
  assert.deepEqual(expandCellAttribute(par, "Red", [2]), ["Red"], "single-cell fixtures ignore cells");
  assert.deepEqual(
    fixtureReferenceCellControls(daslightBar, 2).map((entry) => entry.attribute),
    ["Dimmer1", "Strobe2", "Red2", "Green2", "Blue2"],
    "channel-numbered master controls stay visible for every cell",
  );
  assert.deepEqual(expandCellAttribute(daslightBar, "Strobe2", [1]), ["Strobe2"]);

  assert.deepEqual(
    fixturePickUnits([4, 1, 7], [{ fixtureId: 1, cell: 3 }, { fixtureId: 1, cell: 1 }]),
    [
      { fixtureId: 4, cell: null },
      { fixtureId: 1, cell: 3 },
      { fixtureId: 1, cell: 1 },
      { fixtureId: 7, cell: null },
    ],
    "pick units keep fixture order and cell pick order",
  );
  // Selection column: fixture 1 is a 3-cell bar, fixture 2 a par.
  const cellCountOf = (fixtureId) => (fixtureId === 1 ? 3 : 1);
  const universe = expandPickUnitsToCells(
    [{ fixtureId: 1, cell: null }, { fixtureId: 2, cell: null }],
    cellCountOf,
  );
  const unit = (fixtureId, cell) => ({ fixtureId, cell });
  assert.deepEqual(universe, [unit(1, 1), unit(1, 2), unit(1, 3), unit(2, null)]);
  assert.deepEqual(
    collapsePickUnits([unit(1, 3), unit(1, 1), unit(1, 2), unit(2, null)], cellCountOf),
    { fixtureIds: [1, 2], cellPicks: [] },
    "a fixture with every cell picked collapses to a whole pick",
  );
  assert.deepEqual(
    collapsePickUnits([unit(1, 3), unit(2, null), unit(1, 1)], cellCountOf),
    { fixtureIds: [1, 2], cellPicks: [{ fixtureId: 1, cell: 3 }, { fixtureId: 1, cell: 1 }] },
  );
  assert.deepEqual(invertPickUnits(universe, [unit(1, 2), unit(2, null)]), [unit(1, 1), unit(1, 3)]);
  assert.deepEqual(keepEveryPickUnit(universe, 2), [unit(1, 1), unit(1, 3)], "½ keeps the 1st and 3rd");
  assert.deepEqual(keepEveryPickUnit(universe, 3), [unit(1, 1), unit(2, null)], "⅓ keeps the 1st and 4th");
  assert.deepEqual(stepPickUnits(universe, [unit(1, 2)], -1), [unit(1, 1)], "↓ steps back one cell");
  assert.deepEqual(stepPickUnits(universe, [unit(1, 1)], -1), [unit(2, null)], "↓ wraps to the last cell in patch order");
  assert.deepEqual(stepPickUnits(universe, [unit(1, 3)], 1), [unit(2, null)], "↑ crosses into the next fixture");
  assert.deepEqual(stepPickUnits(universe, [unit(2, null)], 1), [unit(1, 1)]);

  // A COLOR FX made while cells are picked runs over those cells, in pick
  // order, like Daslight's BEAMS; without a cell pick it keeps scene targets.
  const { defaultSceneFxParams } = await server.ssrLoadModule("/src/sceneFxDefaults.ts");
  const sceneBar = { ...bar, id: 11 };
  const scenePar = { ...par, id: 12 };
  const cue = { targets: [{ fixture_id: 12, values: [] }], effect_targets: [], group_id: null };
  const cellColor = defaultSceneFxParams("COLOR FX", cue, [sceneBar, scenePar], [unit(11, 3), unit(11, 1), unit(12, null)]);
  assert.deepEqual(cellColor.Color.fixture_ids, [11, 12]);
  assert.deepEqual(cellColor.Color.spatial_pattern.beam_targets, [
    { fixture_id: 11, beam_index: 2, selection_index: 0 },
    { fixture_id: 11, beam_index: 0, selection_index: 1 },
    { fixture_id: 12, beam_index: 0, selection_index: 2 },
  ]);
  const sceneColor = defaultSceneFxParams("COLOR FX", cue, [sceneBar, scenePar]);
  assert.deepEqual(sceneColor.Color.fixture_ids, [12]);
  assert.deepEqual(sceneColor.Color.spatial_pattern.beam_targets, []);
  // CHASER and VALUE run a virtual per-cell Dimmer over the picked cells.
  const cellChaser = defaultSceneFxParams("CHASER FX", cue, [sceneBar, scenePar], [unit(11, 3), unit(11, 1)]);
  assert.deepEqual(cellChaser.Chaser.steps.map((step) => step.beam_targets), [
    [{ fixture_id: 11, beam_index: 2, selection_index: 0, feature_attribute: "Dimmer" }],
    [{ fixture_id: 11, beam_index: 0, selection_index: 1, feature_attribute: "Dimmer" }],
  ]);
  assert.deepEqual(cellChaser.Chaser.steps.flatMap((step) => step.fixture_ids), []);
  assert.deepEqual(cellChaser.Chaser.features.map((feature) => feature.attribute), ["Dimmer"]);
  const oneCellChaser = defaultSceneFxParams("CHASER FX", cue, [sceneBar, scenePar], [unit(11, 2)]);
  assert.equal(oneCellChaser.Chaser.steps.length, 2, "a one-cell chaser keeps its off step");
  const cellValue = defaultSceneFxParams("VALUE FX", cue, [sceneBar, scenePar], [unit(11, 2), unit(12, null)]);
  assert.deepEqual(cellValue.Value.fixture_ids, [11, 12]);
  assert.deepEqual(cellValue.Value.spatial_pattern.beam_targets, [
    { fixture_id: 11, beam_index: 1, selection_index: 0, feature_attribute: "Dimmer" },
    { fixture_id: 12, beam_index: 0, selection_index: 1, feature_attribute: "Dimmer" },
  ]);
  // Without a generic Dimmer feature there is nothing to modulate per cell.
  const noDimmerBar = { ...daslightBar, id: 14 };
  const fallbackChaser = defaultSceneFxParams("CHASER FX", cue, [noDimmerBar, scenePar], [unit(14, 1)]);
  assert.deepEqual(fallbackChaser.Chaser.steps.flatMap((step) => step.fixture_ids), [12], "no Dimmer keeps scene targets");
  // MOVE folds picked cells to their fixtures.
  const mover = { ...fixture(["Pan", "Tilt", "Dimmer"]), id: 13 };
  const cellMove = defaultSceneFxParams("MOVE FX", cue, [sceneBar, scenePar, mover], [unit(11, 1), unit(13, null)]);
  assert.deepEqual(cellMove.Move.fixture_ids, [13]);
  console.log("fixture cell checks passed");
} finally {
  await server.close();
}
