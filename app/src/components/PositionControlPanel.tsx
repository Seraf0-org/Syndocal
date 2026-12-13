import { For, createSignal } from "solid-js";
import type { JSX } from "solid-js";
import { clampDmxValue, dmxReadout } from "../dmxReadout";
import type { FixtureLimits } from "../types";
import { DmxValueInput } from "./DmxValueInput";

export interface PositionControlSet {
  pan: string;
  tilt: string;
  panValue: number;
  tiltValue: number;
}

export interface PositionFavorite {
  id: string;
  label: string;
  pan: number;
  tilt: number;
}

interface PanTiltNudgeStep {
  label: string;
  value: number;
}

interface PanTiltTargetPoint {
  label: string;
  pan: number;
  tilt: number;
}

interface PositionControlPanelProps {
  controls: PositionControlSet;
  nudgeAmount: number;
  nudgeSteps: PanTiltNudgeStep[];
  targetPoints: PanTiltTargetPoint[];
  /** Read-only view of the fixture's movement limits; they are edited in Setup. */
  limitOverlayStyle: JSX.CSSProperties;
  normalizedLimits: FixtureLimits;
  favorites: PositionFavorite[];
  favoriteLabel: string;
  onNudge: (deltaPan: number, deltaTilt: number) => void;
  onCenter: () => void;
  onMirrorAxis: (axis: "pan" | "tilt" | "both") => void;
  onSetTarget: (panRatio: number, tiltRatio: number) => void;
  onPointerPad: (event: PointerEvent) => void;
  onPadKeyDown: (event: KeyboardEvent) => void;
  onSetAxis: (axis: "pan" | "tilt", value: number) => void;
  onSetNudgeAmount: (value: number) => void;
  onSetFavoriteLabel: (value: string) => void;
  onAddFavorite: () => void;
  onResetFavorites: () => void;
  onRemoveFavorite: (favoriteId: string) => void;
  onApplyFavorite: (pan: number, tilt: number) => void;
}

const favoriteMatchTolerance = 512;

export function PositionControlPanel(props: PositionControlPanelProps) {
  const [positionDetailMode, setPositionDetailMode] = createSignal<"nudge" | "presets">("nudge");
  const limitSpanLabel = () =>
    `${dmxReadout(props.normalizedLimits.pan_min)}-${dmxReadout(props.normalizedLimits.pan_max)} / ${dmxReadout(
      props.normalizedLimits.tilt_min,
    )}-${dmxReadout(props.normalizedLimits.tilt_max)}`;
  const favoriteMatchesCurrent = (favorite: PositionFavorite) =>
    Math.abs(clampDmxValue(favorite.pan) - clampDmxValue(props.controls.panValue)) <= favoriteMatchTolerance &&
    Math.abs(clampDmxValue(favorite.tilt) - clampDmxValue(props.controls.tiltValue)) <= favoriteMatchTolerance;
  return (
    <div class="visualControlPanel positionControlPanel">
      <div class="visualControlHeader">
        <div>
          <strong>Position</strong>
          <span>
            Pan {dmxReadout(props.controls.panValue)} / Tilt {dmxReadout(props.controls.tiltValue)}
          </span>
        </div>
        <span>{props.controls.pan} / {props.controls.tilt}</span>
      </div>
      <div class="visualReadoutStrip positionReadoutStrip">
        <span>
          <small>Pan</small>
          <strong>{dmxReadout(props.controls.panValue)}</strong>
        </span>
        <span>
          <small>Tilt</small>
          <strong>{dmxReadout(props.controls.tiltValue)}</strong>
        </span>
        <span>
          <small>Nudge</small>
          <strong>{dmxReadout(props.nudgeAmount)}</strong>
        </span>
        <span title={limitSpanLabel()}>
          <small>Limits</small>
          <strong>{limitSpanLabel()}</strong>
        </span>
      </div>
      <div class="positionConsoleSurface">
        <div class="positionConsolePrimary positionPrimaryDeck">
          <div class="positionPadRow">
            <div
              class="panTiltPad"
              role="group"
              aria-label="Pan tilt pad"
              tabIndex={0}
              onPointerDown={(event) => {
                event.currentTarget.setPointerCapture(event.pointerId);
                props.onPointerPad(event);
              }}
              onPointerMove={(event) => {
                if (event.buttons === 1) {
                  props.onPointerPad(event);
                }
              }}
              onPointerUp={(event) => event.currentTarget.releasePointerCapture(event.pointerId)}
              onPointerCancel={(event) => event.currentTarget.releasePointerCapture(event.pointerId)}
              onKeyDown={props.onPadKeyDown}
            >
              <span class="panTiltField">
                <b class="panTiltLimitWindow" style={props.limitOverlayStyle} />
                <i
                  style={{
                    left: `${(props.controls.panValue / 65535) * 100}%`,
                    top: `${100 - (props.controls.tiltValue / 65535) * 100}%`,
                  }}
                />
              </span>
            </div>
          </div>
        </div>
        <div class="positionToolDeck">
          <div
            id="position-tool-pane-position"
            class="positionToolPane positionToolPanePosition"
            role="group"
            aria-label="Position tools"
            tabIndex={0}
          >
            <div class="positionDetailTabs" role="tablist" aria-label="Position detail">
              <button type="button" role="tab" aria-selected={positionDetailMode() === "nudge"} class={positionDetailMode() === "nudge" ? "active" : ""} onClick={() => setPositionDetailMode("nudge")}>Numeric / Nudge</button>
              <button type="button" role="tab" aria-selected={positionDetailMode() === "presets"} class={positionDetailMode() === "presets" ? "active" : ""} onClick={() => setPositionDetailMode("presets")}>Presets</button>
            </div>
            <div hidden={positionDetailMode() !== "nudge"} class="positionDetailSurface">
            <div class="visualNumberGrid positionDirectGrid">
              <label>
                Pan
                <DmxValueInput
                  value={props.controls.panValue}
                  onValue={(value) => props.onSetAxis("pan", value)}
                />
              </label>
              <label>
                Tilt
                <DmxValueInput
                  value={props.controls.tiltValue}
                  onValue={(value) => props.onSetAxis("tilt", value)}
                />
              </label>
              <label>
                Nudge
                <select
                  value={props.nudgeAmount}
                  onChange={(event) => props.onSetNudgeAmount(Number(event.currentTarget.value))}
                >
                  <For each={props.nudgeSteps}>
                    {(step) => <option value={step.value}>{step.label}</option>}
                  </For>
                </select>
              </label>
            </div>
            <div class="positionQuickGrid">
              <div class="positionNudgeGrid">
                <span />
                <button onClick={() => props.onNudge(0, props.nudgeAmount)}>Tilt +</button>
                <span />
                <button onClick={() => props.onNudge(-props.nudgeAmount, 0)}>Pan -</button>
                <button class="primary" onClick={props.onCenter}>Center</button>
                <button onClick={() => props.onNudge(props.nudgeAmount, 0)}>Pan +</button>
                <span />
                <button onClick={() => props.onNudge(0, -props.nudgeAmount)}>Tilt -</button>
                <span />
              </div>
            </div>
            <div class="positionTransformRow">
              <button onClick={() => props.onMirrorAxis("pan")}>Mirror Pan</button>
              <button onClick={() => props.onMirrorAxis("tilt")}>Mirror Tilt</button>
              <button onClick={() => props.onMirrorAxis("both")}>Opposite</button>
            </div>
            </div>
            <div hidden={positionDetailMode() !== "presets"} class="positionDetailSurface">
              <div class="positionTargetGrid" aria-label="Pan tilt target points">
                <For each={props.targetPoints}>
                  {(point) => (
                    <button
                      title={`Pan ${dmxReadout(point.pan * 65_535)} / Tilt ${dmxReadout(point.tilt * 65_535)}`}
                      onClick={() => props.onSetTarget(point.pan, point.tilt)}
                    >
                      <span class="positionTargetMini">
                        <i
                          style={{
                            left: `${point.pan * 100}%`,
                            top: `${100 - point.tilt * 100}%`,
                          }}
                        />
                      </span>
                      <small>{point.label}</small>
                    </button>
                  )}
                </For>
              </div>
            <div class="positionFavoritePanel">
              <div class="swatchHeader">
                <strong>Position Favorites</strong>
                <div class="miniButtonRow">
                  <input
                    class="positionFavoriteLabelInput"
                    type="text"
                    maxLength={16}
                    value={props.favoriteLabel}
                    placeholder="Name"
                    aria-label="Position favorite label"
                    onInput={(event) => props.onSetFavoriteLabel(event.currentTarget.value)}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") {
                        event.preventDefault();
                        props.onAddFavorite();
                      }
                    }}
                  />
                  <button aria-label="Save" title="Position Favorites" onClick={props.onAddFavorite}>+</button>
                  <button onClick={props.onResetFavorites}>Reset</button>
                </div>
              </div>
              <div class="positionFavoriteGrid">
                <For each={props.favorites}>
                  {(favorite) => (
                    <button
                      class={favoriteMatchesCurrent(favorite) ? "positionFavorite active" : "positionFavorite"}
                      title={`${favorite.label}: Pan ${dmxReadout(favorite.pan)} / Tilt ${dmxReadout(favorite.tilt)}${favoriteMatchesCurrent(favorite) ? " / current" : ""}. Shift-click removes.`}
                      onClick={(event) => {
                        if (event.shiftKey) {
                          props.onRemoveFavorite(favorite.id);
                        } else {
                          props.onApplyFavorite(favorite.pan, favorite.tilt);
                        }
                      }}
                    >
                      <span class="positionFavoriteMap">
                        <i
                          style={{
                            left: `${(favorite.pan / 65_535) * 100}%`,
                            top: `${100 - (favorite.tilt / 65_535) * 100}%`,
                          }}
                        />
                      </span>
                      <strong>{favorite.label}</strong>
                      <small>
                        {dmxReadout(favorite.pan)} / {dmxReadout(favorite.tilt)}
                        {favoriteMatchesCurrent(favorite) ? " / Current" : ""}
                      </small>
                    </button>
                  )}
                </For>
              </div>
            </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
