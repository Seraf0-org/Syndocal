// The live editor shows one column per set of values, not one per fixture
// type, and the stage preview of an FX covers the members of its groups.
import assert from "node:assert/strict";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const control = (attribute, offset, functions = []) => ({
  attribute, channel_name: attribute, offsets: [offset], resolution: "EightBit", default_value: 0, functions,
});
const COLORS = ["ColorAdd_R", "ColorAdd_G", "ColorAdd_B"];
const fixture = (id, label, profile, attributes, group) => ({
  id, label, profile_name: profile, profile_source_path: `unit://${profile}`, manufacturer: "QA", mode_name: "Basic",
  universe: 0, address: id * 10, group_ids: [group], geometries: [],
  position: { x: 0, y: 0, z: 0 }, rotation: { pitch: 0, yaw: 0, roll: 0 },
  controls: attributes.map((attribute, index) => control(attribute, index + 1)),
  attribute_values: attributes.map((attribute) => ({ attribute, value: attribute === "Dimmer" ? 65_535 : 0 })),
  highlighted: false, soloed: false, parked: false,
});
const par = [1, 2, 3].map((id) => fixture(id, `EP-0${id}`, "PAR A", [...COLORS, "Dimmer"], "front/wash"));
const par2 = [4, 5].map((id) => fixture(id, `PLUS-0${id - 3}`, "PAR B", [...COLORS, "Dimmer"], "back"));
const bar = [6].map((id) => fixture(id, "BAR-01", "BAR", [...COLORS, "ColorAdd_A", "Dimmer"], "back"));
const all = [...par, ...par2, ...bar];

const server = await createServer({
  root: resolve(dirname(fileURLToPath(import.meta.url)), ".."), configFile: false, logLevel: "error",
  appType: "custom", optimizeDeps: { noDiscovery: true }, server: { middlewareMode: true },
});
try {
  const { groupPickedFixturesByType, fixtureValueColumns, compactFixtureNames } =
    await server.ssrLoadModule("/src/fixtureTypeLiveEdit.ts");
  const { previewSceneFxFixtures, sceneFxWrittenKeys, lightFxOnlyFixtures } = await server.ssrLoadModule("/src/sceneFxDefaults.ts");
  const { fixtureLiveColor } = await server.ssrLoadModule("/src/fixtureLiveColor.ts");

  const types = groupPickedFixturesByType(all);
  assert.equal(types.length, 3);
  const columns = (category, values = {}) => fixtureValueColumns(types, category, (item, channel) =>
    String(values[`${item.id}:${channel.attribute}`] ?? 0));
  const shape = (items) => items.map((column) => [column.fixtureNames, Boolean(column.all)]);

  assert.deepEqual(shape(columns("dimmer")), [["BAR-01, EP-01–03, PLUS-01–02", false]],
    "fixtures with the same value share one column across types");
  assert.deepEqual(shape(columns("color")), [["BAR-01", false], ["EP-01–03, PLUS-01–02", false]],
    "a type with another channel keeps its own column");
  const split = columns("color", { "2:ColorAdd_R": 255, "4:ColorAdd_R": 255 });
  assert.deepEqual(shape(split), [
    ["BAR-01", false],
    ["EP-01–03, PLUS-01–02", true],
    ["EP-01, EP-03, PLUS-02", false],
    ["EP-02, PLUS-01", false],
  ], "another value splits fixtures of one type and joins types that share it");
  assert.equal(new Set(split.map((column) => column.key)).size, split.length);
  assert.equal(compactFixtureNames(["Front", "A1", "A2", "A4"]), "Front, A1–2, A4");

  const color = { red: 65_535, green: 0, blue: 0 };
  const params = { Color: {
    fixture_ids: [], target_group_ids: ["front"], period_ms: 1_000, phase: 0, fixture_spread: 0,
    interpolation: "Linear", stops: [{ position: 0, color }, { position: 1, color }],
  } };
  const painted = previewSceneFxFixtures(all, params, 0);
  assert.deepEqual(
    painted.filter((item) => fixtureLiveColor(item, new Map()).color === "rgb(255, 0, 0)").map((item) => item.id),
    [1, 2, 3],
    "a group's colour FX paints its members, and only them",
  );

  // The desk marks the channels an FX sets, which the stored values sit under.
  const keys = (effect) => [...sceneFxWrittenKeys(all, [effect])].sort();
  assert.deepEqual(keys({ Color: { ...params.Color, fixture_ids: [6], target_group_ids: [] } }),
    ["6:ColorAdd_A", "6:ColorAdd_B", "6:ColorAdd_G", "6:ColorAdd_R"],
    "a colour FX also owns the other emitters, but not the dimmer");
  assert.deepEqual(keys({ Value: { fixture_ids: [1], target_group_ids: [], attribute: "Dimmer" } }), ["1:Dimmer"],
    "an FX the stage cannot draw is marked too");
  assert.deepEqual(keys({ Chaser: { features: [{ attribute: "Dimmer" }], steps: [
    { fixture_ids: [2], target_group_ids: [] }, { fixture_ids: [], target_group_ids: ["front"] },
  ] } }), ["1:Dimmer", "2:Dimmer", "3:Dimmer"]);
  // A scene with only an FX is played over another, so its preview is lit.
  const dark = [1, 4].map((id) => ({ ...all.find((item) => item.id === id),
    attribute_values: all[0].controls.map(({ attribute }) => ({ attribute, value: 0 })) }));
  const shown = (stored) => lightFxOnlyFixtures(dark, new Set(stored), new Set(["1:Dimmer"]))
    .map((item) => fixtureLiveColor(item, new Map()).color);
  assert.deepEqual(shown([]), ["rgb(255, 255, 255)", shown([])[1]]);
  assert.notEqual(shown([])[1], "rgb(255, 255, 255)", "a fixture no FX drives stays as stored");
  assert.notEqual(shown(["1:Dimmer"])[0], "rgb(255, 255, 255)", "a stored 0 stays 0");
  const sweep = lightFxOnlyFixtures(dark, new Set(), new Set(["1:ColorAdd_R"]))[0];
  const held = (attribute) => sweep.attribute_values.find((entry) => entry.attribute === attribute)?.value;
  assert.equal(held("Dimmer"), 65_535);
  assert.equal(held("ColorAdd_G"), 0, "a colour the FX sets is not filled under it");

  // What the engine answers goes over the stored values, channel by channel.
  const { applySceneFxSample } = await server.ssrLoadModule("/src/sceneFxEnginePreview.ts");
  const sampled = applySceneFxSample(dark, [{ fixture_id: 1, attribute: "Dimmer", value: 700 }]);
  assert.deepEqual(sampled[0].attribute_values,
    dark[0].attribute_values.map((entry) => entry.attribute === "Dimmer" ? { ...entry, value: 700 } : entry));
  assert.equal(sampled[1], dark[1], "other fixtures are left alone");
  console.log("Fixture value columns passed: columns follow values, FX previews reach group members, and FX channels are marked.");
} finally {
  await server.close();
}
