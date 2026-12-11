import { createEffect, createMemo, createSignal, For, Show } from "solid-js";
import {
  appendCueStep,
  cloneCueSteps,
  cueStepsAuthoredBeats,
  cueStepsBeatTotal,
  cueStepsTotalDurationMs,
  cueStepsUseBeats,
  duplicateCueStep,
  moveCueStep,
  sanitizeCueStepBeats,
  sanitizeCueStepDuration,
  setCueStepsBeatTiming,
  stepBeatsToMs,
} from "../cueSteps";
import { displayNumber } from "../numberDisplay";
import type { CueStepSummary, CueSummary } from "../types";

interface CueStepEditorProps {
  cue: CueSummary;
  bpm: number;
  onSave: (cueId: number, steps: CueStepSummary[]) => void | Promise<void>;
  onUseAuthoredBeats: (beats: number) => void;
}

const stepSignature = (steps: CueStepSummary[] | null | undefined) => JSON.stringify(steps ?? []);

export function CueStepEditor(props: CueStepEditorProps) {
  const [steps, setSteps] = createSignal(cloneCueSteps(props.cue.steps));
  const [dirty, setDirty] = createSignal(false);
  let sourceSignature = stepSignature(props.cue.steps);

  createEffect(() => {
    const nextSignature = stepSignature(props.cue.steps);
    if (nextSignature === sourceSignature) return;
    sourceSignature = nextSignature;
    setSteps(cloneCueSteps(props.cue.steps));
    setDirty(false);
  });

  const replaceSteps = (next: CueStepSummary[]) => {
    setSteps(next);
    setDirty(stepSignature(next) !== sourceSignature);
  };
  const totalDurationMs = createMemo(() => cueStepsTotalDurationMs(steps()));
  // Beat timing follows the show tempo (and timeline conform) instead of
  // freezing a ms length (owner 2026-12-12).
  const beatTimed = createMemo(() => cueStepsUseBeats(steps()));
  const derivedBeats = createMemo(() =>
    cueStepsBeatTotal(steps()) ?? cueStepsAuthoredBeats(steps(), props.bpm));
  const updateDuration = (index: number, field: "fade" | "hold", value: number) => {
    replaceSteps(steps().map((step, candidate) => {
      if (candidate !== index) return step;
      if (!beatTimed()) return { ...step, [`${field}_ms`]: sanitizeCueStepDuration(value) };
      const beats = sanitizeCueStepBeats(value);
      return { ...step, [`${field}_beats`]: beats, [`${field}_ms`]: stepBeatsToMs(beats, props.bpm) };
    }));
  };
  const durationValue = (step: CueStepSummary, field: "fade" | "hold") => beatTimed()
    ? displayNumber(step[`${field}_beats`] ?? 0, 3)
    : displayNumber(step[`${field}_ms`], 0);
  const save = async () => {
    const next = cloneCueSteps(steps());
    await props.onSave(props.cue.id, next);
    // A beat-timed sequence gives the scene its beat length, so timeline
    // blocks conform to tempo without a separate step.
    const total = cueStepsBeatTotal(next);
    if (total !== null && (props.cue.authored_beats ?? null) === null) props.onUseAuthoredBeats(total);
  };
  const valueCount = (step: CueStepSummary) =>
    step.values.reduce((count, target) => count + target.values.length, 0);

  return (
    <details
      class="cueStepEditor cueEditOnly"
      data-cue-step-editor
      data-cue-step-count={steps().length}
    >
      <summary title="Each step stores a fixture-value snapshot. Fade moves into the step, then Hold keeps it before the next step.">
        <span>{`Static steps (${steps().length})`}</span>
        <small class="tabularNums">
          {beatTimed() && derivedBeats() !== null
            ? `${displayNumber(derivedBeats(), 3)} beats`
            : `${displayNumber(totalDurationMs(), 0)} ms total`}
        </small>
      </summary>
      <div class="cueStepToolbar">
        <button
          type="button"
          data-cue-step-add
          onClick={() => replaceSteps(appendCueStep(steps(), props.cue.targets, props.cue.fade_ms))}
        >
          Add Step
        </button>
        <div class="cueStepTimingMode" role="group" aria-label="Step timing unit">
          <button
            type="button"
            aria-pressed={beatTimed()}
            data-cue-step-timing="beats"
            title="Fade and Hold in beats: they follow the BPM and timeline tempo"
            onClick={() => replaceSteps(setCueStepsBeatTiming(steps(), true, props.bpm))}
          >
            Beats
          </button>
          <button
            type="button"
            aria-pressed={!beatTimed()}
            data-cue-step-timing="ms"
            title="Fade and Hold in fixed milliseconds"
            onClick={() => replaceSteps(setCueStepsBeatTiming(steps(), false, props.bpm))}
          >
            <span data-no-localize>ms</span>
          </button>
        </div>
        <span class="tabularNums">
          {derivedBeats() === null
            ? ""
            : beatTimed()
              ? `${displayNumber(totalDurationMs(), 0)} ms at ${props.bpm.toFixed(1)} BPM`
              : `${displayNumber(derivedBeats(), 3)} beats at ${props.bpm.toFixed(1)} BPM`}
        </span>
        <button
          type="button"
          disabled={derivedBeats() === null}
          data-cue-step-use-beats
          onClick={() => {
            const beats = derivedBeats();
            if (beats !== null) props.onUseAuthoredBeats(beats);
          }}
        >
          Use Step Timing
        </button>
      </div>
      <Show
        when={steps().length > 0}
        fallback={<p class="cueStepEmpty">This Cue uses its stored single state. Add a step to create a sequence.</p>}
      >
        <div class="cueStepList" role="list" aria-label="Cue static steps">
          <div class="cueStepHeader" aria-hidden="true">
            <span data-no-localize>#</span>
            <span>Values</span>
            <span>{beatTimed() ? "Fade beats" : "Fade ms"}</span>
            <span>{beatTimed() ? "Hold beats" : "Hold ms"}</span>
          </div>
          <For each={steps()}>
            {(step, index) => (
              <div class="cueStepRow" role="listitem" data-cue-step-index={index()}>
                <strong class="tabularNums" title={`Step ${index() + 1}`} data-no-localize>{index() + 1}</strong>
                <span title={`${step.values.length} fixture(s) · ${valueCount(step)} value(s)`}>
                  {`${step.values.length} fx · ${valueCount(step)} val`}
                </span>
                <input
                  class="tabularNums"
                  type="number"
                  min="0"
                  step={beatTimed() ? "0.25" : "10"}
                  value={durationValue(step, "fade")}
                  aria-label={`Step ${index() + 1} fade ${beatTimed() ? "beats" : "ms"}`}
                  data-cue-step-fade
                  onInput={(event) => updateDuration(index(), "fade", Number(event.currentTarget.value))}
                  onBlur={(event) => {
                    event.currentTarget.value = durationValue(step, "fade");
                  }}
                />
                <input
                  class="tabularNums"
                  type="number"
                  min="0"
                  step={beatTimed() ? "0.25" : "10"}
                  value={durationValue(step, "hold")}
                  aria-label={`Step ${index() + 1} hold ${beatTimed() ? "beats" : "ms"}`}
                  data-cue-step-hold
                  onInput={(event) => updateDuration(index(), "hold", Number(event.currentTarget.value))}
                  onBlur={(event) => {
                    event.currentTarget.value = durationValue(step, "hold");
                  }}
                />
                <div class="cueStepActions">
                  <button
                    type="button"
                    data-cue-step-duplicate
                    title="Duplicate"
                    aria-label={`Duplicate step ${index() + 1}`}
                    onClick={() => replaceSteps(duplicateCueStep(steps(), index()))}
                  >
                    <span aria-hidden="true" data-no-localize>⧉</span>
                  </button>
                  <button
                    type="button"
                    disabled={index() === 0}
                    data-cue-step-up
                    title="Move up"
                    aria-label={`Move step ${index() + 1} up`}
                    onClick={() => replaceSteps(moveCueStep(steps(), index(), -1))}
                  >
                    <span aria-hidden="true" data-no-localize>↑</span>
                  </button>
                  <button
                    type="button"
                    disabled={index() === steps().length - 1}
                    data-cue-step-down
                    title="Move down"
                    aria-label={`Move step ${index() + 1} down`}
                    onClick={() => replaceSteps(moveCueStep(steps(), index(), 1))}
                  >
                    <span aria-hidden="true" data-no-localize>↓</span>
                  </button>
                  <button
                    type="button"
                    class="danger"
                    data-cue-step-remove
                    title="Remove"
                    aria-label={`Remove step ${index() + 1}`}
                    onClick={() => replaceSteps(steps().filter((_, candidate) => candidate !== index()))}
                  >
                    <span aria-hidden="true" data-no-localize>×</span>
                  </button>
                </div>
              </div>
            )}
          </For>
        </div>
      </Show>
      <div class="cueStepFooter">
        <span>{dirty() ? "Step edits are not saved." : "Step sequence is saved."}</span>
        <button
          type="button"
          class="primary"
          disabled={!dirty()}
          data-cue-step-save
          onClick={() => void save()}
        >
          Save Steps
        </button>
      </div>
    </details>
  );
}
