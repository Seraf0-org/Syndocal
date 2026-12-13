import { Show } from "solid-js";
import type { EffectBlendMode } from "../types";

interface EffectActionControlsPanelProps {
  showLightRange: boolean;
  showPhase?: boolean;
  showFixtureSpread?: boolean;
  lockBlendMode?: boolean;
  low: number;
  high: number;
  phase: number;
  fixtureSpread?: number;
  blendMode: EffectBlendMode;
  /** Why the current settings are not stored; null while they are. */
  problem: string | null;
  /** The settings are complete but storing them failed, so it can be retried. */
  canRetry: boolean;
  /** Blind: edits are stored, but the output keeps the previous FX. */
  blind: boolean;
  onLow: (low: number) => void;
  onHigh: (high: number) => void;
  onPhase: (phase: number) => void;
  onFixtureSpread?: (spread: number) => void;
  onBlendMode: (blendMode: EffectBlendMode) => void;
  onRetry: () => void | Promise<void>;
  onRevert: () => void;
}

export function EffectActionControlsPanel(props: EffectActionControlsPanelProps) {
  return (
    <>
    <div class="effectActionDock" role="group" aria-label="Output">
      <Show when={props.showLightRange}>
        <div class="split">
          <label>
            Low
            <input type="number" min="0" max="65535" value={props.low} onInput={(event) => props.onLow(Number(event.currentTarget.value))} />
          </label>
          <label>
            High
            <input type="number" min="0" max="65535" value={props.high} onInput={(event) => props.onHigh(Number(event.currentTarget.value))} />
          </label>
        </div>
      </Show>
      <Show when={props.showPhase !== false}>
      <label>
        Phase
        <input
          type="number"
          min="0"
          max="1"
          step="0.01"
          value={props.phase}
          onInput={(event) => props.onPhase(Number(event.currentTarget.value))}
        />
      </label>
      </Show>
      <Show when={props.showFixtureSpread && props.onFixtureSpread}>
        <label>
          Fixture phasing %
          <input
            type="number"
            min="0"
            max="100"
            step="1"
            value={Math.round((props.fixtureSpread ?? 0) * 100)}
            aria-label="LFO fixture phasing percent"
            onInput={(event) => props.onFixtureSpread?.(Math.min(1, Math.max(0, Number(event.currentTarget.value) / 100)))}
          />
        </label>
      </Show>
      {/* Move always overrides Pan/Tilt, so it has no blend to choose. */}
      <Show when={!props.lockBlendMode}>
      <label>
        Blend
        <select
          value={props.blendMode}
          onInput={(event) => props.onBlendMode(event.currentTarget.value as EffectBlendMode)}
        >
          <option value="Override">Override</option>
          <option value="Add">Add</option>
          <option value="Multiply">Multiply</option>
        </select>
      </label>
      </Show>
    </div>
    {/* Edits store themselves, so there is nothing to press while all is well.
        This line appears only when they cannot be stored, or under Blind. */}
    <Show when={props.problem}>
      {(problem) => (
        <div class="effectSaveProblem" role="alert" data-effect-unsaved>
          <span>{problem()}</span>
          <Show when={props.canRetry}>
            <button type="button" class="primary" onClick={() => void props.onRetry()}>Try again</button>
          </Show>
          <button type="button" onClick={props.onRevert}>Revert</button>
        </div>
      )}
    </Show>
    <Show when={props.blind && !props.problem}>
      <p class="effectBlindNote" data-effect-output-mode="blind">Blind: edits are saved, but the output keeps the previous FX until Blind is turned off.</p>
    </Show>
    </>
  );
}
