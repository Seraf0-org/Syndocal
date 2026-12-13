import {
  evaluateLfoShape,
  evaluateDaslightCurveSource,
  moveFanoutPreviewState,
  sampleColorStops,
  sampleMovePath,
  transformMovePreview,
  movePointToPreview,
} from "./effectVisualization";
import { groupMatches } from "./cueEffectRecall";
import { controlColorRole, controlIsDimmer } from "./fixtureLiveColor";
import { chaserDefaultLevel, chaserDefaultSeed, chaserStepsFromTargets } from "./chaserDraft";
import { defaultMovePathPoints } from "./moveEffect";
import { hasSinglePanTiltPair, movementAxis } from "./movementAxis";
import type {
  CueSummary,
  EffectParamsSnapshot,
  PatchedFixtureSummary,
} from "./types";

export const quickSceneFxFamilies = ["COLOR FX", "CHASER FX", "VALUE FX", "MOVE FX"] as const;
export type QuickSceneFxFamily = (typeof quickSceneFxFamilies)[number];

const normalizedAttribute = (attribute: string) =>
  attribute.toLowerCase().replace(/[^a-z0-9]/g, "");

const paramsFixtureIds = (params: EffectParamsSnapshot | null | undefined) => {
  if (!params) return [];
  if ("Chaser" in params) {
    return params.Chaser.steps.flatMap((step) => step.fixture_ids);
  }
  const request = Object.values(params)[0];
  return "fixture_ids" in request ? request.fixture_ids : [];
};

const paramsTargetGroupIds = (params: EffectParamsSnapshot | null | undefined) => {
  if (!params) return [];
  if ("Chaser" in params) {
    return params.Chaser.steps.flatMap((step) => step.target_group_ids);
  }
  const request = Object.values(params)[0];
  return "target_group_ids" in request ? request.target_group_ids : [];
};

export const sceneFxTargetFixtures = (
  cue: CueSummary,
  fixtures: PatchedFixtureSummary[],
) => {
  const fixtureIds = new Set(cue.targets.map((target) => target.fixture_id));
  const groupIds = new Set<string>();
  if (cue.group_id?.trim()) groupIds.add(cue.group_id.trim());
  for (const target of cue.effect_targets) {
    for (const fixtureId of paramsFixtureIds(target.params)) fixtureIds.add(fixtureId);
    for (const groupId of paramsTargetGroupIds(target.params)) groupIds.add(groupId);
  }
  for (const fixture of fixtures) {
    if (fixture.group_ids.some((groupId) => groupIds.has(groupId))) fixtureIds.add(fixture.id);
  }
  return fixtures.filter((fixture) => fixtureIds.has(fixture.id));
};

const pairedPanTilt = (fixture: PatchedFixtureSummary) => hasSinglePanTiltPair(fixture.controls);

export const sceneMoveFxAvailable = (
  cue: CueSummary,
  fixtures: PatchedFixtureSummary[],
) => sceneFxTargetFixtures(cue, fixtures).some(pairedPanTilt);

const sceneScalarAttribute = (fixtures: PatchedFixtureSummary[]) => {
  for (const fixture of fixtures) {
    const dimmer = fixture.controls.find((control) => {
      const attribute = normalizedAttribute(control.attribute);
      return attribute === "dimmer" || attribute === "intensity" || attribute === "masterintensity";
    });
    if (dimmer) return dimmer.attribute;
  }
  return fixtures[0]?.controls[0]?.attribute ?? "";
};

const rainbowStops = [
  [65_535, 0, 0],
  [0, 65_535, 0],
  [0, 0, 65_535],
].map(([red, green, blue], index, stops) => ({
  position: index / (stops.length - 1),
  color: { red, green, blue },
}));

/** One picked stage cell: 1-based cell, or null for a single-cell fixture. */
export interface SceneFxCellTarget {
  fixtureId: number;
  cell: number | null;
}

/**
 * Daslight lists an FX's target cells as BEAMS in pick order. A COLOR FX made
 * while cells are picked runs over exactly those cells.
 */
export const sceneFxColorBeamTargets = (cells: readonly SceneFxCellTarget[]) =>
  cells.map((target, index) => ({
    fixture_id: target.fixtureId,
    beam_index: Math.max(0, (target.cell ?? 1) - 1),
    selection_index: index,
  }));

/**
 * The fixture's generic Dimmer feature. On a segmented RGB/RGBA fixture the
 * engine treats a beam-targeted generic Dimmer as virtual per-cell intensity
 * (it scales only that cell's colour), the way Daslight does.
 */
const genericDimmerAttribute = (fixture: PatchedFixtureSummary) =>
  [
    ...fixture.controls.map((control) => control.attribute),
    ...fixture.attribute_values.map((entry) => entry.attribute),
  ].find((attribute) => normalizedAttribute(attribute) === "dimmer") ?? null;

/** Picked cells as value-domain beam targets, keeping only fixtures with a Dimmer. */
const sceneFxDimmerBeamTargets = (
  cells: readonly SceneFxCellTarget[],
  fixtures: PatchedFixtureSummary[],
) => {
  const dimmerById = new Map(fixtures.map((fixture) => [fixture.id, genericDimmerAttribute(fixture)]));
  return cells
    .filter((target) => dimmerById.get(target.fixtureId))
    .map((target, index) => ({
      fixture_id: target.fixtureId,
      beam_index: Math.max(0, (target.cell ?? 1) - 1),
      selection_index: index,
      feature_attribute: dimmerById.get(target.fixtureId) as string,
    }));
};

export const defaultSceneFxParams = (
  family: QuickSceneFxFamily,
  cue: CueSummary,
  fixtures: PatchedFixtureSummary[],
  pickedCells: readonly SceneFxCellTarget[] = [],
): EffectParamsSnapshot | null => {
  const pickedTargets = pickedCells.filter((target) =>
    fixtures.some((fixture) => fixture.id === target.fixtureId));
  // COLOR runs over any picked cell; CHASER and VALUE need a Dimmer feature
  // to modulate per cell. MOVE folds picked cells to their fixtures because
  // a cell has no Pan/Tilt of its own.
  const dimmerBeams = family === "CHASER FX" || family === "VALUE FX"
    ? sceneFxDimmerBeamTargets(pickedTargets, fixtures)
    : [];
  const cellTargets = family === "COLOR FX" || family === "MOVE FX"
    ? pickedTargets
    : pickedTargets.filter((target) =>
      dimmerBeams.some((beam) => beam.fixture_id === target.fixtureId));
  const targets = cellTargets.length > 0
    ? fixtures.filter((fixture) => cellTargets.some((target) => target.fixtureId === fixture.id))
    : sceneFxTargetFixtures(cue, fixtures);
  const fixtureIds = cellTargets.length > 0
    ? [...new Set(cellTargets.map((target) => target.fixtureId))]
    : targets.map((fixture) => fixture.id);
  if (fixtureIds.length === 0) return null;
  const attribute = dimmerBeams[0]?.feature_attribute ?? sceneScalarAttribute(targets);
  if (!attribute && family !== "COLOR FX" && family !== "MOVE FX") return null;
  if (family === "COLOR FX") {
    return {
      Color: {
        label: "Rainbow",
        fixture_ids: fixtureIds,
        target_group_ids: [],
        stops: rainbowStops,
        algorithm: "Cycle",
        interpolation: "Rgb",
        period_ms: 2_000,
        clock_sync: null,
        phase: 0,
        fixture_spread: fixtureIds.length > 1 ? 1 : 0,
        blend_mode: "Override",
        spatial_pattern: {
          parameter_model_version: 1,
          recipe: {
            ColorRainbow: {
              grayscale: false,
              vertical_symmetry: false,
              color_width: 0,
              angle_degrees: 0,
              gradient: 100,
            },
          },
          beam_targets: sceneFxColorBeamTargets(cellTargets),
        },
      },
    };
  }
  if (family === "CHASER FX") {
    return {
      Chaser: {
        label: "Dimmer Chaser",
        steps: dimmerBeams.length > 0
          ? [
            ...dimmerBeams.map((beam) => ({
              fixture_ids: [],
              target_group_ids: [],
              beam_targets: [beam],
              level: chaserDefaultLevel,
            })),
            ...(dimmerBeams.length === 1
              ? [{ fixture_ids: [], target_group_ids: [], level: 0 }]
              : []),
          ]
          : chaserStepsFromTargets(fixtureIds, [], true),
        features: [{ attribute, low: 0, high: 65_535 }],
        step_duration_ms: 250,
        clock_sync: null,
        direction: "Forward",
        wings: 1,
        active_step_count: 1,
        duty_cycle: 1,
        overlap: 0,
        phase: 0,
        fixture_spread: fixtureIds.length > 1 || dimmerBeams.length > 1 ? 1 : 0,
        random_seed: chaserDefaultSeed,
        blend_mode: "Override",
      },
    };
  }
  if (family === "VALUE FX") {
    return {
      Value: {
        label: "Dimmer Rainbow",
        fixture_ids: fixtureIds,
        target_group_ids: [],
        attribute,
        features: [{ attribute, low: 0, high: 65_535 }],
        points: [
          { position: 0, value: 0 },
          { position: 0.5, value: 1 },
          { position: 1, value: 0 },
        ],
        spatial_pattern: {
          parameter_model_version: 1,
          recipe: {
            ColorRainbow: {
              grayscale: false,
              vertical_symmetry: false,
              color_width: 0,
              angle_degrees: 0,
              gradient: 100,
            },
          },
          beam_targets: dimmerBeams,
        },
        interpolation: "Line",
        mode: "Absolute",
        direction: "Forward",
        period_ms: 1_000,
        clock_sync: null,
        low: 0,
        high: 65_535,
        phase: 0,
        fixture_spread: 0,
        blend_mode: "Override",
      },
    };
  }
  const moveFixtureIds = targets.filter(pairedPanTilt).map((fixture) => fixture.id);
  if (moveFixtureIds.length === 0) return null;
  return {
    Move: {
      label: "Pan/Tilt Circle",
      fixture_ids: moveFixtureIds,
      target_group_ids: [],
      points: defaultMovePathPoints(),
      closed: true,
      interpolation: "Circle",
      coordinate_mode: "Absolute",
      center_x: 0.5,
      center_y: 0.5,
      size_x: 1,
      size_y: 1,
      rotation_degrees: 0,
      period_ms: 2_000,
      clock_sync: null,
      direction: "Forward",
      phase: 0,
      fixture_spread: moveFixtureIds.length > 1 ? 1 : 0,
      symmetry: false,
      blend_mode: "Override",
    },
  };
};

const setFixtureAttributes = (
  fixture: PatchedFixtureSummary,
  values: Record<string, number>,
) => ({
  ...fixture,
  attribute_values: fixture.controls.map((control) => ({
    attribute: control.attribute,
    value: Math.round(Math.max(0, Math.min(65_535,
      values[control.attribute]
      ?? fixture.attribute_values.find((entry) => entry.attribute === control.attribute)?.value
      ?? control.default_value,
    ))),
  })),
});

const cycleProgress = (elapsedMs: number, periodMs: number, phase = 0) =>
  ((elapsedMs / Math.max(10, periodMs) + phase) % 1 + 1) % 1;

interface EffectTargets {
  fixture_ids: number[];
  target_group_ids: string[];
  beam_targets?: { fixture_id: number }[];
  spatial_pattern?: { beam_targets?: { fixture_id: number }[] } | null;
}

/** What every FX request may say about the channels it drives. */
interface EffectTargetRequest extends EffectTargets {
  steps?: EffectTargets[];
  attribute?: string;
  features?: { attribute: string }[];
  cells?: { fixture_id: number; feature_attribute?: string | null }[];
}

/** The fixtures a request names one by one, then the members of its groups. */
const requestFixtureIds = (
  request: EffectTargets,
  fixtures: PatchedFixtureSummary[],
) => [...new Set([
  ...request.fixture_ids,
  ...(request.spatial_pattern?.beam_targets ?? []).map((target) => target.fixture_id),
  ...fixtures
    .filter((fixture) => fixture.group_ids.some((id) =>
      request.target_group_ids.some((requested) => groupMatches(id, requested))))
    .map((fixture) => fixture.id),
])];

export const previewSceneFxFixtures = (
  fixtures: PatchedFixtureSummary[],
  params: EffectParamsSnapshot,
  elapsedMs: number,
) => {
  if ("Lfo" in params) {
    const request = params.Lfo;
    // Custom CURVE phases ordered beam targets. This fixture-only preview has
    // neither beam identity nor its authored order, so it must not render an
    // approximate overlay.
    if (request.daslight_custom_curve) return fixtures;
    const targetIds = new Set(requestFixtureIds(request, fixtures));
    const progress = cycleProgress(elapsedMs, request.period_ms);
    const source = request.daslight_curve;
    const amount = source
      ? evaluateDaslightCurveSource(
          request.shape,
          source,
          request.phase,
          progress,
          request.period_ms,
        )
      : evaluateLfoShape(request.shape, progress + request.phase);
    const value = source ? amount * 65_535 : request.low + (request.high - request.low) * amount;
    return fixtures.map((fixture) => targetIds.has(fixture.id)
      ? setFixtureAttributes(fixture, { [request.attribute]: value })
      : fixture);
  }
  if ("Color" in params) {
    const request = params.Color;
    const targetIds = requestFixtureIds(request, fixtures);
    const indexById = new Map(targetIds.map((fixtureId, index) => [fixtureId, index]));
    return fixtures.map((fixture) => {
      const index = indexById.get(fixture.id);
      if (index === undefined) return fixture;
      const spread = targetIds.length > 1
        ? (index / (targetIds.length - 1)) * request.fixture_spread
        : 0;
      const color = sampleColorStops(
        request.stops,
        request.interpolation,
        cycleProgress(elapsedMs, request.period_ms, request.phase + spread),
      );
      if (!color) return fixture;
      const values: Record<string, number> = {};
      for (const control of fixture.controls) {
        const role = controlColorRole(control);
        if (role === "red" || role === "green" || role === "blue") values[control.attribute] = color[role];
        // The engine owns the other emitters too: off, or (White) taken out of
        // the RGB mix, which looks the same here.
        else if (role) values[control.attribute] = 0;
      }
      return setFixtureAttributes(fixture, values);
    });
  }
  if ("Chaser" in params) {
    const request = params.Chaser;
    const stepIndex = Math.floor(elapsedMs / Math.max(10, request.step_duration_ms))
      % Math.max(1, request.steps.length);
    const activeFixtureIds = new Set(request.steps[stepIndex] ? requestFixtureIds(request.steps[stepIndex], fixtures) : []);
    const targetFixtureIds = new Set(request.steps.flatMap((step) => requestFixtureIds(step, fixtures)));
    return fixtures.map((fixture) => {
      if (!targetFixtureIds.has(fixture.id)) return fixture;
      const values = Object.fromEntries(request.features.map((feature) => [
        feature.attribute,
        activeFixtureIds.has(fixture.id) ? feature.high : feature.low,
      ]));
      return setFixtureAttributes(fixture, values);
    });
  }
  if ("Move" in params) {
    const request = params.Move;
    const sampled = transformMovePreview(
      sampleMovePath(request.points.map(movePointToPreview), request.interpolation, request.closed),
      request,
    );
    if (sampled.length === 0) return fixtures;
    // This preview model stores one value per fixture attribute and cannot
    // represent multiple beam-local Pan/Tilt bindings without collapsing
    // identity. Keep explicit-beam source bodies dormant here, as the engine
    // does when their exact bindings are unavailable.
    if (request.beam_targets?.length) return fixtures;
    const targetIds = requestFixtureIds(request, fixtures);
    const rankByFixtureId = new Map(targetIds.map((fixtureId, index) => [fixtureId, index]));
    const selectionCount = Math.max(1, targetIds.length);
    const anchorX = request.coordinate_mode === "Relative" ? 50 : request.center_x * 100;
    return fixtures.map((fixture) => {
      const selectionRank = rankByFixtureId.get(fixture.id);
      if (selectionRank === undefined) return fixture;
      const fanout = moveFanoutPreviewState(request, elapsedMs, selectionRank, selectionCount);
      const sampleIntervals = Math.max(1, sampled.length - 1);
      const scaledSample = Math.max(0, Math.min(sampleIntervals, fanout.progress * sampleIntervals));
      const lowerIndex = Math.floor(scaledSample);
      const upperIndex = Math.min(sampled.length - 1, lowerIndex + 1);
      const first = sampled[lowerIndex];
      const second = sampled[upperIndex];
      if (!first || !second) return fixture;
      const fraction = scaledSample - lowerIndex;
      const sourcePoint = {
        x: first.x + (second.x - first.x) * fraction,
        y: first.y + (second.y - first.y) * fraction,
      };
      const point = fanout.mirrorPan
        ? { ...sourcePoint, x: Math.max(0, Math.min(100, anchorX * 2 - sourcePoint.x)) }
        : sourcePoint;
      const values: Record<string, number> = {};
      for (const control of fixture.controls) {
        const axis = movementAxis(control.attribute);
        if (axis === "tilt") values[control.attribute] = (1 - point.y / 100) * 65_535;
        else if (axis === "pan") values[control.attribute] = (point.x / 100) * 65_535;
      }
      return setFixtureAttributes(fixture, values);
    });
  }
  return fixtures;
};

/** Whether the stage preview can draw this FX; the others leave it as stored. */
export const sceneFxHasPreview = (params: EffectParamsSnapshot) =>
  "Color" in params
  || "Chaser" in params
  || ("Lfo" in params && !params.Lfo.daslight_custom_curve)
  || ("Move" in params && !params.Move.beam_targets?.length);

/** `fixture:attribute` keys the FX set while they run. */
export const sceneFxWrittenKeys = (
  fixtures: PatchedFixtureSummary[],
  effects: readonly EffectParamsSnapshot[],
) => {
  const keys = new Set<string>();
  for (const params of effects) {
    const request = Object.values(params)[0] as EffectTargetRequest;
    const ids = new Set((request.steps ?? [request]).flatMap((step) => [
      ...requestFixtureIds(step, fixtures),
      ...(step.beam_targets ?? []).map((target) => target.fixture_id),
      ...(request.cells ?? []).map((cell) => cell.fixture_id),
    ]));
    const named = [
      request.attribute,
      ...(request.features ?? []).map((feature) => feature.attribute),
      ...(request.cells ?? []).map((cell) => cell.feature_attribute),
    ].flatMap((attribute) => attribute ? [normalizedAttribute(attribute)] : []);
    const writes = (control: PatchedFixtureSummary["controls"][number]) =>
      "Move" in params ? movementAxis(control.attribute) !== null
        : named.length > 0 ? named.includes(normalizedAttribute(control.attribute))
          : controlColorRole(control) !== null;
    for (const fixture of fixtures) {
      if (!ids.has(fixture.id)) continue;
      for (const control of fixture.controls) {
        if (writes(control)) keys.add(`${fixture.id}:${control.attribute}`);
      }
    }
  }
  return keys;
};

/**
 * A scene holding only an FX is played over another scene. Alone its fixtures
 * are dark, so the preview lights those the FX drives: a dimmer, or a colour,
 * that neither the scene holds nor the FX sets counts as full.
 */
export const lightFxOnlyFixtures = (
  fixtures: PatchedFixtureSummary[],
  storedKeys: ReadonlySet<string>,
  fxKeys: ReadonlySet<string>,
) => fixtures.map((fixture) => {
  const held = (keys: ReadonlySet<string>, control: { attribute: string }) => keys.has(`${fixture.id}:${control.attribute}`);
  if (!fixture.controls.some((control) => held(fxKeys, control))) return fixture;
  const primaries = fixture.controls.filter((control) =>
    ["red", "green", "blue"].includes(controlColorRole(control) ?? ""));
  const full = [
    ...fixture.controls.filter((control) => controlIsDimmer(control) && !held(storedKeys, control)),
    ...(primaries.some((control) => held(storedKeys, control) || held(fxKeys, control)) ? [] : primaries),
  ];
  return full.length === 0
    ? fixture
    : setFixtureAttributes(fixture, Object.fromEntries(full.map((control) => [control.attribute, 65_535])));
});
