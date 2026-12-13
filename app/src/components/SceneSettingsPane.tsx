import { createEffect, createMemo, createSignal, For, Index, onCleanup, Show, type ComponentProps, type JSX } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import { authoredCueLiveModifier, CUE_LIVE_MODIFIER_SIZE_MAX } from "../cueLiveModifier";
import {
  cueMetadataDetailsSignature,
  cueMetadataDraftFromSummary,
  type CueMetadataDraft,
} from "../editorDrafts";
import { cueIdentityCss } from "../identityColor";
import { displayNumber } from "../numberDisplay";
import { sceneCueKind } from "../sceneCueKind";
import type {
  CueListSummary,
  CueLiveDirection,
  CueLiveModifierSettings,
  CueLiveModifierState,
  CueSummary,
  DaslightCustomCurveSource,
  EffectKind,
  EffectSummary,
} from "../types";
import { ChaserEffectEditorPanel } from "./ChaserEffectEditorPanel";
import { ColorEffectEditorPanel } from "./ColorEffectEditorPanel";
import { ColorMappingEffectEditorPanel } from "./ColorMappingEffectEditorPanel";
import { CueLiveModifierStrip } from "./CueLiveModifierStrip";
import { CurveEffectEditorPanel } from "./CurveEffectEditorPanel";
import { DaslightCustomCurvePanel } from "./DaslightCustomCurvePanel";
import { EffectActionControlsPanel } from "./EffectActionControlsPanel";
import { EffectFeatureEditorPanel } from "./EffectFeatureEditorPanel";
import { FxColorPaletteLibraryPanel } from "./FxColorPaletteLibraryPanel";
import { LfoEffectEditorPanel } from "./LfoEffectEditorPanel";
import { MappingEffectEditorPanel } from "./MappingEffectEditorPanel";
import { MoveEffectEditorPanel } from "./MoveEffectEditorPanel";
import { SceneEffectTargetEditor } from "./SceneEffectTargetEditor";
import {
  EffectFamilyChooser,
  type EffectChooserFamily,
} from "./EffectFamilyChooser";
import { ValueEffectEditorPanel } from "./ValueEffectEditorPanel";
import "./SceneSettingsPane.css";
import "./FxEditor.css";
import "./PaneSection.css";
import { PaneSection } from "./PaneSection";
import { SceneTimingBar } from "./SceneTimingBar";

export type SceneSettingsSurface = "contents" | "fx" | "settings" | "details";

export interface SceneEffectEditorModel {
  effectType: EffectKind;
  attribute: string;
  attributeOptions: string[];
  onAttribute: (attribute: string) => void;
  color: ComponentProps<typeof ColorEffectEditorPanel>;
  chaser: ComponentProps<typeof ChaserEffectEditorPanel>;
  move: ComponentProps<typeof MoveEffectEditorPanel>;
  value: ComponentProps<typeof ValueEffectEditorPanel>;
  curve: ComponentProps<typeof CurveEffectEditorPanel>;
  mapping: ComponentProps<typeof MappingEffectEditorPanel>;
  colorMapping: ComponentProps<typeof ColorMappingEffectEditorPanel>;
  /** Null for imported LFOs, whose stored waveform must be kept as it is. */
  lfo: ComponentProps<typeof LfoEffectEditorPanel> | null;
  daslightCustomCurve: {
    source: DaslightCustomCurveSource | null;
  };
  features: ComponentProps<typeof EffectFeatureEditorPanel>;
  target: ComponentProps<typeof SceneEffectTargetEditor>;
  palette: ComponentProps<typeof FxColorPaletteLibraryPanel>;
  action: ComponentProps<typeof EffectActionControlsPanel>;
}

interface SceneSettingsPaneProps {
  cue: CueSummary;
  cueLists: readonly CueListSummary[];
  groupIds: readonly string[];
  groupColors?: Record<string, string>;
  draft: CueMetadataDraft;
  effects: EffectSummary[];
  selectedEffectId: number | null;
  activeFamily: EffectChooserFamily;
  activeSurface: SceneSettingsSurface;
  moveFxEnabled: boolean;
  running: boolean;
  bpm: number;
  liveStates?: CueLiveModifierState[];
  editor: SceneEffectEditorModel;
  details: JSX.Element;
  onSurface: (surface: SceneSettingsSurface) => void;
  onDraft: (patch: Partial<CueMetadataDraft>) => void;
  onSaveMetadata: () => void | Promise<void>;
  onSetCueList: (cueListId: number) => void | Promise<void>;
  onSetColor: (color: string | null) => void | Promise<void>;
  onSetLiveModifier: (
    cueId: number,
    speed: number,
    size: number,
    phase: number,
    direction: CueLiveDirection,
    segment: number,
  ) => void | Promise<void>;
  onClearLiveModifier: (cueId: number) => void | Promise<void>;
  onSetLiveModifierDefaults: (
    cueId: number,
    settings: CueLiveModifierSettings | null,
  ) => void | Promise<void>;
  onClose: () => void;
  onEditSource: () => void;
  onSelectEffect: (effectId: number) => void;
  onSelectFamily: (family: EffectChooserFamily) => void | Promise<void>;
  onSetEffectEnabled: (effectId: number, enabled: boolean) => void | Promise<void>;
  onDuplicateEffect: (effectId: number) => void | Promise<void>;
  onMoveEffect: (effectId: number, delta: -1 | 1) => void | Promise<void>;
  onRemoveEffect: (effectId: number) => void | Promise<void>;
}

const sceneColorPresets = [
  "#ef4444", "#f97316", "#f59e0b", "#84cc16", "#22c55e", "#06b6d4", "#3b82f6", "#8b5cf6", "#ec4899",
] as const;

const optionalNumber = (value: string) => {
  const trimmed = value.trim();
  if (!trimmed) return null;
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? parsed : null;
};

const SurfaceIcon = (props: { surface: SceneSettingsSurface }) => (
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <Show when={props.surface === "contents"}>
      <path d="M5 4.5h14v4H5zM5 10h14v4H5zM5 15.5h14v4H5z" />
    </Show>
    <Show when={props.surface === "fx"}>
      <path d="m12 2 1.5 5.2L19 5.5l-3.3 4.6L21 12l-5.3 1.9 3.3 4.6-5.5-1.7L12 22l-1.5-5.2L5 18.5l3.3-4.6L3 12l5.3-1.9L5 5.5l5.5 1.7z" />
    </Show>
    <Show when={props.surface === "settings"}>
      <path d="M4 6h10v2H4zm14-2h2v6h-2zM10 11h10v2H10zm-6-2h2v6H4zm0 8h10v2H4zm14-2h2v6h-2z" />
    </Show>
    <Show when={props.surface === "details"}>
      <path d="M5 3.5h10l4 4v13H5zM15 3.5v4h4M8 11h8M8 14.5h8M8 18h5" />
    </Show>
  </svg>
);

const ToolbarButton = (props: {
  action: string;
  label: string;
  path: string;
  disabled: boolean;
  onClick: () => void;
}) => (
  <button
    type="button"
    class="sceneFxToolbarButton"
    data-scene-fx-action={props.action}
    aria-label={props.label}
    title={props.label}
    disabled={props.disabled}
    onClick={() => props.onClick()}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d={props.path} /></svg>
  </button>
);

const addMenuLabels: Record<EffectChooserFamily, string> = {
  STEPS: "Steps",
  "COLOR FX": "Color",
  "CHASER FX": "Chaser",
  "MOVE FX": "Move",
  "VALUE FX": "Value",
  "CURVE FX": "Curve",
  "2D MAPPING": "2D Mapping",
  "SUPER SCENE": "Timeline",
};
const addMenuLabel = (family: EffectChooserFamily) => addMenuLabels[family] ?? family;

const sceneFxWideStorageKey = "syndocal.sceneFxEditorWide.v1";

const effectTypeLabels: Record<string, string> = {
  Color: "Colour FX",
  Chaser: "Chaser FX",
  Move: "Move FX",
  Value: "Value FX",
  Curve: "Curve FX",
  Mapping: "2D Mapping",
  ColorMapping: "2D Colour Mapping",
  Lfo: "LFO",
  PositionWave: "Position wave",
};

const effectTypeLabel = (effectType: string) => effectTypeLabels[effectType] ?? effectType;

/** Daslight heads each FX section with its family in capitals. */
const effectFamilyLabels: Record<string, string> = {
  Color: "COLOR",
  Chaser: "CHASER",
  Move: "MOVE",
  Value: "VALUE",
  Curve: "CURVE",
  Mapping: "MAPPING",
  ColorMapping: "MAPPINGS",
  Lfo: "LFO",
  PositionWave: "WAVE",
};

const effectFamilyLabel = (effectType: string) =>
  effectFamilyLabels[effectType] ?? effectType.toUpperCase();

const readSceneFxWide = () => {
  try {
    return window.localStorage.getItem(sceneFxWideStorageKey) === "1";
  } catch {
    return false;
  }
};

export function SceneSettingsPane(props: SceneSettingsPaneProps) {
  // Wide FX editing is a per-machine width preference. The selected form and
  // its disclosures use the same scrollport in either width.
  const [fxWide, setFxWide] = createSignal(readSceneFxWide());
  const fxWideActive = () => fxWide() && props.activeSurface === "fx";
  const toggleFxWide = () => {
    const next = !fxWide();
    setFxWide(next);
    try {
      window.localStorage.setItem(sceneFxWideStorageKey, next ? "1" : "0");
    } catch {
      // The layout still changes for this session when storage is unavailable.
    }
  };
  const selectedEffect = () =>
    props.effects.find((effect) => effect.id === props.selectedEffectId) ?? null;
  const selectedEffectIndex = () =>
    props.effects.findIndex((effect) => effect.id === props.selectedEffectId);
  type FxDisclosure = "add" | "rack" | "targets";
  let sceneScroller: HTMLDivElement | undefined;
  const [openFxDisclosure, setOpenFxDisclosure] = createSignal<FxDisclosure | null>(
    props.effects.length === 0 ? "add" : null,
  );
  let disclosureCueId = props.cue.id;
  createEffect(() => {
    const cueId = props.cue.id;
    const empty = props.effects.length === 0;
    if (cueId !== disclosureCueId || empty) {
      disclosureCueId = cueId;
      setOpenFxDisclosure(empty ? "add" : null);
    }
  });
  // "+ FX" is a popup menu: a pick, Escape or a press anywhere else closes it.
  let addMenu: HTMLDetailsElement | undefined;
  createEffect(() => {
    if (openFxDisclosure() !== "add" || props.effects.length === 0) return;
    const onPointerDown = (event: PointerEvent) => {
      if (addMenu && event.target instanceof Node && !addMenu.contains(event.target)) {
        setOpenFxDisclosure(null);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpenFxDisclosure(null);
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    document.addEventListener("keydown", onKeyDown);
    onCleanup(() => {
      document.removeEventListener("pointerdown", onPointerDown, true);
      document.removeEventListener("keydown", onKeyDown);
    });
  });
  const onFxDisclosureToggle = (disclosure: FxDisclosure, open: boolean) => {
    setOpenFxDisclosure((current) => open ? disclosure : current === disclosure ? null : current);
  };
  const returnToFxEditor = () => {
    setOpenFxDisclosure(null);
    queueMicrotask(() => {
      if (sceneScroller) sceneScroller.scrollTop = 0;
    });
  };
  const addSceneFx = async (family: EffectChooserFamily) => {
    await props.onSelectFamily(family);
    returnToFxEditor();
  };
  const sceneKind = () => sceneCueKind(props.cue);
  const [stableCueLists, setStableCueLists] = createStore<CueListSummary[]>([...props.cueLists]);
  createEffect(() => {
    setStableCueLists(reconcile([...props.cueLists], { key: "id" }));
  });
  let lastCommittedCueId = props.cue.id;
  let inFlightMetadataSignature: string | null = null;
  createEffect(() => {
    if (props.cue.id !== lastCommittedCueId) {
      lastCommittedCueId = props.cue.id;
      inFlightMetadataSignature = null;
    }
  });
  const authoredBeatsInvalid = () => props.draft.authored_beats !== null
    && (!Number.isFinite(props.draft.authored_beats)
      || props.draft.authored_beats < 0.25
      || props.draft.authored_beats > 1024);
  const commitMetadata = (patch?: Partial<CueMetadataDraft>) => {
    const nextDraft = patch ? { ...props.draft, ...patch } : props.draft;
    if (patch) props.onDraft(patch);
    const beats = nextDraft.authored_beats;
    if (beats !== null && (!Number.isFinite(beats) || beats < 0.25 || beats > 1024)) {
      return;
    }
    const nextSignature = cueMetadataDetailsSignature(nextDraft);
    const persistedSignature = cueMetadataDetailsSignature(cueMetadataDraftFromSummary(props.cue));
    if (nextSignature === persistedSignature || nextSignature === inFlightMetadataSignature) {
      return;
    }
    inFlightMetadataSignature = nextSignature;
    void Promise.resolve(props.onSaveMetadata()).finally(() => {
      if (inFlightMetadataSignature === nextSignature) {
        inFlightMetadataSignature = null;
      }
    });
  };
  const commitOnEnter = (event: KeyboardEvent & { currentTarget: HTMLInputElement }) => {
    if (event.key === "Enter") {
      event.currentTarget.blur();
    }
  };
  const setLiveModifierDefault = (patch: Partial<CueLiveModifierSettings>) => {
    void props.onSetLiveModifierDefaults(props.cue.id, {
      ...authoredCueLiveModifier(props.cue),
      ...patch,
    });
  };
  const hasCustomLiveDefaults = createMemo(() => {
    const defaults = authoredCueLiveModifier(props.cue);
    return Math.abs(defaults.speed - 1) > 1e-4
      || Math.abs(defaults.size - 1) > 1e-4
      || Math.abs(defaults.phase) > 1e-4
      || (defaults.direction ?? "Authored") !== "Authored"
      || (defaults.segment ?? 0) !== 0;
  });

  return (
    <section
      class="sceneSettingsPane"
      aria-label="Scene settings"
      data-scene-settings
      data-selected-scene-id={props.cue.id}
      data-scene-settings-kind={sceneKind()}
      data-scene-settings-surface={props.activeSurface}
      data-scene-settings-wide={fxWideActive() ? "true" : undefined}
      style={{
        "--cue-identity": cueIdentityCss(
          props.cue.id,
          props.cue.color,
          "fill",
          props.cue.group_id,
          props.cue.group_id ? props.groupColors?.[props.cue.group_id] : null,
        ),
        "--cue-identity-text": cueIdentityCss(
          props.cue.id,
          props.cue.color,
          "text",
          props.cue.group_id,
          props.cue.group_id ? props.groupColors?.[props.cue.group_id] : null,
        ),
      }}
    >
      {/* Daslight's pane header is only the scene name and its close box. */}
      <header class="sceneSettingsHeader">
        <div>
          <strong data-no-localize title={props.cue.label}>{props.cue.label}</strong>
        </div>
        <Show when={props.activeSurface === "fx"}>
          <button
            type="button"
            class="sceneSettingsWideToggle"
            classList={{ active: fxWide() }}
            data-scene-settings-wide-toggle
            aria-pressed={fxWide()}
            aria-label={fxWide() ? "Narrow the FX editor" : "Widen the FX editor"}
            title={fxWide() ? "Return the FX editor to the side column" : "Give the FX editor more room"}
            onClick={toggleFxWide}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <Show
                when={fxWide()}
                fallback={<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" />}
              >
                <path d="M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5" />
              </Show>
            </svg>
          </button>
        </Show>
        <button
          type="button"
          class="sceneSettingsClose"
          aria-label="Close scene settings"
          title="Close scene settings"
          onClick={props.onClose}
        >
          <span aria-hidden="true" data-no-localize>×</span>
        </button>
      </header>

      <div class="sceneSettingsBody">
        <div class="sceneSettingsMain">
        <div
          class="sceneSettingsScroller"
          ref={sceneScroller}
          role="region"
          aria-label="Scene settings editor"
          tabIndex={0}
          data-wheel-scroll-surface="scene-settings"
        >
          <Show when={props.activeSurface === "contents"}>
            <Show when={props.running}>
              <section class="sceneSettingsSection sceneContentsSurface sceneRuntimeSurface">
                <PaneSection name="live" title="Runtime controls">
                  <div class="sceneRuntimeControls" data-scene-settings-live-controls>
                    <CueLiveModifierStrip
                      cue={props.cue}
                      liveStates={props.liveStates}
                      onSetCueLiveModifier={props.onSetLiveModifier}
                      onClearCueLiveModifier={props.onClearLiveModifier}
                    />
                  </div>
                </PaneSection>
              </section>
            </Show>
            <section class="sceneSettingsSection sceneContentsSurface" data-scene-contents>
              <PaneSection name="timing" title="Timing">
                <SceneTimingBar
                  preWaitMs={props.draft.pre_wait_ms}
                  fadeMs={props.draft.fade_ms}
                  beats={authoredBeatsInvalid() ? null : props.draft.authored_beats}
                  bpm={props.bpm}
                />
                {/* In playing order, under the bar that draws them. */}
                <div class="sceneTimingFields">
                  <label class="sceneTimingField">
                    <span title="Time before the fade starts">Wait ms</span>
                    <input
                      type="number"
                      class="tabularNums"
                      data-scene-property="pre-wait-ms"
                      min="0"
                      step="10"
                      value={displayNumber(props.draft.pre_wait_ms, 0)}
                      onInput={(event) => props.onDraft({
                        pre_wait_ms: Number(event.currentTarget.value),
                      })}
                      onChange={() => commitMetadata()}
                      onKeyDown={commitOnEnter}
                      onBlur={(event) => {
                        event.currentTarget.value = displayNumber(props.draft.pre_wait_ms, 0);
                        commitMetadata();
                      }}
                    />
                  </label>
                  <label class="sceneTimingField">
                    <span title="Fade in / out (ms)">Fade ms</span>
                    <input
                      type="number"
                      class="tabularNums"
                      data-scene-property="fade-ms"
                      min="0"
                      step="10"
                      value={displayNumber(props.draft.fade_ms, 0)}
                      onInput={(event) => props.onDraft({ fade_ms: Number(event.currentTarget.value) })}
                      onChange={() => commitMetadata()}
                      onKeyDown={commitOnEnter}
                      onBlur={(event) => {
                        event.currentTarget.value = displayNumber(props.draft.fade_ms, 0);
                        commitMetadata();
                      }}
                    />
                  </label>
                  <label class="sceneTimingField">
                    <span title="Duration (beats)">Beats</span>
                    <input
                      type="number"
                      class="tabularNums"
                      data-scene-property="authored-beats"
                      min="0.25"
                      max="1024"
                      step="0.25"
                      placeholder="Auto"
                      aria-invalid={authoredBeatsInvalid()}
                      value={displayNumber(props.draft.authored_beats, 3)}
                      onInput={(event) => props.onDraft({
                        authored_beats: optionalNumber(event.currentTarget.value),
                      })}
                      onChange={() => commitMetadata()}
                      onKeyDown={commitOnEnter}
                      onBlur={(event) => {
                        event.currentTarget.value = displayNumber(props.draft.authored_beats, 3);
                        commitMetadata();
                      }}
                    />
                  </label>
                  <label class="sceneTimingField">
                    <span title="Play the next scene after this time">Follow ms</span>
                    <input
                      type="number"
                      class="tabularNums"
                      data-scene-property="follow-ms"
                      min="0"
                      step="10"
                      placeholder="No follow"
                      value={displayNumber(props.draft.follow_ms, 0)}
                      onInput={(event) => props.onDraft({
                        follow_ms: optionalNumber(event.currentTarget.value),
                      })}
                      onChange={() => commitMetadata()}
                      onKeyDown={commitOnEnter}
                      onBlur={(event) => {
                        event.currentTarget.value = displayNumber(props.draft.follow_ms, 0);
                        commitMetadata();
                      }}
                    />
                  </label>
                </div>
                <Show when={authoredBeatsInvalid()}>
                  <small class="scenePropError">Use 0.25 to 1024.</small>
                </Show>
              </PaneSection>
              <PaneSection name="color" title="Identity color">
                <div class="sceneColorRow">
                  <For each={sceneColorPresets}>
                    {(color) => (
                      <button
                        type="button"
                        class="sceneColorPreset"
                        style={{ "--preset": color }}
                        aria-label={`Set scene color ${color}`}
                        aria-pressed={props.cue.color?.toLowerCase() === color}
                        onClick={() => void props.onSetColor(color)}
                      />
                    )}
                  </For>
                  <input
                    type="color"
                    value={props.cue.color ?? "#6d7880"}
                    data-cue-color-input={props.cue.id}
                    aria-label="Scene identity color"
                    title="Other color"
                    onChange={(event) => void props.onSetColor(event.currentTarget.value)}
                  />
                  <button
                    type="button"
                    class="scenePropGhostButton"
                    disabled={!props.cue.color}
                    aria-label="Clear color"
                    title="Clear color"
                    onClick={() => void props.onSetColor(null)}
                  >
                    <span aria-hidden="true" data-no-localize>×</span>
                  </button>
                </div>
              </PaneSection>
            </section>
          </Show>

          <Show when={props.activeSurface === "fx"}>
            {/* Daslight lists a scene's FX as headed sections and opens the
                chosen one in place; creation and rack actions live in the
                toolbar under the list. Rows are positional (Index) so a
                snapshot refresh never remounts the open editor and its draft. */}
            <ol class="sceneFxList" data-scene-fx-list aria-label="Cue-owned FX list">
              <Index each={props.effects}>
                {(effect, index) => {
                  const open = () => effect().id === props.selectedEffectId;
                  return (
                    <li
                      class="sceneFxItem"
                      classList={{ active: open(), bypassed: !effect().enabled }}
                      data-scene-owned-effect={effect().id}
                      data-scene-owned-effect-type={effect().effect_type}
                      data-scene-owned-effect-enabled={effect().enabled ? "true" : "false"}
                    >
                      <div class="sceneFxItemHeader">
                        <button
                          type="button"
                          class="sceneFxItemToggle"
                          aria-expanded={open()}
                          aria-pressed={open()}
                          onClick={() => {
                            props.onSelectEffect(effect().id);
                            returnToFxEditor();
                          }}
                        >
                          <span class="sceneFxItemCaret" aria-hidden="true" data-no-localize>{open() ? "▾" : "▸"}</span>
                          <span class="sceneFxItemFamily">{effectFamilyLabel(effect().effect_type)}</span>
                          <strong data-no-localize title={effect().label}>{effect().label}</strong>
                        </button>
                        <label
                          class="sceneFxItemEnable"
                          title={effect().enabled ? "Bypass this FX" : "Enable this FX"}
                        >
                          <input
                            type="checkbox"
                            checked={effect().enabled}
                            aria-label={`${effect().enabled ? "Bypass" : "Enable"} FX ${index + 1}`}
                            onChange={(event) => void props.onSetEffectEnabled(
                              effect().id,
                              event.currentTarget.checked,
                            )}
                          />
                          <span>{effect().enabled ? "On" : "Off"}</span>
                        </label>
                      </div>
                      <Show when={open() && selectedEffect()}>
                        <div class="sceneFxItemBody">
                          <details
                            class="sceneFxTargetsDisclosure"
                            data-scene-fx-controls
                            data-scene-fx-disclosure="targets"
                            open={openFxDisclosure() === "targets"}
                            onToggle={(event) => onFxDisclosureToggle("targets", event.currentTarget.open)}
                          >
                            <summary>
                              <strong>Targets</strong>
                              <span data-scene-fx-target-summary data-no-localize title={props.editor.target.summary}>{props.editor.target.summary}</span>
                            </summary>
                            <div class="sceneFxDisclosureBody">
                              <SceneEffectTargetEditor {...props.editor.target} />
                              <section class="sceneFxChannels" data-scene-fx-channels aria-label="FX channels">
                                <h4 class="sceneFxStepTitle" data-fx-step="2">Channels to move</h4>
                                <Show when={props.editor.effectType === "Color"}>
                                  <p class="sceneFxChannelNote">Whole-fixture colour: every patched colour channel moves together. To move only some channels, such as Green and Blue, use VALUE FX.</p>
                                </Show>
                                <Show when={props.editor.effectType === "ColorMapping"}>
                                  <p class="sceneFxChannelNote">Colour output drives each fixture's whole colour. Set Output mode to Feature below to choose channels.</p>
                                </Show>
                                <Show when={props.editor.effectType === "Move"}>
                                  <p class="sceneFxChannelNote">Pan and Tilt of fixtures with paired Pan/Tilt.</p>
                                </Show>
                                <Show when={props.editor.effectType === "Chaser"}>
                                  <p class="sceneFxChannelNote">Choose the chaser's channels under Features in the chaser settings below.</p>
                                </Show>
                                <Show
                                  when={["Lfo", "PositionWave"].includes(props.editor.effectType) && !props.editor.target.readOnly}
                                >
                                  <label class="sceneSettingsAttribute">
                                    Attribute
                                    <select
                                      data-scene-property="effect-attribute"
                                      value={props.editor.attribute}
                                      disabled={props.editor.attributeOptions.length === 0}
                                      onInput={(event) => props.editor.onAttribute(event.currentTarget.value)}
                                    >
                                      <For each={props.editor.attributeOptions}>
                                        {(attribute) => <option value={attribute}>{attribute}</option>}
                                      </For>
                                    </select>
                                  </label>
                                </Show>
                                <Show when={["Value", "Curve", "Mapping"].includes(props.editor.effectType)}>
                                  <EffectFeatureEditorPanel {...props.editor.features} />
                                </Show>
                              </section>
                            </div>
                          </details>
                          <section
                            class="sceneSettingsSection sceneFxEditor"
                            data-scene-settings-effect-editor={props.editor.effectType}
                            aria-label={effectTypeLabel(props.editor.effectType)}
                          >
                            <Show when={props.editor.effectType === "Lfo" && props.editor.daslightCustomCurve.source}>
                              <DaslightCustomCurvePanel {...props.editor.daslightCustomCurve} />
                            </Show>
                            <Show when={props.editor.effectType === "Lfo" && props.editor.lfo}>
                              {(lfo) => <LfoEffectEditorPanel {...lfo()} />}
                            </Show>
                            <Show when={props.editor.effectType === "Color"}>
                              <ColorEffectEditorPanel
                                {...props.editor.color}
                                library={<FxColorPaletteLibraryPanel {...props.editor.palette} />}
                              />
                            </Show>
                            <Show when={props.editor.effectType === "Chaser"}>
                              <ChaserEffectEditorPanel {...props.editor.chaser} />
                            </Show>
                            <Show when={props.editor.effectType === "Move"}>
                              <MoveEffectEditorPanel {...props.editor.move} />
                            </Show>
                            <Show when={props.editor.effectType === "Value"}>
                              <ValueEffectEditorPanel {...props.editor.value} />
                            </Show>
                            <Show when={props.editor.effectType === "Curve"}>
                              <CurveEffectEditorPanel {...props.editor.curve} />
                            </Show>
                            <Show when={props.editor.effectType === "Mapping"}>
                              <MappingEffectEditorPanel {...props.editor.mapping} />
                            </Show>
                            <Show when={props.editor.effectType === "ColorMapping"}>
                              <ColorMappingEffectEditorPanel {...props.editor.colorMapping} />
                            </Show>
                            <Show when={props.editor.palette.effectType !== "Color"}>
                              <FxColorPaletteLibraryPanel {...props.editor.palette} />
                            </Show>
                            <EffectActionControlsPanel {...props.editor.action} />
                          </section>
                        </div>
                      </Show>
                    </li>
                  );
                }}
              </Index>
            </ol>
            <Show when={props.effects.length === 0}>
              <p class="sceneSettingsEmpty textPretty">No FX in this scene. Add one with + FX.</p>
            </Show>
          </Show>

          <Show when={props.activeSurface === "settings"}>
            <section class="sceneSettingsSection sceneAdvancedSurface" data-scene-advanced-settings>
              <PaneSection name="playback" title="Playback">
                <label class="scenePropRow">
                  <span>Recall mode</span>
                  <select
                    value={props.draft.recall_mode}
                    onInput={(event) => commitMetadata({
                      recall_mode: event.currentTarget.value as CueMetadataDraft["recall_mode"],
                    })}
                  >
                    <option value="Coexist">Coexist</option>
                    <option value="ReplaceGroup">Replace group</option>
                  </select>
                </label>
                <label class="scenePropToggleRow">
                  <span>Tracking<small>Values stay until a later scene changes them</small></span>
                  <input
                    type="checkbox"
                    checked={props.draft.tracking}
                    onChange={(event) => commitMetadata({ tracking: event.currentTarget.checked })}
                  />
                </label>
                <label class="scenePropToggleRow">
                  <span>Mark<small>Move fixtures into place while they are dark</small></span>
                  <input
                    type="checkbox"
                    checked={props.draft.mark}
                    onChange={(event) => commitMetadata({ mark: event.currentTarget.checked })}
                  />
                </label>
                <label class="scenePropToggleRow">
                  <span>Flash mode<small>Plays only while its button is held</small></span>
                  <input
                    type="checkbox"
                    checked={props.cue.live_modifiers?.flash ?? false}
                    data-cue-live-defaults-flash={props.cue.id}
                    onChange={(event) => setLiveModifierDefault({ flash: event.currentTarget.checked })}
                  />
                </label>
                <details class="scenePropDisclosure" data-cue-live-defaults={props.cue.id}>
                  <summary>
                    <span>Live modifier defaults</span>
                    <small>{hasCustomLiveDefaults() ? "Custom" : "Default"}</small>
                  </summary>
                  <div class="scenePropDisclosureBody">
                    <label class="scenePropRow">
                      <span>Speed</span>
                      <input
                        type="number"
                        class="tabularNums"
                        min="0.05"
                        max="20"
                        step="0.05"
                        value={authoredCueLiveModifier(props.cue).speed}
                        data-cue-live-defaults-speed={props.cue.id}
                        aria-label={`Default live speed for ${props.cue.label}`}
                        onChange={(event) => setLiveModifierDefault({ speed: Number(event.currentTarget.value) })}
                        onKeyDown={commitOnEnter}
                      />
                    </label>
                    <label class="scenePropRow">
                      <span>Size</span>
                      <input
                        type="number"
                        class="tabularNums"
                        min="0"
                        max={CUE_LIVE_MODIFIER_SIZE_MAX}
                        step="0.05"
                        value={authoredCueLiveModifier(props.cue).size}
                        data-cue-live-defaults-size={props.cue.id}
                        aria-label={`Default live size for ${props.cue.label}`}
                        onChange={(event) => setLiveModifierDefault({ size: Number(event.currentTarget.value) })}
                        onKeyDown={commitOnEnter}
                      />
                    </label>
                    <label class="scenePropRow">
                      <span>Phase</span>
                      <input
                        type="number"
                        class="tabularNums"
                        min="0"
                        max="1"
                        step="0.01"
                        value={authoredCueLiveModifier(props.cue).phase}
                        data-cue-live-defaults-phase={props.cue.id}
                        aria-label={`Default live phase for ${props.cue.label}`}
                        onChange={(event) => setLiveModifierDefault({ phase: Number(event.currentTarget.value) })}
                        onKeyDown={commitOnEnter}
                      />
                    </label>
                    <label class="scenePropRow">
                      <span>Direction</span>
                      <select
                        value={authoredCueLiveModifier(props.cue).direction ?? "Authored"}
                        data-cue-live-defaults-direction={props.cue.id}
                        aria-label={`Default live direction for ${props.cue.label}`}
                        onInput={(event) => setLiveModifierDefault({
                          direction: event.currentTarget.value as CueLiveDirection,
                        })}
                      >
                        <option value="Authored">Authored</option>
                        <option value="Forward">Forward</option>
                        <option value="Reverse">Reverse</option>
                        <option value="Bounce">Bounce</option>
                      </select>
                    </label>
                    <label class="scenePropRow">
                      <span>Segment</span>
                      <select
                        value={authoredCueLiveModifier(props.cue).segment ?? 0}
                        disabled={(props.cue.steps?.length ?? 0) === 0}
                        data-cue-live-defaults-segment={props.cue.id}
                        aria-label={`Default live segment for ${props.cue.label}`}
                        onInput={(event) => setLiveModifierDefault({ segment: Number(event.currentTarget.value) })}
                      >
                        <option value="0">Auto segment</option>
                        <For each={props.cue.steps ?? []}>
                          {(_, index) => <option value={index() + 1}>Segment {index() + 1}</option>}
                        </For>
                      </select>
                    </label>
                    <div class="scenePropDisclosureFooter">
                      <button
                        type="button"
                        class="scenePropGhostButton"
                        disabled={!props.cue.live_modifiers}
                        data-cue-live-defaults-clear={props.cue.id}
                        title="Clear live modifier defaults"
                        aria-label={`Clear live modifier defaults for ${props.cue.label}`}
                        onClick={() => void props.onSetLiveModifierDefaults(props.cue.id, null)}
                      >
                        Reset
                      </button>
                    </div>
                  </div>
                </details>
              </PaneSection>
              <PaneSection name="place" title="Location">
                <label class="scenePropRow">
                  <span>Bank</span>
                  <select
                    value={props.cue.cue_list_id}
                    onInput={(event) => void props.onSetCueList(Number(event.currentTarget.value))}
                  >
                    <For each={stableCueLists}>
                      {(cueList) => <option data-no-localize value={cueList.id}>{cueList.label}</option>}
                    </For>
                  </select>
                </label>
                <label class="scenePropRow">
                  <span>Group</span>
                  <select
                    value={props.draft.group_id ?? ""}
                    onInput={(event) => commitMetadata({
                      group_id: event.currentTarget.value || null,
                    })}
                  >
                    <option value="">Show (ungrouped)</option>
                    <Show when={props.draft.group_id && !props.groupIds.includes(props.draft.group_id!)}>
                      <option data-no-localize value={props.draft.group_id!}>{props.draft.group_id}</option>
                    </Show>
                    <For each={props.groupIds}>
                      {(groupId) => <option data-no-localize value={groupId}>{groupId}</option>}
                    </For>
                  </select>
                </label>
                <label class="scenePropRow">
                  <span>Cue number</span>
                  <input
                    class="tabularNums"
                    value={props.draft.cue_number}
                    onInput={(event) => props.onDraft({ cue_number: event.currentTarget.value })}
                    onChange={() => commitMetadata()}
                    onKeyDown={commitOnEnter}
                    onBlur={() => commitMetadata()}
                  />
                </label>
              </PaneSection>
              <PaneSection name="notes" title="Notes">
                <label class="scenePropNotesRow">
                  <span class="srOnly">Notes</span>
                  <textarea
                    rows="3"
                    maxlength="500"
                    value={props.draft.notes}
                    onInput={(event) => props.onDraft({ notes: event.currentTarget.value })}
                    onChange={() => commitMetadata()}
                    onBlur={() => commitMetadata()}
                  />
                </label>
              </PaneSection>
            </section>
          </Show>

          <Show when={props.activeSurface === "details"}>
            <section class="sceneSettingsSection sceneDetailsSurface" data-scene-details>
              {props.details}
            </section>
          </Show>
        </div>

        <Show when={props.activeSurface === "fx"}>
          <div
            class="sceneFxToolbar"
            role="toolbar"
            aria-label="Cue-owned FX rack actions"
            data-scene-fx-toolbar
          >
            <details
              ref={addMenu}
              class="sceneFxAddMenu sceneFxChooserSection"
              data-scene-fx-chooser
              data-scene-fx-disclosure="add"
              open={openFxDisclosure() === "add"}
              onToggle={(event) => onFxDisclosureToggle("add", event.currentTarget.open)}
            >
              <summary title="Add an FX to this scene">
                <strong>+ FX</strong>
              </summary>
              <div class="sceneFxDisclosureBody sceneFxAddMenuBody">
                <EffectFamilyChooser
                  activeFamily={props.activeFamily}
                  onSelectFamily={addSceneFx}
                  disabledFamilies={{ "MOVE FX": !props.moveFxEnabled }}
                  labelFor={addMenuLabel}
                />
              </div>
            </details>
            <ToolbarButton
              action="remove"
              label="Remove FX"
              disabled={!selectedEffect()}
              onClick={() => void props.onRemoveEffect(props.selectedEffectId!)}
              path="M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13M10 11v6M14 11v6"
            />
            <ToolbarButton
              action="move-up"
              label="Move up"
              disabled={selectedEffectIndex() <= 0}
              onClick={() => void props.onMoveEffect(props.selectedEffectId!, -1)}
              path="M12 19V5M6 11l6-6 6 6"
            />
            <ToolbarButton
              action="move-down"
              label="Move down"
              disabled={selectedEffectIndex() < 0 || selectedEffectIndex() >= props.effects.length - 1}
              onClick={() => void props.onMoveEffect(props.selectedEffectId!, 1)}
              path="M12 5v14M6 13l6 6 6-6"
            />
            <ToolbarButton
              action="duplicate"
              label={selectedEffect() && !selectedEffect()?.params
                ? "Linked project FX must be made cue-owned before duplication"
                : "Duplicate FX"}
              disabled={!selectedEffect()?.params}
              onClick={() => void props.onDuplicateEffect(props.selectedEffectId!)}
              path="M8 8h11v11H8zM5 16V5h11"
            />
          </div>
        </Show>
        </div>

        <nav class="sceneSettingsSurfaceRail" aria-label="シーン設定の表示切替">
          <button
            type="button"
            classList={{ active: props.activeSurface === "contents" }}
            aria-label="コンテンツ面を表示"
            title="コンテンツ"
            aria-pressed={props.activeSurface === "contents"}
            data-scene-settings-surface-control="contents"
            onClick={() => props.onSurface("contents")}
          >
            <SurfaceIcon surface="contents" />
            <span class="sceneSettingsSurfaceRailLabel">Scene</span>
          </button>
          <button
            type="button"
            classList={{ active: props.activeSurface === "fx" }}
            aria-label="FX面を表示"
            title="FX面"
            aria-pressed={props.activeSurface === "fx"}
            data-scene-settings-surface-control="fx"
            onClick={() => props.onSurface("fx")}
          >
            <SurfaceIcon surface="fx" />
            <span class="sceneSettingsSurfaceRailLabel">FX</span>
          </button>
          <button
            type="button"
            classList={{ active: props.activeSurface === "settings" }}
            aria-label="設定面を表示"
            title="設定"
            aria-pressed={props.activeSurface === "settings"}
            data-scene-settings-surface-control="settings"
            onClick={() => props.onSurface("settings")}
          >
            <SurfaceIcon surface="settings" />
            <span class="sceneSettingsSurfaceRailLabel">Props</span>
          </button>
          <button
            type="button"
            classList={{ active: props.activeSurface === "details" }}
            aria-label="キュー詳細面を表示"
            title="キュー詳細"
            aria-pressed={props.activeSurface === "details"}
            data-scene-settings-surface-control="details"
            data-scene-settings-edit-source
            onClick={props.onEditSource}
          >
            <SurfaceIcon surface="details" />
            <span class="sceneSettingsSurfaceRailLabel">Cue</span>
          </button>
        </nav>
      </div>
    </section>
  );
}
