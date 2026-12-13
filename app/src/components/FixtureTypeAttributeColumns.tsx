import { For, Match, Switch, createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import { effectivePanTiltValues } from "../fixtureLimits";
import { handleHorizontalWheel } from "../horizontalWheel";
import {
  fixtureControlForAttribute,
  fixtureTypeColorControls,
  fixtureTypeControlsForCategory,
  fixtureTypeDimmerControl,
  fixtureTypePositionControls,
  type FixtureTypeSelectionGroup,
} from "../fixtureTypeLiveEdit";
import type { AttributeControl, PatchedFixtureSummary } from "../types";
import type { ControlCategory } from "../uiModes";
import { clampDmxValue, dmxReadout } from "../dmxReadout";
import { FaderGridPanel } from "./FaderGridPanel";
import { TouchPanTiltPad } from "./TouchPanTiltPad";
import { panTiltPadPointerFraction } from "../panTiltPadGeometry";
import { VerticalFaderInput } from "./VerticalFaderInput";

interface FixtureTypeAttributeColumnsProps {
  groups: FixtureTypeSelectionGroup[];
  activeCategory: ControlCategory;
  valueForControl: (fixture: PatchedFixtureSummary, control: AttributeControl) => number;
  isControlWritten: (fixture: PatchedFixtureSummary, control: AttributeControl) => boolean;
  onSelectType: (typeKey: string) => void;
  onSetControl: (typeKey: string, attribute: string, value: number) => void;
  onResetControl: (typeKey: string, attribute: string) => void;
  onSetColor: (typeKey: string, color: string) => void;
  onSetPosition: (
    typeKey: string,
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
  const [stableGroups, setStableGroups] = createStore<FixtureTypeSelectionGroup[]>(props.groups);
  const capturedGroupKeys = new Set<string>();
  const [pointerCaptureRevision, setPointerCaptureRevision] = createSignal(0);
  createEffect(() => {
    pointerCaptureRevision();
    const nextGroups = props.groups;
    // A fixture snapshot recreates the group view-models. Hold the keyed
    // structure while any descendant range owns pointer capture; its value
    // signals keep flowing through the existing input node.
    if (capturedGroupKeys.size > 0) return;
    setStableGroups(reconcile(nextGroups, { key: "key" }));
  });
  const setGroupPointerCapture = (groupKey: string, captured: boolean) => {
    if (captured) {
      capturedGroupKeys.add(groupKey);
    } else {
      capturedGroupKeys.delete(groupKey);
    }
    setPointerCaptureRevision((revision) => revision + 1);
  };
  const supportedGroups = createMemo(() =>
    stableGroups.filter((group) =>
      fixtureTypeControlsForCategory(group, props.activeCategory).length > 0
    )
  );

  const scheduleWrite = (key: string, write: () => void) => {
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
  });

  return (
    <section
      classList={{
        fixtureTypeColumnGrid: true,
        faderChannelBank: props.activeCategory === "fader",
      }}
      aria-label="Fixture type columns"
      data-fixture-type-column-count={supportedGroups().length}
      data-fader-view-channel-bank={props.activeCategory === "fader" ? "true" : undefined}
      data-wheel-scroll-surface="fixture-type-columns"
      onWheel={handleHorizontalWheel}
    >
      <For each={supportedGroups()}>
        {(group) => {
          const referenceFixture = () => group.fixtures[0];
          const categoryControls = createMemo(() =>
            fixtureTypeControlsForCategory(group, props.activeCategory)
          );
          const dimmerControl = createMemo(() =>
            props.activeCategory === "dimmer" ? fixtureTypeDimmerControl(group) : undefined
          );
          const colorControls = createMemo(() =>
            props.activeCategory === "color" ? fixtureTypeColorControls(group) : null
          );
          const positionControls = createMemo(() =>
            props.activeCategory === "position" ? fixtureTypePositionControls(group) : null
          );
          const valueFor = (control: AttributeControl) => {
            const fixture = referenceFixture();
            return fixture ? clampDmxValue(props.valueForControl(fixture, control)) : control.default_value;
          };
          const isMixed = (control: AttributeControl) => {
            const reference = valueFor(control);
            return group.fixtures.some((fixture) => {
              const fixtureControl = fixtureControlForAttribute(fixture, control.attribute);
              return fixtureControl
                ? clampDmxValue(props.valueForControl(fixture, fixtureControl)) !== reference
                : true;
            });
          };
          const colorValue = () => {
            const controls = colorControls();
            return controls
              ? `#${valueToHexByte(valueFor(controls.red))}${valueToHexByte(valueFor(controls.green))}${valueToHexByte(valueFor(controls.blue))}`
              : "#000000";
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
            group.fixtures.some((fixture) => {
              const fixtureControl = fixtureControlForAttribute(fixture, control.attribute);
              return fixtureControl ? props.isControlWritten(fixture, fixtureControl) : false;
            });
          const readoutFor = (control: AttributeControl) =>
            !isControlWritten(control) ? "OFF" : isMixed(control) ? "Mixed" : dmxReadout(valueFor(control));
          const setControlValue = (control: AttributeControl, value: number, keyPrefix: string) => {
            scheduleWrite(`${keyPrefix}:${group.key}:${control.attribute}`, () =>
              props.onSetControl(group.key, control.attribute, value)
            );
          };
          const setPointerPosition = (event: PointerEvent) => {
            const { x, y } = panTiltPadPointerFraction(event);
            const pan = Math.round(x * 65_535);
            const tilt = Math.round((1 - y) * 65_535);
            const controls = positionControls();
            if (controls) {
              scheduleWrite(`position:${group.key}`, () =>
                props.onSetPosition(
                  group.key,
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
          const colorColumnWidth = () => faderBankWidth(colorControls() ? 84 + 4 : 0);
          const positionColumnWidth = () => faderBankWidth(positionControls() ? 132 + 4 : 0);

          return (
            <article
              class={`fixtureTypeAttributeColumn category-${props.activeCategory} kind-${group.visualKind}`}
              data-fixture-type-column={group.key}
              data-fixture-type-count={group.fixtures.length}
              data-fixture-type-category={props.activeCategory}
              data-fixture-type-supported="true"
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
                aria-label="Select only this fixture type"
                title="Select only this fixture type"
                data-fixture-type-select={group.key}
                onClick={() => props.onSelectType(group.key)}
              >
                <i class={`fixtureTypeKindMark kind-${group.visualKind}`} aria-hidden="true" />
                <span>
                  <strong data-no-localize>{group.label}</strong>
                  <small>
                    <b data-no-localize>{group.fixtures.length}</b>{" "}
                    <span>fixtures</span>
                  </small>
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
                            setGroupPointerCapture(group.key, captured)
                          }
                          onInput={(event) => {
                            const value = Number(event.currentTarget.value);
                            scheduleWrite(`control:${group.key}:${control().attribute}`, () =>
                              props.onSetControl(group.key, control().attribute, value)
                            );
                          }}
                        />
                        <div class="fixtureTypeTrimControls" role="group" aria-label="Fine adjustment">
                          <button
                            type="button"
                            class="fixtureTypeOffButton"
                            aria-label="Set dimmer off"
                            title="Set dimmer off"
                            onClick={() => props.onResetControl(group.key, control().attribute)}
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
                          onInput={(event) => {
                            const color = event.currentTarget.value;
                            scheduleWrite(`color:${group.key}`, () =>
                              props.onSetColor(group.key, color)
                            );
                          }}
                        />
                        <output>{colorValue().toUpperCase()}</output>
                      </div>
                      <div class="fixtureTypeColorFaderBank" data-fixture-type-color-fader-bank>
                        <FaderGridPanel
                          controls={categoryControls()}
                          selectedFixtureId={referenceFixture()?.id ?? null}
                          valueForControl={valueFor}
                          isControlWritten={isControlWritten}
                          isControlMixed={isMixed}
                          onPointerCaptureChange={(captured) =>
                            setGroupPointerCapture(group.key, captured)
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
                            onPointerCaptureChange={(captured) =>
                              setGroupPointerCapture(group.key, captured)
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
                        onPointerCaptureChange={(captured) =>
                          setGroupPointerCapture(group.key, captured)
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
                        onPointerCaptureChange={(captured) =>
                          setGroupPointerCapture(group.key, captured)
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
