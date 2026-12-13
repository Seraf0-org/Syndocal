import { createMemo, Show } from "solid-js";

interface SceneTimingBarProps {
  preWaitMs: number;
  fadeMs: number;
  /** Scene length in beats; null = it holds until something replaces it. */
  beats: number | null;
  bpm: number;
}

const positive = (value: number | null) =>
  value !== null && Number.isFinite(value) && value > 0 ? value : 0;
const seconds = (ms: number) => `${Number((ms / 1000).toFixed(2))} s`;

/** The scene's level over time: wait, fade in, hold. Widths are to scale. */
export function SceneTimingBar(props: SceneTimingBarProps) {
  const timing = createMemo(() => {
    const bpm = Number.isFinite(props.bpm) && props.bpm > 0 ? props.bpm : 120;
    const wait = positive(props.preWaitMs);
    const fade = positive(props.fadeMs);
    const length = props.beats === null ? null : positive(props.beats) * (60_000 / bpm);
    // Without a length the hold is open-ended; draw it as long as the rest.
    const hold = length === null ? Math.max(wait + fade, 1) : Math.max(0, length - fade);
    const total = Math.max(1, wait + fade + hold);
    const waitEnd = (wait / total) * 100;
    const fadeEnd = ((wait + fade) / total) * 100;
    return { wait, fade, hold: length === null ? null : hold, waitEnd, fadeEnd };
  });
  return (
    <div class="sceneTimingBar" data-scene-timing-bar>
      <svg viewBox="0 0 100 24" preserveAspectRatio="none" aria-hidden="true">
        <path
          class="sceneTimingLevel"
          d={`M 0 23 L ${timing().waitEnd} 23 L ${timing().fadeEnd} 2 L 100 2 L 100 24 L 0 24 Z`}
        />
      </svg>
      <span class="tabularNums">
        <Show when={timing().wait > 0}><span><small>Wait</small> {seconds(timing().wait)}</span></Show>
        <span><small>Fade</small> {timing().fade > 0 ? seconds(timing().fade) : "0 s"}</span>
        <span><small>Hold</small> {timing().hold === null ? "∞" : seconds(timing().hold!)}</span>
      </span>
    </div>
  );
}
