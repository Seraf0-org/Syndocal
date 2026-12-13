import { createMemo, For, Show } from "solid-js";
import { buildLfoPreviewPath } from "../effectVisualization";
import type { LfoShape } from "../types";
import { FxClockSelect } from "./FxEditorControls";

export interface LfoEffectEditorPanelProps {
  shape: LfoShape;
  periodMs: number;
  bpm: number;
  clockSyncBeats: number | null;
  phase: number;
  onShape: (shape: LfoShape) => void;
  onPeriodMs: (periodMs: number) => void;
  onClockSyncBeats: (beats: number | null) => void;
}

const shapes: LfoShape[] = [
  "Sine", "Cosine", "Triangle", "Ramp", "Saw", "Square", "Pulse", "Strobe", "Random", "Perlin", "Sinus3", "Tangeant",
];
const clocks = [
  { label: "Free", beats: null },
  { label: "1/4", beats: 0.25 },
  { label: "1/2", beats: 0.5 },
  { label: "1", beats: 1 },
  { label: "2", beats: 2 },
  { label: "4", beats: 4 },
] as const;

/** Shape and timing of a plain LFO. Range, phase and blend stay in the dock. */
export function LfoEffectEditorPanel(props: LfoEffectEditorPanelProps) {
  const periodMs = createMemo(() => Math.max(10, Math.round(Number.isFinite(props.periodMs) ? props.periodMs : 10)));
  const previewPath = createMemo(() => buildLfoPreviewPath(props.shape, props.phase, 100, 40, 96, 0, 65_535, false));

  return (
    <section class="valueEffectEditor lfoEffectEditor" aria-label="LFO effect editor">
      <svg class="valueEffectCanvas mappingEffectCanvas" viewBox="0 0 100 40" preserveAspectRatio="none" aria-hidden="true">
        <rect class="valueEffectCanvasBackground" x="0" y="0" width="100" height="40" />
        <g class="valueEffectCanvasGrid">
          <line x1="25" y1="0" x2="25" y2="40" />
          <line x1="50" y1="0" x2="50" y2="40" />
          <line x1="75" y1="0" x2="75" y2="40" />
          <line x1="0" y1="20" x2="100" y2="20" />
        </g>
        <path class="valueEffectCanvasPath" d={previewPath()} />
      </svg>
      <div class="fxRows">
        <label>
          Shape
          <select
            aria-label="LFO shape"
            value={props.shape}
            onInput={(event) => props.onShape(event.currentTarget.value as LfoShape)}
          >
            <For each={shapes}>{(shape) => <option value={shape}>{shape}</option>}</For>
          </select>
        </label>
        <div class="fxPeriodRow">
          <span>Period</span>
          <FxClockSelect
            label="LFO clock sync presets"
            presets={clocks}
            beats={props.clockSyncBeats}
            bpm={props.bpm}
            onBeats={props.onClockSyncBeats}
          />
          <Show when={props.clockSyncBeats === null}>
            <label>
              <input
                class="tabularNums"
                type="number"
                min="10"
                step="10"
                aria-label="Period ms"
                value={periodMs()}
                onInput={(event) => {
                  const value = Math.round(Number(event.currentTarget.value) || 10);
                  props.onPeriodMs(Math.max(10, value));
                }}
              />
              <span>ms</span>
            </label>
          </Show>
        </div>
      </div>
    </section>
  );
}
