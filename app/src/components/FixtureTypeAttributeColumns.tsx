import { For, Index, Match, Show, Switch, createComputed, createMemo, createSignal, onCleanup, untrack } from "solid-js";
import { effectivePanTiltValues } from "../fixtureLimits";
import { handleHorizontalWheel } from "../horizontalWheel";
import {
  fixtureControlForAttribute,
  fixtureTypeColorControls,
  fixtureTypeControlsForCategory,
  fixtureTypeDimmerControl,
  fixtureTypePositionControls,
  fixtureValueColumns,
  type FixtureTypeSelectionGroup,
} from "../fixtureTypeLiveEdit";
import type { AttributeControl, PatchedFixtureSummary } from "../types";
import type { ControlCategory } from "../uiModes";
import { clampDmxValue, dmxReadout } from "../dmxReadout";
import { FaderGridPanel, FxDrivenBadge } from "./FaderGridPanel";
import { TouchPanTiltPad } from "./TouchPanTiltPad";
import { panTiltPadPointerFraction } from "../panTiltPadGeometry";
import { VerticalFaderInput } from "./VerticalFaderInput";

interface FixtureTypeAttributeColumnsProps {
  groups: FixtureTypeSelectionGroup[];
  activeCategory: ControlCategory;
  valueForControl: (fixture: PatchedFixtureSummary, control: AttributeControl) => number;
  isControlWritten: (fixture: PatchedFixtureSummary, control: AttributeControl) => boolean;
  /** The channels a control stands for: one per picked cell in a folded view. */
  attributesForControl: (fixture: PatchedFixtureSummary, attribute: string) => string[];
  isControlFxDriven: (fixture: PatchedFixtureSummary, control: AttributeControl) => boolean;
  /** The colours a running FX gives a fixture's cells now; null when no FX colours it. */
  fxColors: (fixture: PatchedFixtureSummary) => string[] | null;
  onSelectFixtures: (group: FixtureTypeSelectionGroup) => void;
  onSetControl: (group: FixtureTypeSelectionGroup, attribute: string, value: number) => void;
  onResetControl: (group: FixtureTypeSelectionGroup, attribute: string) => void;
  onSetColor: (group: FixtureTypeSelectionGroup, color: string) => void;
  onSetPosition: (
    group: FixtureTypeSelectionGroup,
    panAttribute: string,
    tiltAttribute: string,
    pan: number,
    tilt: number,
    usesFixtureLimits: boolean,
  ) => void;
}

const valueToHexByte = (value: number) =>
  (clampDmxValue(value) >> 8).toString(16).padStart(2, "0");

const fullLimitOverlay = {
  left: "0%",
  width: "100%",
  top: "0%",
  height: "100%",
};

export function FixtureTypeAttributeColumns(props: FixtureTypeAttributeColumnsProps) {
  let animationFrame: number | null = null;
  const pendingWrites = new Map<string, () => void>();
  const readouts = (fixture: PatchedFixtureSummary, control: AttributeControl) =>
    props.attributesForControl(fixture, control.attribute).map((attribute) => {
      const channel = fixtureControlForAttribute(fixture, attribute) ?? control;
      return props.isControlWritten(fixture, channel) ? dmxReadout(props.valueForControl(fixture, channel)) : "OFF";
    });
  const [columns, setColumns] = createSignal<FixtureTypeSelectionGroup[]>([]);
  const capturedGroupKeys = new Set<string>();
  // Regrouping waits until the operator has stopped: a fader passing another
  // column's value must not pick up that column's fixtures on the way.
  const [held, setHeld] = createSignal(false);
  let holdTimer: number | undefined;
  const hold = () => {
    window.clearTimeout(holdTimer);
    setHeld(true);
    if (capturedGroupKeys.size > 0) return;
    holdTimer = window.setTimeout(() => setHeld(false), 1_000);
  };
  const pickKey = createMemo(() =>
    `${props.activeCategory}:${props.groups.flatMap((group) => group.fixtures.map((fixture) => fixture.id)).join(",")}`
  );
  let columnsPickKey = "";
  createComputed(() => {
    const key = pickKey();
    if (held() && key === columnsPickKey) return;
    columnsPickKey = key;
    setColumns(fixtureValueColumns(
      props.groups,
      props.activeCategory,
      (fixture, control) => readouts(fixture, control).join(","),
    ));
  });
  const columnKeys = createMemo(() => columns().map((column) => column.key));
  const setGroupPointerCapture = (groupKey: string, captured: boolean) => {
    if (captured) capturedGroupKeys.add(groupKey);
    else capturedGroupKeys.delete(groupKey);
    hold();
  };

  const scheduleWrite = (key: string, write: () => void) => {
    hold();
    pendingWrites.set(key, write);
    if (animationFrame !== null) {
      return;
    }
    animationFrame = requestAnimationFrame(() => {
      animationFrame = null;
      const writes = [...pendingWrites.values()];
      pendingWrites.clear();
      for (const pendingWrite of writes) {
        pendingWrite();
      }
    });
  };

  onCleanup(() => {
    if (animationFrame !== null) {
      cancelAnimationFrame(animationFrame);
    }
    pendingWrites.clear();
    capturedGroupKeys.clear();
    window.clearTimeout(holdTimer);
  });

  return (
    <section
      classList={{
        fixtureTypeColumnGrid: true,
        faderChannelBank: props.activeCategory === "fader",
      }}
      aria-label="Fixture columns"
      data-fixture-type-column-count={columnKeys().length}
      data-fader-view-channel-bank={props.activeCategory === "fader" ? "true" : undefined}
      data-wheel-scroll-surface="fixture-type-columns"
      onWheel={handleHorizontalWheel}
    >
      <For each={columnKeys()}>
        {(key) => {
          const group = createMemo<FixtureTypeSelectionGroup>((current) =>
            columns().find((column) => column.key === key) ?? current
          , untrack(columns).find((column) => column.key === key)!);
          const referenceFixture = () => group().fixtures[0];
          const categoryControls = createMemo(() =>
            fixtureTypeControlsForCategory(group(), props.activeCategory).map((control) => {
              // One number would be wrong for types that differ in channel order.
              const channel = control.offsets.join("/");
              return group().fixtures.every((fixture) =>
                fixtureControlForAttribute(fixture, control.attribute)?.offsets.join("/") === channel)
                ? control
                : { ...control, offsets: [] };
            })
          );
          const dimmerControl = createMemo(() =>
            props.activeCategory === "dimmer" ? fixtureTypeDimmerControl(group()) : undefined
          );
          const colorControls = createMemo(() =>
            props.activeCategory === "color" ? fixtureTypeColorControls(group()) : null
          );
          const positionControls = createMemo(() =>
            props.activeCategory === "position" ? fixtureTypePositionControls(group()) : null
          );
          const channelFor = (fixture: PatchedFixtureSummary, control: AttributeControl) =>
            fixtureControlForAttribute(fixture, props.attributesForControl(fixture, control.attribute)[0]) ?? control;
          const valueFor = (control: AttributeControl) => {
            const fixture = referenceFixture();
            return fixture
              ? clampDmxValue(props.valueForControl(fixture, channelFor(fixture, control)))
              : control.default_value;
          };
          const isMixed = (control: AttributeControl) =>
            new Set(group().fixtures.flatMap((fixture) => readouts(fixture, control))).size > 1;
          const isFxDriven = (control: AttributeControl) =>
            group().fixtures.some((fixture) => props.isControlFxDriven(fixture, channelFor(fixture, control)));
          const fxColors = createMemo(() =>
            colorControls() ? group().fixtures.flatMap((fixture) => props.fxColors(fixture) ?? []) : []
          );
          const colorValue = () => {
            const controls = colorControls();
            return controls
              ? `#${valueToHexByte(valueFor(controls.red))}${valueToHexByte(valueFor(controls.green))}${valueToHexByte(valueFor(controls.blue))}`
              : "#000000";
          };
          const isColorMixed = () => {
            const controls = colorControls();
            return controls !== null && [controls.red, controls.green, controls.blue].some(isMixed);
          };
          const positionValue = () => {
            const controls = positionControls();
            const fixture = referenceFixture();
            if (!controls || !fixture) {
              return { pan: 32_768, tilt: 32_768 };
            }
            return controls.usesFixtureLimits
              ? effectivePanTiltValues(
                  fixture,
                  valueFor(controls.pan),
                  valueFor(controls.tilt),
                )
              : {
                  pan: valueFor(controls.pan),
                  tilt: valueFor(controls.tilt),
                };
          };
          const isControlWritten = (control: AttributeControl) =>
            group().fixtures.some((fixture) => readouts(fixture, control).some((readout) => readout !== "OFF"));
          const readoutFor = (control: AttributeControl) =>
            !isControlWritten(control) ? "OFF" : isMixed(control) ? "Mixed" : dmxReadout(valueFor(control));
          const setControlValue = (control: AttributeControl, value: number, keyPrefix: string) => {
            scheduleWrite(`${keyPrefix}:${key}:${control.attribute}`, () =>
              props.onSetControl(group(), control.attribute, value)
            );
          };
          const setPointerPosition = (event: PointerEvent) => {
            const { x, y } = panTiltPadPointerFraction(event);
            const pan = Math.round(x * 65_535);
            const tilt = Math.round((1 - y) * 65_535);
            const controls = positionControls();
            if (controls) {
              scheduleWrite(`position:${key}`, () =>
                props.onSetPosition(
                  group(),
                  controls.pan.attribute,
                  controls.tilt.attribute,
                  pan,
                  tilt,
                  controls.usesFixtureLimits,
                )
              );
            }
          };
          // Faders, the gaps between them, and the column's padding and border.
          const faderBankWidth = (lead = 0) =>
            Math.max(168, lead + categoryControls().length * 57 - 3 + 10);
          const colorColumnWidth = () => faderBankWidth(colorControls() ? 68 + 4 : 0);
          const positionColumnWidth = () => faderBankWidth(positionControls() ? 132 + 4 : 0);

          return (
            <article
              class={`fixtureTypeAttributeColumn category-${props.activeCategory} kind-${group().visualKind}`}
              data-fixture-type-column={key}
              data-fixture-type-count={group().fixtures.length}
              data-fixture-type-category={props.activeCategory}
              data-fixture-type-supported="true"
              data-fixture-column-all={group().all ? "true" : undefined}
              style={
                props.activeCategory === "fader" ||
                !["dimmer", "color", "position"].includes(props.activeCategory)
                  ? { "--fixture-type-column-width": `${faderBankWidth()}px` }
                  : props.activeCategory === "color"
                    ? { "--fixture-type-column-width": `${colorColumnWidth()}px` }
                  : props.activeCategory === "position" && categoryControls().length > 0
                    ? { "--fixture-type-column-width": `${positionColumnWidth()}px` }
                    : undefined
              }
            >
              <button
                type="button"
                class="fixtureTypeColumnHeader"
                aria-label="Select only these fixtures"
                title={`${group().fixtureNames}\n${group().label}`}
                data-fixture-type-select={key}
                onClick={() => props.onSelectFixtures(group())}
              >
                <i class={`fixtureTypeKindMark kind-${group().visualKind}`} aria-hidden="true" />
                <span>
                  <Show
                    when={group().all}
                    fallback={
                      <>
                        <strong data-no-localize>{group().fixtureNames}</strong>
                        <small>
                          <b data-no-localize>{group().fixtures.length}</b>{" "}
                          <span>fixtures</span>
                          <span data-no-localize>{` · ${group().label}`}</span>
                        </small>
                      </>
                    }
                  >
                    <strong>
                      <span>All</span>{" "}
                      <b data-no-localize>{group().fixtures.length}</b>{" "}
                      <span>fixtures</span>
                    </strong>
                    <small data-no-localize>{group().fixtureNames}</small>
                  </Show>
                </span>
              </button>
              <div class="fixtureTypeColumnBody">
                <Switch>
                  <Match when={dimmerControl()}>
                    {(control) => (
                      <div
                        class="fixtureTypeDimmerControl"
                        data-fixture-type-primary-control="dimmer"
                      >
                        <div class="fixtureTypeDimmerChannel">
                          <span class="fixtureTypeDimmerIcon" aria-hidden="true" data-no-localize>☀</span>
                          <small class="attributeFaderChannel">CH {control().offsets.join("/") || "-"}</small>
                          <Show when={isFxDriven(control())}><FxDrivenBadge /></Show>
                        </div>
                        <output class="fixtureTypePrimaryValue">
                          {readoutFor(control())}
                        </output>
                        <VerticalFaderInput
                          chromeClass="fixtureTypeVerticalFaderChrome"
                          inputClass="fixtureTypeVerticalFader"
                          min="0"
                          max="65535"
                          value={valueFor(control())}
                          aria-label={control().attribute}
                          aria-valuetext={isMixed(control()) ? "Mixed values" : `${dmxReadout(valueFor(control()))} DMX`}
                          onPointerCaptureChange={(captured) =>
                            setGroupPointerCapture(key, captured)
                          }
                          onInput={(event) => {
                            const value = Number(event.currentTarget.value);
                            scheduleWrite(`control:${key}:${control().attribute}`, () =>
                              props.onSetControl(group(), control().attribute, value)
                            );
                          }}
                        />
                        <div class="fixtureTypeTrimControls" role="group" aria-label="Fine adjustment">
                          <button
                            type="button"
                            class="fixtureTypeOffButton"
                            aria-label="Set dimmer off"
                            title="Set dimmer off"
                            onClick={() => props.onResetControl(group(), control().attribute)}
                          >
                            <span data-no-localize>{"OFF"}</span>
                          </button>
                        </div>
                      </div>
                    )}
                  </Match>
                  <Match when={colorControls()}>
                    <div
                      class="fixtureTypeColorControl"
                      data-fixture-type-primary-control="color"
                    >
                      <div class="fixtureTypeColorPrimary">
                        <input
                          class="fixtureTypeColorPicker"
                          type="color"
                          value={colorValue()}
                          aria-label="Open color picker"
                          title="Open color picker"
                          onChange={() => setGroupPointerCapture(key, false)}
                          onBlur={() => setGroupPointerCapture(key, false)}
                          onInput={(event) => {
                            const color = event.currentTarget.value;
                            setGroupPointerCapture(key, true);
                            scheduleWrite(`color:${key}`, () =>
                              props.onSetColor(group(), color)
                            );
                          }}
                        />
                        <output>{isColorMixed() ? "Mixed" : colorValue().toUpperCase()}</output>
                        <Show when={fxColors().length > 0}>
                          <div class="fixtureTypeFxColor" role="img" aria-label="Colour from the running FX" title="Colour from the running FX">
                            <FxDrivenBadge />
                            <span><Index each={fxColors()}>{(color) => <i style={{ "background-color": color() }} />}</Index></span>
                          </div>
                        </Show>
                      </div>
                      <div class="fixtureTypeColorFaderBank" data-fixture-type-color-fader-bank>
                        <FaderGridPanel
                          controls={categoryControls()}
                          selectedFixtureId={referenceFixture()?.id ?? null}
                          valueForControl={valueFor}
                          isControlWritten={isControlWritten}
                          isControlMixed={isMixed}
                          isControlFxDriven={isFxDriven}
                          onPointerCaptureChange={(captured) =>
                            setGroupPointerCapture(key, captured)
                          }
                          onSetControlValue={(control, value) =>
                            setControlValue(control, value, "color")
                          }
                        />
                      </div>
                    </div>
                  </Match>
                  <Match when={positionControls()}>
                      <div
                        class="fixtureTypePositionControl"
                        data-fixture-type-primary-control="position"
                        data-fixture-type-position-pad
                      >
                        <TouchPanTiltPad
                          panValue={positionValue().pan}
                          tiltValue={positionValue().tilt}
                          limitOverlayStyle={fullLimitOverlay}
                          onPointerValue={setPointerPosition}
                        />
                        <div class="fixtureTypePositionFaderBank" data-fixture-type-position-fader-bank>
                          <FaderGridPanel
                            controls={categoryControls()}
                            selectedFixtureId={referenceFixture()?.id ?? null}
                            valueForControl={valueFor}
                            isControlWritten={isControlWritten}
                            isControlMixed={isMixed}
                            isControlFxDriven={isFxDriven}
                            onPointerCaptureChange={(captured) =>
                              setGroupPointerCapture(key, captured)
                            }
                            onSetControlValue={(control, value) =>
                              setControlValue(control, value, "position")
                            }
                          />
                        </div>
                      </div>
                  </Match>
                  <Match when={props.activeCategory === "fader" && categoryControls().length > 0}>
                    <div
                      class="fixtureTypeFaderBank"
                      data-fixture-type-primary-control="fader-bank"
                    >
                      <FaderGridPanel
                        controls={categoryControls()}
                        selectedFixtureId={referenceFixture()?.id ?? null}
                        valueForControl={valueFor}
                        isControlWritten={isControlWritten}
                        isControlMixed={isMixed}
                        isControlFxDriven={isFxDriven}
                        onPointerCaptureChange={(captured) =>
                          setGroupPointerCapture(key, captured)
                        }
                        onSetControlValue={(control, value) =>
                          setControlValue(control, value, "fader")
                        }
                      />
                    </div>
                  </Match>
                  <Match when={categoryControls().length > 0}>
                    <div
                      class="fixtureTypeCategoryFaderBank"
                      data-fixture-type-primary-control="vertical-fader-bank"
                    >
                      <FaderGridPanel
                        controls={categoryControls()}
                        selectedFixtureId={referenceFixture()?.id ?? null}
                        valueForControl={valueFor}
                        isControlWritten={isControlWritten}
                        isControlMixed={isMixed}
                        isControlFxDriven={isFxDriven}
                        onPointerCaptureChange={(captured) =>
                          setGroupPointerCapture(key, captured)
                        }
                        onSetControlValue={(control, value) =>
                          setControlValue(control, value, "category")
                        }
                      />
                    </div>
                  </Match>
                </Switch>
              </div>
            </article>
          );
        }}
      </For>
    </section>
  );
}
