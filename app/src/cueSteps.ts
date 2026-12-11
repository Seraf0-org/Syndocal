import type { CueFixtureTarget, CueStepSummary } from "./types";

const cloneTargets = (targets: CueFixtureTarget[]): CueFixtureTarget[] => targets.map((target) => ({
  fixture_id: target.fixture_id,
  values: target.values.map((value) => ({ ...value })),
}));

const beatTiming = (step: CueStepSummary) => ({
  ...(step.fade_beats == null ? {} : { fade_beats: step.fade_beats }),
  ...(step.hold_beats == null ? {} : { hold_beats: step.hold_beats }),
});

export const cloneCueSteps = (steps: CueStepSummary[] | null | undefined): CueStepSummary[] =>
  (steps ?? []).map((step) => ({
    values: cloneTargets(step.values),
    fade_ms: step.fade_ms,
    hold_ms: step.hold_ms,
    ...beatTiming(step),
  }));

/** A sequence is beat-timed when any step carries beat timing. */
export const cueStepsUseBeats = (steps: CueStepSummary[] | null | undefined) =>
  (steps ?? []).some((step) => step.fade_beats != null || step.hold_beats != null);

export const msToStepBeats = (ms: number, bpm: number) =>
  Math.round((Math.max(0, ms) * bpm / 60_000) * 1_000) / 1_000;

export const stepBeatsToMs = (beats: number, bpm: number) =>
  Math.max(0, Math.round(beats * 60_000 / bpm));

export const sanitizeCueStepBeats = (value: number) =>
  Math.min(1024, Math.max(0, Number.isFinite(value) ? Math.round(value * 1_000) / 1_000 : 0));

/** Switch every step to beat timing (or back to ms), keeping the current lengths. */
export const setCueStepsBeatTiming = (
  steps: CueStepSummary[],
  beats: boolean,
  bpm: number,
): CueStepSummary[] =>
  cloneCueSteps(steps).map((step) => {
    if (!beats) {
      const { fade_beats: _fade, hold_beats: _hold, ...msStep } = step;
      return msStep;
    }
    const fade_beats = step.fade_beats ?? msToStepBeats(step.fade_ms, bpm);
    const hold_beats = step.hold_beats ?? msToStepBeats(step.hold_ms, bpm);
    return {
      ...step,
      fade_beats,
      hold_beats,
      fade_ms: stepBeatsToMs(fade_beats, bpm),
      hold_ms: stepBeatsToMs(hold_beats, bpm),
    };
  });

/** Exact beat length of a fully beat-timed sequence, else null. */
export const cueStepsBeatTotal = (steps: CueStepSummary[] | null | undefined) => {
  const list = steps ?? [];
  if (list.length === 0 || list.some((step) => step.fade_beats == null || step.hold_beats == null)) {
    return null;
  }
  const total = list.reduce((sum, step) => sum + (step.fade_beats ?? 0) + (step.hold_beats ?? 0), 0);
  return total >= 0.25 && total <= 1024 ? Math.round(total * 1_000) / 1_000 : null;
};

export const cueStepsTotalDurationMs = (steps: CueStepSummary[] | null | undefined) =>
  (steps ?? []).reduce(
    (total, step) => total + Math.max(0, step.fade_ms) + Math.max(0, step.hold_ms),
    0,
  );

export const cueStepsAuthoredBeats = (
  steps: CueStepSummary[] | null | undefined,
  bpm: number,
) => {
  const totalMs = cueStepsTotalDurationMs(steps);
  if (totalMs <= 0 || !Number.isFinite(bpm) || bpm <= 0) return null;
  const beats = totalMs * bpm / 60_000;
  if (!Number.isFinite(beats) || beats < 0.25 || beats > 1024) return null;
  return Math.round(beats * 1_000) / 1_000;
};

export const appendCueStep = (
  steps: CueStepSummary[],
  cueTargets: CueFixtureTarget[],
  cueFadeMs: number,
) => {
  const last = steps.at(-1);
  const sourceValues = last?.values ?? cueTargets;
  return [
    ...cloneCueSteps(steps),
    {
      values: cloneTargets(sourceValues),
      fade_ms: last && cueStepsUseBeats(steps) ? last.fade_ms : Math.max(0, Math.round(cueFadeMs)),
      hold_ms: last && cueStepsUseBeats(steps) ? last.hold_ms : 0,
      // A beat-timed sequence keeps new steps on the beat (copying the last step).
      ...(last && cueStepsUseBeats(steps) ? beatTiming(last) : {}),
    },
  ];
};

export const duplicateCueStep = (steps: CueStepSummary[], index: number) => {
  const source = steps[index];
  if (!source) return cloneCueSteps(steps);
  const next = cloneCueSteps(steps);
  next.splice(index + 1, 0, cloneCueSteps([source])[0]);
  return next;
};

export const moveCueStep = (steps: CueStepSummary[], index: number, delta: -1 | 1) => {
  const target = index + delta;
  const next = cloneCueSteps(steps);
  if (!next[index] || !next[target]) return next;
  [next[index], next[target]] = [next[target], next[index]];
  return next;
};

export const sanitizeCueStepDuration = (value: number) =>
  Math.max(0, Math.round(Number.isFinite(value) ? value : 0));
