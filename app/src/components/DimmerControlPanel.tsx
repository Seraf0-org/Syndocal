import { Show } from "solid-js";
import { clampDmxValue, dmxReadout } from "../dmxReadout";
import type { FixtureLimits } from "../types";
import { DimmerLimitMeter } from "./FixtureLimitVisuals";
import { controlMappingTargetData, type ControlMappingTarget } from "../controlMappingLearn";
import { DmxValueInput } from "./DmxValueInput";

export interface DimmerControlSet {
  attribute: string;
  value: number;
}

type DimmerLimitField = "dimmer_min" | "dimmer_max";

interface DimmerControlPanelProps {
  control: DimmerControlSet;
  sliderMin: number;
  sliderMax: number;
  canEditLimits: boolean;
  limitsDraft: FixtureLimits;
  normalizedLimits: FixtureLimits;
  applyLimitsLabel: string;
  /** Learn targets for the level controls; the same fixtures `onSetValue` writes. */
  mappingTargets?: readonly ControlMappingTarget[];
  onSetValue: (value: number) => void;
  onUpdateLimit: (field: DimmerLimitField, value: number) => void;
  onResetLimits: () => void;
  onApplyLimits: () => void;
}

export function DimmerControlPanel(props: DimmerControlPanelProps) {
  let bumpRestoreValue: number | null = null;
  const clampToSliderRange = (value: number) =>
    Math.min(Math.max(props.sliderMin, props.sliderMax), Math.max(Math.min(props.sliderMin, props.sliderMax), clampDmxValue(value)));
  const sliderRatio = () => {
    const min = Math.min(props.sliderMin, props.sliderMax);
    const max = Math.max(props.sliderMin, props.sliderMax);
    if (max <= min) {
      return 0;
    }
    return (clampToSliderRange(props.control.value) - min) / (max - min);
  };
  const setLevelFromPointer = (event: PointerEvent & { currentTarget: HTMLElement }) => {
    const rect = event.currentTarget.getBoundingClientRect();
    const min = Math.min(props.sliderMin, props.sliderMax);
    const max = Math.max(props.sliderMin, props.sliderMax);
    const ratio = Math.min(1, Math.max(0, 1 - (event.clientY - rect.top) / Math.max(1, rect.height)));
    props.onSetValue(clampDmxValue(min + ratio * (max - min)));
  };
  const handleLevelKeyDown = (event: KeyboardEvent) => {
    const step = event.shiftKey ? 4096 : event.altKey ? 64 : 512;
    if (event.key === "ArrowUp" || event.key === "ArrowRight") {
      event.preventDefault();
      props.onSetValue(clampToSliderRange(props.control.value + step));
      return;
    }
    if (event.key === "ArrowDown" || event.key === "ArrowLeft") {
      event.preventDefault();
      props.onSetValue(clampToSliderRange(props.control.value - step));
      return;
    }
    if (event.key === "Home") {
      event.preventDefault();
      props.onSetValue(clampToSliderRange(props.sliderMin));
      return;
    }
    if (event.key === "End") {
      event.preventDefault();
      props.onSetValue(clampToSliderRange(props.sliderMax));
    }
  };
  const startBump = () => {
    if (bumpRestoreValue !== null) {
      return;
    }
    bumpRestoreValue = props.control.value;
    props.onSetValue(65_535);
  };
  const endBump = () => {
    if (bumpRestoreValue === null) {
      return;
    }
    const restoreValue = bumpRestoreValue;
    bumpRestoreValue = null;
    props.onSetValue(restoreValue);
  };

  return (
    <div class="visualControlPanel dimmerControlPanel">
      <div class="visualControlHeader">
        <div>
          <strong>Dimmer</strong>
          <span>{dmxReadout(props.control.value)}</span>
        </div>
        <span>{props.control.attribute}</span>
      </div>
      <div class="dimmerQuickRow">
        <button onClick={() => props.onSetValue(0)}>Out</button>
        <button onClick={() => props.onSetValue(32768)}>Half</button>
        <button class="primary" onClick={() => props.onSetValue(65535)}>Full</button>
        <button
          class="momentary"
          onPointerDown={startBump}
          onPointerUp={endBump}
          onPointerCancel={endBump}
          onPointerLeave={endBump}
          onBlur={endBump}
          onKeyDown={(event) => {
            if (event.key === " " || event.key === "Enter") {
              event.preventDefault();
              startBump();
            }
          }}
          onKeyUp={(event) => {
            if (event.key === " " || event.key === "Enter") {
              event.preventDefault();
              endBump();
            }
          }}
      >
        Bump
      </button>
    </div>
      <div class="dimmerVisualRow">
        <div
          class="dimmerLevelPad"
          role="slider"
          aria-label="Dimmer visual level"
          aria-valuemin={Math.min(props.sliderMin, props.sliderMax)}
          aria-valuemax={Math.max(props.sliderMin, props.sliderMax)}
          aria-valuenow={clampToSliderRange(props.control.value)}
          aria-valuetext={`${dmxReadout(props.control.value)} DMX`}
          tabIndex={0}
          {...controlMappingTargetData(props.mappingTargets)}
          onPointerDown={(event) => {
            event.currentTarget.setPointerCapture(event.pointerId);
            setLevelFromPointer(event);
          }}
          onPointerMove={(event) => {
            if (event.buttons === 1) {
              setLevelFromPointer(event);
            }
          }}
          onPointerUp={(event) => event.currentTarget.releasePointerCapture(event.pointerId)}
          onPointerCancel={(event) => event.currentTarget.releasePointerCapture(event.pointerId)}
          onKeyDown={handleLevelKeyDown}
        >
          <b style={{ height: `${sliderRatio() * 100}%` }} />
          <i style={{ bottom: `${sliderRatio() * 100}%` }} />
          <span class="dimmerLevelMax">{dmxReadout(props.sliderMax)}</span>
          <span class="dimmerLevelMin">{dmxReadout(props.sliderMin)}</span>
        </div>
        <div class="visualNumberGrid dimmerDirectGrid">
          <label>
            DMX
            <DmxValueInput
              value={props.control.value}
              onValue={(value) => props.onSetValue(clampToSliderRange(value))}
            />
          </label>
        </div>
      </div>
      <label class="dimmerVisualSlider" {...controlMappingTargetData(props.mappingTargets)}>
        Level
        <input
          type="range"
          min={props.sliderMin}
          max={props.sliderMax}
          value={props.control.value}
          onInput={(event) => props.onSetValue(Number(event.currentTarget.value))}
        />
        <span>{dmxReadout(props.control.value)}</span>
      </label>
      <Show when={props.canEditLimits}>
        <div class="controlLimitPanel">
          <div class="limitEditorHeader">
            <strong>Dimmer Limits</strong>
            <span>
              {dmxReadout(props.normalizedLimits.dimmer_min)} -{" "}
              {dmxReadout(props.normalizedLimits.dimmer_max)}
            </span>
          </div>
          <div class="dimmerControlLimitEditor">
            <DimmerLimitMeter
              minimum={props.normalizedLimits.dimmer_min}
              maximum={props.normalizedLimits.dimmer_max}
            />
            <div class="controlLimitRow">
              <label>
                Min
                <DmxValueInput
                  value={props.limitsDraft.dimmer_min}
                  onValue={(value) => props.onUpdateLimit("dimmer_min", value)}
                />
              </label>
              <label>
                Max
                <DmxValueInput
                  value={props.limitsDraft.dimmer_max}
                  onValue={(value) => props.onUpdateLimit("dimmer_max", value)}
                />
              </label>
              <button onClick={props.onResetLimits}>Full Range</button>
              <button class="primary" onClick={props.onApplyLimits}>
                {props.applyLimitsLabel}
              </button>
            </div>
          </div>
        </div>
      </Show>
    </div>
  );
}
