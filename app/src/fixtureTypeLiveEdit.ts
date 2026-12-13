import { colorCandidates } from "./fixtureControlRuntime";
import { fixtureReferenceCellControls } from "./fixtureCells";
import {
  fixtureTypeKey,
  fixtureTypeLabel,
  fixtureVisualKind,
  type MappingFixtureVisualKind,
} from "./fixtureVisuals";
import type { AttributeControl, PatchedFixtureSummary } from "./types";
import { controlCategoryForAttribute, type ControlCategory } from "./uiModes";

export interface FixtureTypeSelectionGroup {
  key: string;
  label: string;
  manufacturer: string;
  mode: string;
  visualKind: MappingFixtureVisualKind;
  fixtures: PatchedFixtureSummary[];
  /** Cell whose controls stand for every picked cell of a multi-cell type. */
  referenceCell?: number;
  /** Fixture names, set on the columns of fixtureValueColumns. */
  fixtureNames?: string;
  /** The column that moves fixtures whose values differ together. */
  all?: boolean;
}

export interface FixtureTypeColorControls {
  red: AttributeControl;
  green: AttributeControl;
  blue: AttributeControl;
}

export interface FixtureTypePositionControls {
  pan: AttributeControl;
  tilt: AttributeControl;
  usesFixtureLimits: boolean;
}

const normalizedAttribute = (attribute: string) => attribute.toLowerCase();

export const fixtureControlForAttribute = (
  fixture: PatchedFixtureSummary,
  attribute: string,
) => {
  const normalized = normalizedAttribute(attribute);
  return fixture.controls.find((control) => normalizedAttribute(control.attribute) === normalized);
};

export const groupPickedFixturesByType = (
  fixtures: readonly PatchedFixtureSummary[],
  referenceCellFor: (fixture: PatchedFixtureSummary) => number = () => 1,
): FixtureTypeSelectionGroup[] => {
  const groups = new Map<string, FixtureTypeSelectionGroup>();
  for (const fixture of fixtures) {
    const key = fixtureTypeKey(fixture);
    const current = groups.get(key);
    if (current) {
      current.fixtures.push(fixture);
      continue;
    }
    groups.set(key, {
      key,
      label: fixtureTypeLabel(fixture),
      manufacturer: fixture.manufacturer,
      mode: fixture.mode_name,
      visualKind: fixtureVisualKind(fixture),
      fixtures: [fixture],
      referenceCell: referenceCellFor(fixture),
    });
  }
  return [...groups.values()].sort((left, right) =>
    left.label.localeCompare(right.label) ||
    left.manufacturer.localeCompare(right.manufacturer) ||
    left.key.localeCompare(right.key)
  );
};

/**
 * Controls shared by every fixture of the type. Category views show one set
 * of cell controls (Daslight folds a bar's pixels into one Red, Green and
 * Blue); the FADER view keeps every channel.
 */
export const commonFixtureTypeControls = (
  group: FixtureTypeSelectionGroup,
  foldCells = true,
): AttributeControl[] => {
  const reference = group.fixtures[0];
  if (!reference) {
    return [];
  }
  const controls = foldCells
    ? fixtureReferenceCellControls(reference, group.referenceCell ?? 1)
    : reference.controls;
  return controls.filter((control) =>
    group.fixtures.every((fixture) => Boolean(fixtureControlForAttribute(fixture, control.attribute)))
  );
};

export const fixtureTypeControlsForCategory = (
  group: FixtureTypeSelectionGroup,
  category: ControlCategory,
) => {
  const controls = commonFixtureTypeControls(group, category !== "fader");
  return category === "fader"
    ? controls
    : controls.filter((control) => controlCategoryForAttribute(control.attribute) === category);
};

/** "EP-01–07, BAR-02": runs of consecutive numbers behind one prefix. */
export const compactFixtureNames = (labels: readonly string[]) => {
  const runs: { prefix: string; first: string; last: string }[] = [];
  for (const label of labels) {
    const [, prefix, digits] = label.match(/^(.*?)(\d+)$/) ?? [label, label, ""];
    const run = runs[runs.length - 1];
    if (digits && run?.last && run.prefix === prefix && Number(digits) === Number(run.last) + 1) run.last = digits;
    else runs.push({ prefix, first: digits, last: digits });
  }
  return runs
    .map((run) => `${run.prefix}${run.first}${run.last === run.first ? "" : `–${run.last}`}`)
    .join(", ");
};

/** Types share a column only when every channel means the same on both. */
const columnShape = (controls: readonly AttributeControl[]) =>
  controls.map((control) => {
    const functions = control.functions ?? [];
    return [
      normalizedAttribute(control.attribute),
      ...(functions.length > 1 ? functions.map((fn) => `${fn.name}@${fn.dmx_from}-${fn.dmx_to}`) : []),
    ].join("/");
  }).join("|");

/**
 * The columns of one category: fixtures with the same channels and the same
 * values share one, whatever their type. Where values differ, a leading
 * column still moves every fixture with those channels together.
 */
export const fixtureValueColumns = (
  typeGroups: readonly FixtureTypeSelectionGroup[],
  category: ControlCategory,
  readout: (fixture: PatchedFixtureSummary, control: AttributeControl) => string,
): FixtureTypeSelectionGroup[] => {
  const shapes = new Map<string, { controls: AttributeControl[]; groups: FixtureTypeSelectionGroup[] }>();
  for (const group of typeGroups) {
    const controls = fixtureTypeControlsForCategory(group, category);
    if (controls.length === 0) continue;
    const key = columnShape(controls);
    const shape = shapes.get(key);
    if (shape) shape.groups.push(group);
    else shapes.set(key, { controls, groups: [group] });
  }
  return [...shapes.values()].flatMap(({ controls, groups }) => {
    const typeOf = new Map(groups.flatMap((group) => group.fixtures.map((fixture) => [fixture.id, group] as const)));
    const column = (key: string, fixtures: PatchedFixtureSummary[], all = false): FixtureTypeSelectionGroup => {
      const types = [...new Set(fixtures.map((fixture) => typeOf.get(fixture.id) ?? groups[0]))];
      return {
        ...types[0],
        key,
        label: types.length === 1
          ? types[0].label
          : [...new Set(types.map((type) => type.fixtures[0].profile_name))].join(" + "),
        fixtures,
        fixtureNames: compactFixtureNames(fixtures.map((fixture) => fixture.label)),
        all,
      };
    };
    const byValue = new Map<string, PatchedFixtureSummary[]>();
    for (const fixture of groups.flatMap((group) => group.fixtures)) {
      const value = controls
        .map((control) => readout(fixture, fixtureControlForAttribute(fixture, control.attribute) ?? control))
        .join("|");
      const same = byValue.get(value);
      if (same) same.push(fixture);
      else byValue.set(value, [fixture]);
    }
    // The keys do not hold values, so a column survives its own edits.
    const base = groups[0].key;
    const everyFixture = groups.flatMap((group) => group.fixtures);
    return byValue.size === 1
      ? [column(base, everyFixture)]
      : [
          column(base, everyFixture, true),
          ...[...byValue.values()].map((fixtures) => column(`${base}#${fixtures[0].id}`, fixtures)),
        ];
  });
};

const controlForCandidateNames = (
  controls: readonly AttributeControl[],
  names: readonly string[],
) => {
  const candidates = new Set(names.map(normalizedAttribute));
  return controls.find((control) => candidates.has(normalizedAttribute(control.attribute)));
};

export const fixtureTypeDimmerControl = (
  group: FixtureTypeSelectionGroup,
) => {
  const controls = fixtureTypeControlsForCategory(group, "dimmer");
  return controlForCandidateNames(controls, ["Dimmer", "Intensity", "MasterIntensity"]) ?? controls[0];
};

export const fixtureTypeColorControls = (
  group: FixtureTypeSelectionGroup,
): FixtureTypeColorControls | null => {
  const controls = fixtureTypeControlsForCategory(group, "color");
  const red = controlForCandidateNames(controls, colorCandidates.red);
  const green = controlForCandidateNames(controls, colorCandidates.green);
  const blue = controlForCandidateNames(controls, colorCandidates.blue);
  return red && green && blue ? { red, green, blue } : null;
};

const axisTokens = (control: AttributeControl) =>
  `${control.attribute} ${control.channel_name}`
    .toLowerCase()
    .split(/[^a-z0-9]+/)
    .filter(Boolean);

const controlForPositionAxis = (
  controls: readonly AttributeControl[],
  axis: "pan" | "tilt",
) => {
  const exact = controlForCandidateNames(controls, [axis]);
  if (exact) {
    return exact;
  }
  const coordinate = axis === "pan" ? "x" : "y";
  const orientation = axis === "pan" ? "horizontal" : "vertical";
  return controls.find((control) => {
    const tokens = axisTokens(control);
    return (
      tokens.includes(axis) ||
      tokens.includes(orientation) ||
      (
        tokens.includes(coordinate) &&
        tokens.some((token) => ["axis", "move", "movement", "position"].includes(token))
      )
    );
  });
};

export const fixtureTypePositionControls = (
  group: FixtureTypeSelectionGroup,
): FixtureTypePositionControls | null => {
  const controls = fixtureTypeControlsForCategory(group, "position");
  const pan = controlForPositionAxis(controls, "pan");
  const tilt = controlForPositionAxis(controls, "tilt");
  if (pan && tilt && pan !== tilt) {
    return {
      pan,
      tilt,
      usesFixtureLimits:
        normalizedAttribute(pan.attribute) === "pan" &&
        normalizedAttribute(tilt.attribute) === "tilt",
    };
  }
  if (controls.length < 2) {
    return null;
  }
  return {
    pan: controls[0],
    tilt: controls[1],
    usesFixtureLimits: false,
  };
};
