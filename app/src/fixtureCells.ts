import { fixtureControlCellRole, fixtureSegmentControlAttributes } from "./fixtureLiveColor";
import type { AttributeControl, PatchedFixtureSummary } from "./types";

/**
 * A fixture's separately addressable cells, as the Stage draws them (the
 * pixels of a bar, the blocks of a strobe). Cells are numbered from 1 in
 * live-segment order, which is also the order Daslight steps through them.
 */
export interface FixtureCellModel {
  /** 1 when the fixture has no separately addressable cells. */
  cellCount: number;
  /** Attributes that belong to exactly one cell, mapped to that cell. */
  cellOfAttribute: ReadonlyMap<string, number>;
  /** Cell-specific attributes of each cell (index cell - 1), in profile order. */
  cellAttributes: readonly (readonly string[])[];
}

/** One picked cell; cell is null when the whole fixture is picked. */
export interface FixturePickUnit {
  fixtureId: number;
  cell: number | null;
}

const singleCellModel: FixtureCellModel = {
  cellCount: 1,
  cellOfAttribute: new Map(),
  cellAttributes: [],
};

const modelCache = new WeakMap<PatchedFixtureSummary, FixtureCellModel>();

export const fixtureCellModel = (fixture: PatchedFixtureSummary): FixtureCellModel => {
  const cached = modelCache.get(fixture);
  if (cached) return cached;
  const groups = fixtureSegmentControlAttributes(fixture);
  let model = singleCellModel;
  if (groups.length > 1) {
    const occurrences = new Map<string, number>();
    for (const group of groups) {
      for (const attribute of new Set(group)) {
        occurrences.set(attribute, (occurrences.get(attribute) ?? 0) + 1);
      }
    }
    const candidates = new Map<string, number>();
    groups.forEach((group, index) => {
      for (const attribute of group) {
        if (occurrences.get(attribute) === 1) candidates.set(attribute, index + 1);
      }
    });
    // A control is per cell only when its role repeats across cells (Red 1
    // ... Red 8). Daslight-style names number channels, not cells, so a lone
    // "Dimmer1" or "Strobe2" is a shared control despite its digit.
    const cellsByRole = new Map<string, Set<number>>();
    const roleOf = new Map<string, string>();
    for (const [attribute, cell] of candidates) {
      const control = fixture.controls.find((entry) => entry.attribute === attribute);
      if (!control) continue;
      const role = fixtureControlCellRole(control);
      roleOf.set(attribute, role);
      const cells = cellsByRole.get(role) ?? new Set<number>();
      cells.add(cell);
      cellsByRole.set(role, cells);
    }
    const cellOfAttribute = new Map<string, number>();
    for (const [attribute, cell] of candidates) {
      const role = roleOf.get(attribute);
      if (role !== undefined && (cellsByRole.get(role)?.size ?? 0) > 1) cellOfAttribute.set(attribute, cell);
    }
    const profileOrder = fixture.controls.map((control) => control.attribute);
    const cellAttributes = groups.map((_, index) =>
      profileOrder.filter((attribute) => cellOfAttribute.get(attribute) === index + 1));
    model = { cellCount: groups.length, cellOfAttribute, cellAttributes };
  }
  modelCache.set(fixture, model);
  return model;
};

export const fixtureCellCount = (fixture: PatchedFixtureSummary) =>
  fixtureCellModel(fixture).cellCount;

const controlByAttribute = (fixture: PatchedFixtureSummary, attribute: string) =>
  fixture.controls.find((control) => control.attribute === attribute);

/**
 * The attributes one LIVE EDIT write lands on. A cell-specific attribute is
 * written to the matching control of every picked cell (all cells when the
 * whole fixture is picked), so one "Red" fader colours exactly the picked
 * cells. Shared controls such as pan, tilt or a master dimmer stay as they are.
 */
export const expandCellAttribute = (
  fixture: PatchedFixtureSummary,
  attribute: string,
  cells: readonly number[] | null,
): string[] => {
  const model = fixtureCellModel(fixture);
  const sourceCell = model.cellOfAttribute.get(attribute);
  if (model.cellCount < 2 || sourceCell === undefined) return [attribute];
  const sourceControl = controlByAttribute(fixture, attribute);
  if (!sourceControl) return [attribute];
  const role = fixtureControlCellRole(sourceControl);
  const sourceAttributes = model.cellAttributes[sourceCell - 1] ?? [];
  const sourcePosition = sourceAttributes.indexOf(attribute);
  const targetCells = cells ?? Array.from({ length: model.cellCount }, (_, index) => index + 1);
  const targets: string[] = [];
  for (const cell of targetCells) {
    const candidates = model.cellAttributes[cell - 1];
    if (!candidates) continue;
    const sameRole = candidates.filter((candidate) => {
      const control = controlByAttribute(fixture, candidate);
      return control ? fixtureControlCellRole(control) === role : false;
    });
    const target = sameRole.length === 1 ? sameRole[0] : candidates[sourcePosition];
    if (target && !targets.includes(target)) targets.push(target);
  }
  return targets.length > 0 ? targets : [attribute];
};

/**
 * The controls LIVE EDIT shows for a fixture: shared controls plus the
 * controls of one reference cell, so a bar shows one Red, Green and Blue
 * rather than a fader per pixel.
 */
export const fixtureReferenceCellControls = (
  fixture: PatchedFixtureSummary,
  referenceCell: number,
): AttributeControl[] => {
  const model = fixtureCellModel(fixture);
  if (model.cellCount < 2) return fixture.controls;
  return fixture.controls.filter((control) => {
    const cell = model.cellOfAttribute.get(control.attribute);
    return cell === undefined || cell === referenceCell;
  });
};

/** Pick units in pick order: whole fixtures, or their picked cells. */
export const fixturePickUnits = (
  fixtureIds: readonly number[],
  cellPicks: readonly { fixtureId: number; cell: number }[],
): FixturePickUnit[] => {
  const refined = new Set(cellPicks.map((pick) => pick.fixtureId));
  const units: FixturePickUnit[] = [];
  const emitted = new Set<number>();
  for (const fixtureId of fixtureIds) {
    if (!refined.has(fixtureId)) {
      units.push({ fixtureId, cell: null });
      continue;
    }
    if (emitted.has(fixtureId)) continue;
    emitted.add(fixtureId);
    for (const pick of cellPicks) {
      if (pick.fixtureId === fixtureId) units.push({ fixtureId, cell: pick.cell });
    }
  }
  return units;
};

const pickUnitKey = (unit: FixturePickUnit) => `${unit.fixtureId}:${unit.cell ?? "all"}`;

/** Spreads whole multi-cell fixtures into their cells, keeping pick order. */
export const expandPickUnitsToCells = (
  units: readonly FixturePickUnit[],
  cellCountOf: (fixtureId: number) => number,
): FixturePickUnit[] => {
  const seen = new Set<string>();
  const expanded: FixturePickUnit[] = [];
  for (const unit of units) {
    const count = cellCountOf(unit.fixtureId);
    const cells = count > 1
      ? (unit.cell === null ? Array.from({ length: count }, (_, index) => index + 1) : [unit.cell])
      : [null];
    for (const cell of cells) {
      const next = { fixtureId: unit.fixtureId, cell };
      const key = pickUnitKey(next);
      if (seen.has(key)) continue;
      seen.add(key);
      expanded.push(next);
    }
  }
  return expanded;
};

/**
 * Turns a cell-level pick back into fixture ids plus cell refinements; a
 * fixture whose every cell is picked becomes a whole-fixture pick.
 */
export const collapsePickUnits = (
  units: readonly FixturePickUnit[],
  cellCountOf: (fixtureId: number) => number,
) => {
  const fixtureIds: number[] = [];
  const cellsByFixture = new Map<number, number[]>();
  for (const unit of units) {
    if (!fixtureIds.includes(unit.fixtureId)) fixtureIds.push(unit.fixtureId);
    if (unit.cell === null) continue;
    const cells = cellsByFixture.get(unit.fixtureId) ?? [];
    if (!cells.includes(unit.cell)) cells.push(unit.cell);
    cellsByFixture.set(unit.fixtureId, cells);
  }
  const cellPicks: { fixtureId: number; cell: number }[] = [];
  for (const unit of units) {
    if (unit.cell === null) continue;
    const cells = cellsByFixture.get(unit.fixtureId) ?? [];
    if (cells.length >= cellCountOf(unit.fixtureId)) continue;
    if (cellPicks.some((pick) => pick.fixtureId === unit.fixtureId && pick.cell === unit.cell)) continue;
    cellPicks.push({ fixtureId: unit.fixtureId, cell: unit.cell });
  }
  return { fixtureIds, cellPicks };
};

/** Every unit of the universe that is not picked, in universe order. */
export const invertPickUnits = (
  universe: readonly FixturePickUnit[],
  picked: readonly FixturePickUnit[],
) => {
  const pickedKeys = new Set(picked.map(pickUnitKey));
  return universe.filter((unit) => !pickedKeys.has(pickUnitKey(unit)));
};

/** Keeps the 1st, (step+1)th, ... unit of the pick (Daslight ½ ⅓ ¼). */
export const keepEveryPickUnit = (picked: readonly FixturePickUnit[], step: number) =>
  picked.filter((_, index) => index % step === 0);

/**
 * Moves each picked unit to the previous (-1) or next (+1) unit of the
 * universe, wrapping at the ends, as Daslight's ↓ and ↑ step a pick through
 * every cell in patch order.
 */
export const stepPickUnits = (
  universe: readonly FixturePickUnit[],
  picked: readonly FixturePickUnit[],
  direction: -1 | 1,
) => {
  if (universe.length === 0) return [];
  const indexByKey = new Map(universe.map((unit, index) => [pickUnitKey(unit), index]));
  const seen = new Set<string>();
  const stepped: FixturePickUnit[] = [];
  for (const unit of picked) {
    const index = indexByKey.get(pickUnitKey(unit));
    if (index === undefined) continue;
    const next = universe[(index + direction + universe.length) % universe.length];
    const key = pickUnitKey(next);
    if (seen.has(key)) continue;
    seen.add(key);
    stepped.push(next);
  }
  return stepped;
};
