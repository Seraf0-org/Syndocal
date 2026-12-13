import { createEffect, createMemo, createSignal, onCleanup, untrack } from "solid-js";
import type { EffectParamsSnapshot, PatchedFixtureSummary } from "./types";

export interface SceneFxPreviewSource {
  effects: readonly EffectParamsSnapshot[];
  /** The fixtures as they stand under the FX. */
  fixtures: PatchedFixtureSummary[];
  bpm: number;
  startedAt: number;
}

export interface SceneFxPreviewValue {
  fixture_id: number;
  attribute: string;
  value: number;
}

export interface SceneFxPreviewRequest {
  effects?: readonly EffectParamsSnapshot[];
  values?: SceneFxPreviewValue[];
  bpm: number;
  elapsed_ms: number;
}

/** Puts the sampled channels over the fixtures; the others keep their value. */
export const applySceneFxSample = (
  fixtures: PatchedFixtureSummary[],
  sample: readonly SceneFxPreviewValue[],
) => {
  const byFixture = new Map<number, Map<string, { attribute: string; value: number }>>();
  for (const { fixture_id, attribute, value } of sample) {
    if (!byFixture.has(fixture_id)) byFixture.set(fixture_id, new Map());
    byFixture.get(fixture_id)?.set(attribute, { attribute, value });
  }
  return fixtures.map((fixture) => {
    const sampledValues = byFixture.get(fixture.id);
    if (!sampledValues) return fixture;
    const next = new Map(sampledValues);
    const kept = fixture.attribute_values.map((entry) => {
      const sampled = next.get(entry.attribute);
      next.delete(entry.attribute);
      return sampled ?? entry;
    });
    return { ...fixture, attribute_values: [...kept, ...next.values()] };
  });
};

// What the compiled FX depend on besides the FX themselves.
const patchKey = (fixtures: PatchedFixtureSummary[]) => JSON.stringify(fixtures.map((fixture) => [
  fixture.id, fixture.profile_name, fixture.mode_name, fixture.controls.length, fixture.group_ids, fixture.position,
]));

/**
 * Asks the engine's own FX code what the FX give right now, one request at a
 * time. `sample` is null until the first answer. `failed` says the engine
 * could not answer, so the caller can draw its own approximation.
 */
export const createSceneFxEnginePreview = (options: {
  source: () => SceneFxPreviewSource | null;
  request: (request: SceneFxPreviewRequest) => Promise<SceneFxPreviewValue[]>;
}) => {
  const [sample, setSample] = createSignal<SceneFxPreviewValue[] | null>(null);
  const [failed, setFailed] = createSignal(false);
  const running = createMemo(() => options.source() !== null);
  createEffect(() => {
    setSample(null);
    setFailed(false);
    if (!running()) return;
    let closed = false;
    let frameId = 0;
    let sentEffects = "";
    let lastEffects: SceneFxPreviewSource["effects"] | null = null;
    let sentFixtures: PatchedFixtureSummary[] | null = null;
    const step = async () => {
      const source = untrack(options.source);
      if (closed || !source) return;
      const effects = source.effects === lastEffects && source.fixtures === sentFixtures
        ? sentEffects
        : JSON.stringify(source.effects) + patchKey(source.fixtures);
      try {
        const answer = await options.request({
          ...(effects !== sentEffects ? { effects: source.effects } : {}),
          ...(source.fixtures !== sentFixtures ? {
            values: source.fixtures.flatMap((fixture) =>
              fixture.attribute_values.map(({ attribute, value }) => ({ fixture_id: fixture.id, attribute, value }))),
          } : {}),
          bpm: source.bpm,
          elapsed_ms: Math.max(0, performance.now() - source.startedAt),
        });
        if (closed) return;
        sentEffects = effects;
        lastEffects = source.effects;
        sentFixtures = source.fixtures;
        setSample(answer);
        setFailed(false);
      } catch {
        if (closed) return;
        sentEffects = "";
        sentFixtures = null;
        setFailed(true);
        await new Promise((resolve) => window.setTimeout(resolve, 1_000));
        if (closed) return;
      }
      frameId = window.requestAnimationFrame(() => void step());
    };
    void step();
    onCleanup(() => {
      closed = true;
      window.cancelAnimationFrame(frameId);
    });
  });
  return { sample, failed };
};
