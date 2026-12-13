import type { CueSummary, PatchedFixtureSummary } from "./types";
import type { FaderValueMap } from "./createFaderValueController";

/** The editor reads authored targets, never the running look or MIDI projection. */
export function sceneEditFaderValues(
  fixtures: PatchedFixtureSummary[], cue: CueSummary, edits: FaderValueMap = {},
): FaderValueMap {
  const saved = new Map(cue.targets.map(target => [target.fixture_id,
    new Map(target.values.map(value => [value.attribute, value.value]))]));
  const values: FaderValueMap = {};
  for (const fixture of fixtures) {
    for (const control of fixture.controls) {
      const key = `${fixture.id}:${control.attribute}`;
      values[key] = edits[key] ?? saved.get(fixture.id)?.get(control.attribute) ?? control.default_value;
    }
  }
  return values;
}

/** The fixtures as the open scene lights them, for the stage preview. */
export function sceneEditStageFixtures(
  fixtures: PatchedFixtureSummary[], values: FaderValueMap,
): PatchedFixtureSummary[] {
  return fixtures.map(fixture => ({
    ...fixture,
    attribute_values: fixture.controls.map(control => ({
      attribute: control.attribute,
      value: values[`${fixture.id}:${control.attribute}`] ?? control.default_value,
    })),
  }));
}

/** `fixture:attribute` keys the scene holds, so a stored 0 is not shown as OFF. */
export function sceneEditStoredKeys(cue: CueSummary, edits: FaderValueMap = {}): Set<string> {
  return new Set([
    ...cue.targets.flatMap(target => target.values.map(value => `${target.fixture_id}:${value.attribute}`)),
    ...Object.keys(edits),
  ]);
}
