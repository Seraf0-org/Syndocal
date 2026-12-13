import { createMemo, For, Show, type JSX } from "solid-js";

export interface FxClockPreset {
  label: string;
  beats: number | null;
}

const sameBeats = (first: number | null, second: number | null) =>
  first === null || second === null ? first === second : Math.abs(first - second) < 0.001;

/** Beat sync as one dropdown. A project can hold a beat count outside the
    presets, so that value is listed too instead of showing as another one. */
export function FxClockSelect(props: {
  label: string;
  presets: readonly FxClockPreset[];
  beats: number | null;
  bpm: number;
  onBeats: (beats: number | null) => void;
}) {
  const options = createMemo<FxClockPreset[]>(() =>
    props.presets.some((preset) => sameBeats(preset.beats, props.beats))
      ? [...props.presets]
      : [...props.presets, { label: String(props.beats), beats: props.beats }]);
  const selectedIndex = createMemo(() =>
    options().findIndex((preset) => sameBeats(preset.beats, props.beats)));
  const title = () => {
    if (props.beats === null) return "Runs at its own period";
    const bpm = Number.isFinite(props.bpm) && props.bpm > 0 ? props.bpm : 120;
    return `${Math.max(10, Math.round((60_000 / bpm) * props.beats))} ms at ${bpm} BPM`;
  };
  return (
    <select
      data-fx-clock
      aria-label={props.label}
      title={title()}
      onInput={(event) => {
        const preset = options()[event.currentTarget.selectedIndex];
        if (preset) props.onBeats(preset.beats);
      }}
    >
      <For each={options()}>
        {(preset, index) => (
          <option value={preset.beats ?? "free"} selected={index() === selectedIndex()}>
            {preset.beats === null ? "Free" : `${preset.label} beat${preset.beats > 1 ? "s" : ""}`}
          </option>
        )}
      </For>
    </select>
  );
}

/** A setting group that stays one row until it is opened. The content remains
    mounted so its drafts survive folding. */
export function FxFold(props: {
  name: string;
  label: string;
  detail?: JSX.Element;
  children: JSX.Element;
}) {
  return (
    <details class="fxFold" data-fx-fold={props.name}>
      <summary>
        <span>{props.label}</span>
        <Show when={props.detail !== undefined}>
          <small class="tabularNums">{props.detail}</small>
        </Show>
      </summary>
      <div class="fxFoldBody">{props.children}</div>
    </details>
  );
}
