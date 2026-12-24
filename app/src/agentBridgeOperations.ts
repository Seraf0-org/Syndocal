import type { DmxUniverseTablePlan } from "./dmxUniverseTable";
import type { ProjectAuthorityToken } from "./projectAuthority";
import type { SoundLink } from "./soundLinks";
import type {
  AutoLightingAction, AutoLightingConfig, AutoLightingSnapshot, AutoVjConfig, DmxOutputConfig, EngineSnapshot, LiveAudioInputDeviceSummary,
  LiveAudioInputStatus, LtcInputDeviceSummary, LtcInputStatus, MidiControlMapping, MidiInputSummary, MidiOutputSummary,
  MtcOutputFrameRate, MtcOutputStatus, OperatorLockMode, OscControlMapping, SerialPortSummary, UsbDmxUniversesStatus,
  VideoBlendMode, VideoGenerator, VideoLayerState,
} from "./types";

export type AgentFixtureTarget = { fixtureId: number } | { groupId: string };
export interface AgentSceneRequest {
  label: string;
  cueListId: number;
  fadeMs: number;
  /** A group stores only that group. */
  scope: "all" | "lighting" | "video" | { groupId: string };
}

/**
 * Desk actions an external agent may request. Every entry is the function the
 * on-screen control calls, so ownership, leases, project fences and operator
 * lock keep applying. `false` or `null` means the desk refused the action.
 */
export interface AgentOperatorDesk {
  project(): ProjectAuthorityToken;
  operatorLock(): OperatorLockMode | null;
  message(): string;
  snapshot(): EngineSnapshot;
  refreshSnapshot(): Promise<unknown>;
  inputs(): {
    serialPorts: SerialPortSummary[];
    usbDmx: UsbDmxUniversesStatus | null;
    midiInputs: MidiInputSummary[];
    midiOutputs: MidiOutputSummary[];
    midiControlConnected: boolean;
    midiFeedbackConnected: boolean;
    midiMappingCount: number;
    oscRunning: boolean;
    oscBindIp: string;
    oscPort: number;
    oscMappingCount: number;
  };
  /** `status` is null while it is not known. */
  audioInput(): { backend: string; deviceId: string; devices: LiveAudioInputDeviceSummary[]; status: LiveAudioInputStatus | null };
  refreshAudioInputs(): Promise<unknown>;
  /** `null` keeps the selected input. */
  startAudioInput(deviceId: string | null): Promise<unknown>;
  stopAudioInput(): Promise<unknown>;
  /** The stored settings, or the suggested ones while it has never been set up. */
  autoLighting(): AutoLightingSnapshot;
  configureAutoLighting(config: AutoLightingConfig): Promise<boolean>;
  controlAutoLighting(action: AutoLightingAction): Promise<boolean>;
  configureAutoVj(config: AutoVjConfig): Promise<unknown>;
  armAutoVj(armed: boolean): Promise<unknown>;
  holdAutoVj(hold: boolean): Promise<unknown>;
  soundLinks(): { id: number; enabled: boolean; link: SoundLink }[];
  addSoundLink(link: SoundLink): Promise<unknown>;
  enableSoundLink(graphId: number, enabled: boolean): Promise<unknown>;
  removeSoundLink(graphId: number): Promise<unknown>;
  setBpm(bpm: number): Promise<unknown>;
  tapBpm(): Promise<boolean>;
  midiMappings(): MidiControlMapping[];
  oscMappings(): OscControlMapping[];
  /** Stored with the project before it resolves true; undone when that fails. */
  changeMidiMappings(next: MidiControlMapping[]): Promise<boolean>;
  changeOscMappings(next: OscControlMapping[]): Promise<boolean>;
  /** Faders currently write into a scene instead of the live light. */
  editingScene(): boolean;
  setLight(target: AgentFixtureTarget, attribute: string, value: number): Promise<boolean>;
  setFixtureFlag(target: AgentFixtureTarget, flag: "highlight" | "solo" | "park", enabled: boolean): Promise<unknown>;
  clearFixtureFlags(): Promise<unknown>;
  createScene(request: AgentSceneRequest): Promise<number | null>;
  overwriteScene(cueId: number, scope: AgentSceneRequest["scope"]): Promise<boolean>;
  setSceneDetails(cueId: number, details: { label?: string; fade_ms?: number }): Promise<boolean>;
  /** Without a Bank it steps the way GO and Back do. */
  stepScene(direction: "next" | "previous", cueListId: number | null): Promise<boolean>;
  timecode(): Promise<{ ltc: LtcInputStatus; ltcDevices: LtcInputDeviceSummary[]; mtc: MtcOutputStatus }>;
  startLtc(deviceName: string | null, channelIndex: number): Promise<LtcInputStatus | null>;
  stopLtc(): Promise<LtcInputStatus | null>;
  startMtc(output: MidiOutputSummary, frameRate: MtcOutputFrameRate): Promise<MtcOutputStatus | null>;
  stopMtc(): Promise<MtcOutputStatus | null>;
  videoDesk(): { deckA: number | null; deckB: number | null; mix: number; recording: unknown; clipRuntime: unknown; windows: unknown };
  networkRoutes(): DmxOutputConfig[];
  usbRows(): DmxUniverseTablePlan["usb"];
  refreshDmx(): Promise<unknown>;
  /** Throws when the plan would be refused, before any output changes. */
  validateUniverses(plan: DmxUniverseTablePlan): void;
  applyUniverses(plan: DmxUniverseTablePlan): Promise<unknown>;
  refreshMidi(): Promise<unknown>;
  connectMidiControl(inputIndex: number): Promise<unknown>;
  disconnectMidiControl(): Promise<unknown>;
  connectMidiFeedback(outputIndex: number): Promise<unknown>;
  disconnectMidiFeedback(): Promise<unknown>;
  startOsc(bindIp: string, port: number): Promise<unknown>;
  stopOsc(): Promise<unknown>;
  triggerCue(cueId: number): Promise<boolean>;
  releaseCue(cueId: number): Promise<boolean>;
  selectTimeline(timelineId: number, play: boolean): Promise<unknown>;
  seekTimeline(positionMs: number): Promise<boolean>;
  stopClip(layerId: number, fadeMs: number): Promise<boolean>;
  assignDeck(deck: "A" | "B", layerId: number): void;
  launchDeck(deck: "A" | "B"): Promise<boolean>;
  mixDecks(mix: number): Promise<boolean>;
  createSlot(layerId: number, mediaAssetId: number): Promise<unknown>;
  assignSlot(layerId: number, slotId: number, mediaAssetId: number): Promise<unknown>;
  removeSlot(layerId: number, slotId: number): Promise<unknown>;
  launchSlot(layerId: number, slotId: number, crossfadeMs: number): Promise<unknown>;
  queueSlot(layerId: number, slotId: number): Promise<unknown>;
  cancelQueuedSlot(layerId: number): Promise<unknown>;
  seekSlot(layerId: number, positionMs: number): Promise<unknown>;
  addCuePoint(layerId: number, positionMs: number): Promise<unknown>;
  removeCuePoint(layerId: number, positionMs: number): Promise<unknown>;
  jumpCuePoint(layerId: number, index: number): Promise<boolean>;
  setLayerState(layerId: number, state: VideoLayerState): Promise<unknown>;
  setLayerBlend(layerId: number, blend: VideoBlendMode): Promise<unknown>;
  setLayerLabel(layerId: number, label: string): Promise<unknown>;
  moveLayer(layerId: number, delta: -1 | 1): Promise<unknown>;
  removeLayer(layerId: number): Promise<unknown>;
  duplicateLayer(layer: { id: number; label: string }): Promise<unknown>;
  addGeneratorLayer(label: string, generator: VideoGenerator): Promise<unknown>;
  importMedia(paths: string[]): Promise<unknown>;
  addMediaLayers(kind: "File" | "StillImage", paths: string[]): Promise<unknown>;
  addComposition(label: string, layerIds: number[]): Promise<unknown>;
  removeComposition(compositionId: number): Promise<unknown>;
  setCompositionLayers(compositionId: number, layerIds: number[]): Promise<unknown>;
  startRecording(outputId: number, path: string, includeAudio: boolean): Promise<{ active: boolean } | null>;
  stopRecording(): Promise<{ active: boolean; last_error?: string | null } | null>;
}

type Check<T> = (value: unknown, name: string) => T;
const reject = (name: string, expected: string): never => { throw new Error(`args.${name} must be ${expected}.`); };
const integer = (min: number, max = Number.MAX_SAFE_INTEGER): Check<number> => (value, name) =>
  Number.isSafeInteger(value) && (value as number) >= min && (value as number) <= max
    ? value as number : reject(name, `an integer from ${min} to ${max}`);
const id = integer(1);
const ms = integer(0, 24 * 60 * 60 * 1000);
const unit: Check<number> = (value, name) => typeof value === "number" && value >= 0 && value <= 1
  ? value : reject(name, "a number from 0 to 1");
const flag: Check<boolean> = (value, name) => typeof value === "boolean" ? value : reject(name, "true or false");
const text = (max: number): Check<string> => (value, name) =>
  typeof value === "string" && value.trim().length > 0 && value.length <= max && !value.includes("\0")
    ? value.trim() : reject(name, `text of 1 to ${max} characters`);
const oneOf = <T extends string>(...choices: T[]): Check<T> => (value, name) =>
  choices.includes(value as T) ? value as T : reject(name, `one of ${choices.join(", ")}`);
const absolutePath: Check<string> = (value, name) => {
  const path = text(4096)(value, name);
  // No network or device path: opening one would make this machine contact a host the client chose.
  return /^(?:[A-Za-z]:[\\/]|\/(?![\\/]))/.test(path) ? path : reject(name, "an absolute path on a local drive");
};
const listOf = <T>(check: Check<T>, min: number, max: number): Check<T[]> => (value, name) =>
  Array.isArray(value) && value.length >= min && value.length <= max
    ? value.map((entry, index) => check(entry, `${name}[${index}]`)) : reject(name, `a list of ${min} to ${max} entries`);
const optional = <T>(check: Check<T>, fallback: T): Check<T> => (value, name) => value === undefined ? fallback : check(value, name);
const record = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null && !Array.isArray(value);
const object = <T extends Record<string, unknown>>(shape: { [K in keyof T]: Check<T[K]> }): Check<T> => (value, name) => {
  if (!record(value)) return reject(name, "an object");
  const unknown = Object.keys(value).find((key) => !Object.hasOwn(shape, key));
  if (unknown !== undefined) return reject(`${name}.${unknown}`, "left out: it is not a known field");
  return Object.fromEntries(Object.keys(shape).map((key) => [key, shape[key](value[key], `${name}.${key}`)])) as T;
};
const color = listOf(unit, 4, 4) as unknown as Check<[number, number, number, number]>;
const finite: Check<number> = (value, name) => typeof value === "number" && Number.isFinite(value) ? value : reject(name, "a finite number");
const generator: Check<VideoGenerator> = (value, name) => {
  if (!record(value) || Object.keys(value).length !== 1) return reject(name, "one of Solid, LinearGradient or Noise");
  if (Object.hasOwn(value, "Solid")) return { Solid: object({ color })(value.Solid, `${name}.Solid`) };
  if (Object.hasOwn(value, "LinearGradient")) return {
    LinearGradient: object({ color_a: color, color_b: color, angle_degrees: finite })(value.LinearGradient, `${name}.LinearGradient`),
  };
  if (Object.hasOwn(value, "Noise")) return {
    Noise: object({ seed: integer(0, 0xffff_ffff), scale: finite, speed: finite, color_a: color, color_b: color })(value.Noise, `${name}.Noise`),
  };
  return reject(name, "one of Solid, LinearGradient or Noise");
};

const layerOf = (desk: AgentOperatorDesk, layerId: number) => desk.snapshot().video.layers.find((layer) => layer.id === layerId);
const requireLayer = (desk: AgentOperatorDesk, layerId: number) => {
  const layer = layerOf(desk, layerId);
  if (!layer) throw new Error(`Video layer ${layerId} does not exist.`);
  return layer;
};
const requireSlot = (desk: AgentOperatorDesk, layerId: number, slotId: number) => {
  if (!requireLayer(desk, layerId).clip_slots?.some((slot) => slot.id === slotId)) throw new Error(`Clip slot ${slotId} does not exist on layer ${layerId}.`);
};
const requireAsset = (desk: AgentOperatorDesk, assetId: number) => {
  if (!desk.snapshot().video.media_assets.some((asset) => asset.id === assetId)) throw new Error(`Media asset ${assetId} does not exist.`);
};
const requireComposition = (desk: AgentOperatorDesk, compositionId: number) => {
  if (!desk.snapshot().video.compositions.some((item) => item.id === compositionId)) throw new Error(`Composition ${compositionId} does not exist.`);
};
const sameIds = (a: readonly number[] | undefined, b: readonly number[]) => a?.length === b.length && a.every((value, index) => value === b[index]);

/** A device by list index, exact name, or a name fragment that matches only one. */
const pickDevice = (devices: { index: number; name: string }[], wanted: number | string, kind: string) => {
  const matches = typeof wanted === "number" ? devices.filter((device) => device.index === wanted)
    : devices.some((device) => device.name === wanted) ? devices.filter((device) => device.name === wanted)
    : devices.filter((device) => device.name.toLowerCase().includes(wanted.toLowerCase()));
  if (matches.length === 1) return matches[0].index;
  throw new Error(`${matches.length === 0 ? "No" : "More than one"} ${kind} matches ${wanted}. Available: ${devices.map((device) => `${device.index} ${device.name}`).join(", ") || "none"}.`);
};
const device: Check<number | string> = (value, name) => typeof value === "number" ? integer(0, 4096)(value, name) : text(256)(value, name);

const requireScene = (desk: AgentOperatorDesk, cueId: number) => {
  const cue = desk.snapshot().cues.find((candidate) => candidate.id === cueId);
  if (!cue) throw new Error(`Scene ${cueId} does not exist.`);
  return cue;
};
const requireBank = (desk: AgentOperatorDesk, cueListId: number) => {
  if (!desk.snapshot().cue_lists.some((list) => list.id === cueListId)) throw new Error(`Bank ${cueListId} does not exist.`);
};
const groupMembers = (desk: AgentOperatorDesk, groupId: string) => {
  const members = desk.snapshot().fixtures.filter((fixture) => fixture.group_ids.includes(groupId));
  if (members.length === 0) throw new Error(`Fixture group ${groupId} does not exist.`);
  return members;
};
/** The one fixture or group an operation names, with its fixtures. */
const fixtureTarget = (desk: AgentOperatorDesk, a: Args) => {
  if ((a.fixtureId === null) === (a.groupId === null)) throw new Error("Give args.fixtureId or args.groupId, not both.");
  if (a.groupId !== null) return { target: { groupId: a.groupId as string }, members: groupMembers(desk, a.groupId) };
  const fixture = desk.snapshot().fixtures.find((candidate) => candidate.id === a.fixtureId);
  if (!fixture) throw new Error(`Fixture ${a.fixtureId} does not exist.`);
  return { target: { fixtureId: fixture.id }, members: [fixture] };
};
const requireAttribute = (members: EngineSnapshot["fixtures"], attribute: string) => {
  if (!members.every((fixture) => fixture.controls.some((control) => control.attribute === attribute))) {
    const available = members[0].controls.map((control) => control.attribute)
      .filter((name) => members.every((fixture) => fixture.controls.some((control) => control.attribute === name)));
    throw new Error(`${attribute} is not available on every fixture. Available: ${available.slice(0, 64).join(", ") || "none"}.`);
  }
};
const oneTarget = { fixtureId: optional<number | null>(id, null), groupId: optional<string | null>(text(256), null) };
const sceneScope = {
  scope: optional(oneOf("all", "lighting", "video"), "all" as const), groupId: optional<string | null>(text(256), null),
};
const sceneScopeOf = (desk: AgentOperatorDesk, a: Args): AgentSceneRequest["scope"] => {
  if (a.groupId === null) return a.scope;
  groupMembers(desk, a.groupId);
  return { groupId: a.groupId };
};

/** What each mapping action points at; actions that need more are learned on screen. */
const MAPPING_ACTIONS = {
  none: ["TriggerNextCue", "TriggerPreviousCue", "TimelinePlay", "LightingMaster", "SetBpm", "TapBpm", "CueFadePause",
    "Blackout", "AllBlackout", "VideoMaster", "VideoBlackout", "VideoTake"],
  scene: ["TriggerCue", "ToggleCue", "FlashCue"],
  fixture: ["FixtureAttribute", "FixtureHighlight", "FixtureSolo", "FixturePark"],
  group: ["GroupSubmaster", "GroupHighlight", "GroupSolo", "GroupPark"],
  layer: ["VideoPlay", "VideoLoop", "VideoLayerEnabled", "VideoLayerSolo", "VideoLayerStop", "VideoClipSlotTrigger"],
  output: ["VideoOutputEnabled", "VideoOutputOpacity", "VideoOutputBlackout"],
  graph: ["NodeGraphEnabled"],
} as const;
type MappingAction = typeof MAPPING_ACTIONS[keyof typeof MAPPING_ACTIONS][number];
const mappingArgs = {
  action: oneOf<MappingAction>(...Object.values(MAPPING_ACTIONS).flat()),
  targetId: optional<number | null>(id, null), groupId: optional<string | null>(text(256), null),
  attribute: optional<string | null>(text(256), null), clipSlotId: optional<number | null>(id, null),
  low: optional(unit, 0), high: optional(unit, 1),
};
const mappingTarget = (desk: AgentOperatorDesk, a: Args) => {
  const kind = (Object.keys(MAPPING_ACTIONS) as (keyof typeof MAPPING_ACTIONS)[])
    .find((candidate) => (MAPPING_ACTIONS[candidate] as readonly string[]).includes(a.action))!;
  const needs = (key: string, wanted: boolean) => {
    if ((a[key] !== null) !== wanted) throw new Error(`${a.action} ${wanted ? "needs" : "does not take"} args.${key}.`);
  };
  needs("targetId", kind !== "none" && kind !== "group");
  needs("groupId", kind === "group");
  needs("attribute", a.action === "FixtureAttribute");
  needs("clipSlotId", a.action === "VideoClipSlotTrigger");
  const { video, node_graphs } = desk.snapshot();
  if (kind === "scene") requireScene(desk, a.targetId);
  if (kind === "group") groupMembers(desk, a.groupId);
  if (kind === "fixture") {
    const { members } = fixtureTarget(desk, { fixtureId: a.targetId, groupId: null });
    if (a.attribute !== null) requireAttribute(members, a.attribute);
  }
  if (kind === "layer") requireLayer(desk, a.targetId);
  if (a.clipSlotId !== null) requireSlot(desk, a.targetId, a.clipSlotId);
  if (kind === "output" && !video.outputs.some((output) => output.id === a.targetId)) throw new Error(`Video output ${a.targetId} does not exist.`);
  if (kind === "graph" && !node_graphs.some((graph) => graph.id === a.targetId)) throw new Error(`Node graph ${a.targetId} does not exist.`);
  return {
    action: a.action as MappingAction, attribute: a.attribute, group_id: a.groupId,
    fixture_id: kind === "fixture" ? a.targetId : null, cue_id: kind === "scene" || kind === "graph" ? a.targetId : null,
    layer_id: kind === "layer" ? a.targetId : null, output_id: kind === "output" ? a.targetId : null,
    video_param: null, cue_point_index: null, duration_ms: null,
    ...(a.clipSlotId === null ? {} : { clip_slot_id: a.clipSlotId }), low: a.low, high: a.high,
  };
};
const requireMapping = (mappings: readonly { action: string }[], a: Args) => {
  if (mappings[a.index]?.action !== a.action) throw new Error(`Mapping ${a.index} is not ${a.action}. Read the inputs again.`);
};
const without = <T>(rows: readonly T[], index: number) => rows.filter((_, candidate) => candidate !== index);

const autoLightingKeys = {
  calm: "calm_cue_ids", normal: "normal_cue_ids", peak: "peak_cue_ids", beatsPerChange: "beats_per_change", fadeMs: "fade_ms",
  sensitivity: "sensitivity", excludedGroups: "excluded_group_ids", followTempo: "follow_tempo",
} as const;
const autoVjKeys = {
  layerIds: "eligible_layer_ids", beatsPerChange: "beats_per_change", transitionMs: "transition_ms",
  avoidRepeat: "avoid_immediate_repeat", rhythmSource: "rhythm_source",
} as const;
/** The current settings with the given arguments in place; an omitted one is kept. */
const withSettings = <T extends object>(current: T, keys: Record<string, string>, a: Args): T => {
  const given = Object.entries(keys).filter(([argument]) => a[argument] !== undefined);
  if (given.length === 0) throw new Error(`Give at least one of ${Object.keys(keys).map((key) => `args.${key}`).join(", ")}.`);
  return { ...current, ...Object.fromEntries(given.map(([argument, key]) => [key, a[argument]])) };
};
const maybe = <T>(check: Check<T>): Check<T | undefined> => optional<T | undefined>(check, undefined);
const includesSettings = (actual: object | undefined, wanted: object) => actual !== undefined && Object.entries(wanted)
  .every(([key, value]) => JSON.stringify((actual as Record<string, unknown>)[key]) === JSON.stringify(value));

const layerPatchKeys = {
  enabled: flag, solo: flag, opacity: unit, speed: finite, playing: flag, position_ms: ms,
  loop_enabled: flag, loop_start_ms: ms, loop_end_ms: ms,
} as const;
const nestedLayerKeys = ["transform", "color", "fx"] as const;
/** Merge a partial layer state; nested groups accept only fields the layer already has. */
const mergeLayerState = (current: VideoLayerState, patch: Record<string, unknown>): VideoLayerState => {
  const next = structuredClone(current) as unknown as Record<string, unknown>;
  for (const [key, value] of Object.entries(patch)) {
    if (Object.hasOwn(layerPatchKeys, key)) {
      next[key] = (layerPatchKeys[key as keyof typeof layerPatchKeys] as Check<unknown>)(value, `state.${key}`);
    } else if ((nestedLayerKeys as readonly string[]).includes(key) && record(value)) {
      const group = next[key] as Record<string, unknown>;
      for (const [field, entry] of Object.entries(value)) {
        if (!Object.hasOwn(group, field) || typeof entry !== typeof group[field]
          || (typeof entry !== "number" && typeof entry !== "boolean") || (typeof entry === "number" && !Number.isFinite(entry))) {
          reject(`state.${key}.${field}`, "an existing number or true/false field");
        }
        group[field] = entry;
      }
    } else reject(`state.${key}`, "left out: it is not a settable field");
  }
  return next as unknown as VideoLayerState;
};
const close = (a: unknown, b: unknown) => typeof a === "number" && typeof b === "number" ? Math.abs(a - b) < 1e-4 : a === b;
const layerStateMatches = (actual: VideoLayerState, patch: Record<string, unknown>) => Object.entries(patch).every(([key, value]) => {
  const now = (actual as unknown as Record<string, unknown>)[key];
  // A playing layer has already moved on from the requested position.
  if (key === "position_ms") return actual.playing || close(now, value);
  return record(value) ? Object.entries(value).every(([field, entry]) => close((now as Record<string, unknown>)?.[field], entry)) : close(now, value);
});

type Outcome = boolean | { ok: boolean; result?: unknown };
type Args = Record<string, any>;
interface Operation {
  args: Record<string, Check<unknown>>;
  /** Runs before anything changes; throwing here means nothing was done. */
  check?(desk: AgentOperatorDesk, args: Args): void | Promise<void>;
  run(desk: AgentOperatorDesk, args: Args): Promise<Outcome>;
}
const done = (value: unknown): Outcome => value !== null && value !== undefined && value !== false;
const layerCreated = async (desk: AgentOperatorDesk, action: () => Promise<unknown>): Promise<Outcome> => {
  const before = new Set(desk.snapshot().video.layers.map((layer) => layer.id));
  await action();
  const added = desk.snapshot().video.layers.filter((layer) => !before.has(layer.id)).map((layer) => layer.id);
  return { ok: added.length > 0, result: { layer_ids: added } };
};

export const AGENT_OPERATOR_OPERATIONS: Record<string, Operation> = {
  "audio_input.refresh": { args: {}, run: async (desk) => { await desk.refreshAudioInputs(); return true; } },
  "audio_input.start": {
    args: { input: optional<number | string | null>(device, null) },
    check: async (desk, a) => {
      if (desk.audioInput().status?.running) throw new Error("The audio input is already running. Stop it first.");
      await desk.refreshAudioInputs();
      const { backend, devices } = desk.audioInput();
      // Opening an ASIO driver can take the interface away from the sound desk.
      if (backend === "asio") throw new Error("ASIO is selected. Start it on the desk.");
      a.deviceId = a.input === null ? null
        : devices[pickDevice(devices.map((entry, index) => ({ index, name: entry.label })), a.input, "audio input")].id;
    },
    run: async (desk, a) => {
      await desk.startAudioInput(a.deviceId);
      const { status } = desk.audioInput();
      return { ok: status?.running === true, result: { device: status?.device_name ?? null } };
    },
  },
  "audio_input.stop": {
    args: {},
    run: async (desk) => { await desk.stopAudioInput(); const { status } = desk.audioInput(); return status !== null && (!status.running || status.safety_clear_pending); },
  },
  "auto_lighting.configure": {
    args: {
      calm: maybe(listOf(id, 0, 64)), normal: maybe(listOf(id, 0, 64)), peak: maybe(listOf(id, 0, 64)),
      beatsPerChange: maybe(integer(1, 256)), fadeMs: maybe<number | null>((value, name) => value === null ? null : integer(0, 60_000)(value, name)),
      sensitivity: maybe(integer(0, 100)), excludedGroups: maybe(listOf(text(256), 0, 64)), followTempo: maybe(flag),
    },
    check: (desk, a) => {
      for (const cueId of [...a.calm ?? [], ...a.normal ?? [], ...a.peak ?? []]) requireScene(desk, cueId);
      for (const groupId of a.excludedGroups ?? []) groupMembers(desk, groupId);
      a.config = withSettings(desk.autoLighting().config, autoLightingKeys, a);
    },
    run: async (desk, a) => ({
      ok: await desk.configureAutoLighting(a.config) && includesSettings(desk.autoLighting().config, a.config),
      result: { unusable_scene_ids: desk.autoLighting().status.unusable_cue_ids },
    }),
  },
  "auto_lighting.control": {
    args: { action: oneOf("start", "stop", "hold", "resume", "next") },
    run: async (desk, a) => ({ ok: await desk.controlAutoLighting({ action: a.action }), result: desk.autoLighting().status }),
  },
  "auto_lighting.fix_level": {
    args: { level: oneOf("Auto", "Calm", "Normal", "Peak") },
    run: (desk, a) => desk.controlAutoLighting({ action: "fix_level", level: a.level === "Auto" ? null : a.level }),
  },
  "auto_vj.configure": {
    args: {
      layerIds: maybe(listOf(id, 1, 256)), beatsPerChange: maybe(integer(1, 256)), transitionMs: maybe(integer(0, 60_000)),
      avoidRepeat: maybe(flag), rhythmSource: maybe(oneOf("Clock", "LiveAudio")),
    },
    check: (desk, a) => {
      (a.layerIds ?? []).forEach((layerId: number) => requireLayer(desk, layerId));
      const current = desk.snapshot().video.auto_vj?.config;
      if (!current) throw new Error("Auto VJ is not available.");
      a.config = withSettings(current, autoVjKeys, a);
      if (a.config.eligible_layer_ids.length === 0) throw new Error("Auto VJ needs args.layerIds.");
    },
    run: async (desk, a) => { await desk.configureAutoVj(a.config); return includesSettings(desk.snapshot().video.auto_vj?.config, a.config); },
  },
  "auto_vj.control": {
    args: { action: oneOf("arm", "disarm", "hold", "resume") },
    run: async (desk, a) => {
      const arming = a.action === "arm" || a.action === "disarm";
      const wanted = a.action === "arm" || a.action === "hold";
      await (arming ? desk.armAutoVj(wanted) : desk.holdAutoVj(wanted));
      const status = desk.snapshot().video.auto_vj?.status;
      return { ok: (arming ? status?.armed : status?.hold) === wanted, result: { mode: status?.mode ?? null, fault: status?.fault ?? null } };
    },
  },
  "clock.set_bpm": {
    args: { bpm: (value, name) => typeof value === "number" && value >= 20 && value <= 300 ? value : reject(name, "a number from 20 to 300") },
    run: async (desk, a) => { await desk.setBpm(a.bpm); return Math.abs(desk.snapshot().clock.bpm - a.bpm) < 0.01; },
  },
  "clock.tap": {
    args: {},
    run: async (desk) => ({ ok: await desk.tapBpm(), result: { bpm: desk.snapshot().clock.bpm, tap_count: desk.snapshot().clock.tap_count } }),
  },
  "cue.create": {
    args: { cueListId: id, label: text(128), fadeMs: optional(ms, 0), ...sceneScope },
    check: (desk, a) => { requireBank(desk, a.cueListId); a.capture = sceneScopeOf(desk, a); },
    run: async (desk, a) => {
      const cueId = await desk.createScene({ label: a.label, cueListId: a.cueListId, fadeMs: a.fadeMs, scope: a.capture });
      return { ok: cueId !== null, result: { cue_id: cueId } };
    },
  },
  "cue.overwrite": {
    args: { cueId: id, ...sceneScope },
    check: (desk, a) => { requireScene(desk, a.cueId); a.capture = sceneScopeOf(desk, a); },
    run: (desk, a) => desk.overwriteScene(a.cueId, a.capture),
  },
  "cue.release": { args: { cueId: id }, run: (desk, a) => desk.releaseCue(a.cueId) },
  "cue.set_details": {
    args: { cueId: id, label: maybe(text(128)), fadeMs: maybe(ms) },
    check: (desk, a) => { requireScene(desk, a.cueId); a.details = withSettings({}, { label: "label", fadeMs: "fade_ms" }, a); },
    run: async (desk, a) => await desk.setSceneDetails(a.cueId, a.details)
      && includesSettings(desk.snapshot().cues.find((cue) => cue.id === a.cueId), a.details),
  },
  "cue.step": {
    args: { direction: oneOf("next", "previous"), cueListId: optional<number | null>(id, null) },
    check: (desk, a) => { if (a.cueListId !== null) requireBank(desk, a.cueListId); },
    run: (desk, a) => desk.stepScene(a.direction, a.cueListId),
  },
  "cue.trigger": {
    args: { cueId: id },
    check: (desk, a) => { requireScene(desk, a.cueId); },
    run: (desk, a) => desk.triggerCue(a.cueId),
  },
  "dmx.apply_universes": {
    args: {
      network: optional<DmxOutputConfig[] | null>(listOf(object({
        enabled: flag, protocol: oneOf("ArtNet", "Sacn"), target_ip: text(64), port: integer(1, 65535), universe: integer(0, 63999),
      }), 0, 256) as unknown as Check<DmxOutputConfig[]>, null),
      usb: optional<unknown>(listOf(object({ universe: integer(0, 32767), enabled: flag, port: optional<string | null>(text(64), null) }), 0, 4), null),
    },
    check: async (desk, a) => {
      if (a.network === null && a.usb === null) throw new Error("Give args.network, args.usb or both.");
      // An omitted table is kept, so it must be the one in effect now.
      await Promise.all([desk.refreshDmx(), desk.refreshSnapshot()]);
      const ports = desk.inputs().serialPorts;
      const usb = a.usb === null ? desk.usbRows() : a.usb.map((row: { universe: number; enabled: boolean; port: string | null }) => {
        if (row.port === null) return { universe: row.universe, enabled: row.enabled };
        const port = ports.find((candidate) => candidate.name.toLowerCase() === row.port!.toLowerCase());
        if (!port) throw new Error(`Serial port ${row.port} was not found. Available: ${ports.map((candidate) => candidate.name).join(", ") || "none"}.`);
        // Naming the port a universe already uses is not a new binding.
        const bound = desk.inputs().usbDmx?.bindings.find((binding) => binding.universe === row.universe);
        return bound?.identity.port_name === port.name && bound.state === "selected_and_present"
          ? { universe: row.universe, enabled: row.enabled } : { universe: row.universe, enabled: row.enabled, port };
      });
      a.plan = {
        network: a.network === null ? desk.networkRoutes()
          : a.network.map((row: DmxOutputConfig) => ({ ...row, serial_port: "", serial_baud_rate: 57600 })),
        usb,
      } satisfies DmxUniverseTablePlan;
      desk.validateUniverses(a.plan);
    },
    run: async (desk, a) => {
      await desk.applyUniverses(a.plan);
      const cables = desk.inputs().usbDmx?.cables ?? [];
      const active = (universe: number) => cables.some((cable) => cable.universe === universe && cable.active);
      const usb = (a.plan as DmxUniverseTablePlan).usb.map((row) => ({ universe: row.universe, enabled: row.enabled, active: active(row.universe) }));
      return { ok: usb.every((row) => row.enabled === row.active), result: { usb } };
    },
  },
  "dmx.refresh": { args: {}, run: async (desk) => { await desk.refreshDmx(); return desk.inputs().usbDmx !== null; } },
  "fixture.clear_flags": {
    args: {},
    run: async (desk) => { await desk.clearFixtureFlags(); return !desk.snapshot().fixtures.some((fixture) => fixture.highlighted || fixture.soloed || fixture.parked); },
  },
  "fixture.set": {
    args: { ...oneTarget, attribute: text(256), level: unit },
    check: (desk, a) => {
      if (desk.editingScene()) throw new Error("The desk is editing a scene, so its faders write into that scene. Switch it to Live first.");
      const { target, members } = fixtureTarget(desk, a);
      requireAttribute(members, a.attribute);
      a.target = target;
    },
    run: (desk, a) => desk.setLight(a.target, a.attribute, Math.round(a.level * 65_535)),
  },
  "fixture.set_flag": {
    args: { ...oneTarget, flag: oneOf("highlight", "solo", "park"), enabled: flag },
    check: (desk, a) => { a.target = fixtureTarget(desk, a).target; },
    run: async (desk, a) => {
      await desk.setFixtureFlag(a.target, a.flag, a.enabled);
      const key = ({ highlight: "highlighted", solo: "soloed", park: "parked" } as const)[a.flag as "highlight" | "solo" | "park"];
      return fixtureTarget(desk, a).members.every((fixture) => fixture[key] === a.enabled);
    },
  },
  "ltc.start": {
    args: { input: optional<number | string | null>(device, null), channel: optional(integer(1, 256), 1) },
    check: async (desk, a) => {
      const { ltc, ltcDevices } = await desk.timecode();
      if (ltc.running) throw new Error("LTC input is already running. Stop it first.");
      const chosen = a.input === null ? ltcDevices.find((entry) => entry.is_default)
        : ltcDevices[pickDevice(ltcDevices.map(({ name }, index) => ({ index, name })), a.input, "audio input")];
      if (chosen && a.channel > chosen.channels) throw new Error(`${chosen.name} has ${chosen.channels} channels.`);
      a.deviceName = a.input === null ? null : chosen!.name;
    },
    run: async (desk, a) => { const status = await desk.startLtc(a.deviceName, a.channel - 1); return { ok: status?.running === true, result: status }; },
  },
  "ltc.stop": { args: {}, run: async (desk) => { const status = await desk.stopLtc(); return status !== null && !status.running; } },
  "midi.control.connect": {
    args: { input: device },
    check: async (desk, a) => { await desk.refreshMidi(); a.index = pickDevice(desk.inputs().midiInputs, a.input, "MIDI input"); },
    run: async (desk, a) => { await desk.connectMidiControl(a.index); return desk.inputs().midiControlConnected; },
  },
  "midi.control.disconnect": { args: {}, run: async (desk) => { await desk.disconnectMidiControl(); return !desk.inputs().midiControlConnected; } },
  "midi.feedback.connect": {
    args: { output: device },
    check: async (desk, a) => { await desk.refreshMidi(); a.index = pickDevice(desk.inputs().midiOutputs, a.output, "MIDI output"); },
    run: async (desk, a) => { await desk.connectMidiFeedback(a.index); return desk.inputs().midiFeedbackConnected; },
  },
  "midi.feedback.disconnect": { args: {}, run: async (desk) => { await desk.disconnectMidiFeedback(); return !desk.inputs().midiFeedbackConnected; } },
  "midi.mapping.add": {
    args: { message: oneOf("NoteOn", "NoteOff", "ControlChange", "ProgramChange", "PitchBend"), channel: optional<number | null>(integer(1, 16), null), number: optional(integer(0, 127), 0), ...mappingArgs },
    check: (desk, a) => {
      a.mapping = { ...mappingTarget(desk, a), message: a.message, channel: a.channel === null ? null : a.channel - 1, number: a.message === "PitchBend" ? 0 : a.number };
    },
    run: (desk, a) => desk.changeMidiMappings([...desk.midiMappings(), a.mapping]),
  },
  "midi.mapping.remove": {
    args: { index: integer(0, 4096), action: text(64) },
    check: (desk, a) => requireMapping(desk.midiMappings(), a),
    run: (desk, a) => desk.changeMidiMappings(without(desk.midiMappings(), a.index)),
  },
  "midi.refresh": { args: {}, run: async (desk) => { await desk.refreshMidi(); return true; } },
  "mtc.start": {
    args: { output: device, frameRate: optional(oneOf<MtcOutputFrameRate>("fps24", "fps25", "fps2997_drop", "fps30"), "fps30") },
    check: async (desk, a) => {
      await desk.refreshMidi();
      const outputs = desk.inputs().midiOutputs;
      const index = pickDevice(outputs, a.output, "MIDI output");
      a.port = outputs.find((entry) => entry.index === index);
    },
    run: async (desk, a) => { const status = await desk.startMtc(a.port, a.frameRate); return { ok: status?.running === true, result: status }; },
  },
  "mtc.stop": { args: {}, run: async (desk) => { const status = await desk.stopMtc(); return status !== null && !status.running; } },
  "osc.mapping.add": {
    args: { address: (value, name) => { const address = text(256)(value, name); return /^\/[^\s#*,?[\]{}]+$/.test(address) ? address : reject(name, "an OSC address starting with /"); }, ...mappingArgs },
    check: (desk, a) => {
      if (a.action === "ToggleCue" || a.action === "FlashCue") throw new Error(`${a.action} is only for MIDI. Use TriggerCue.`);
      a.mapping = { ...mappingTarget(desk, a), address: a.address };
    },
    run: (desk, a) => desk.changeOscMappings([...desk.oscMappings(), a.mapping]),
  },
  "osc.mapping.remove": {
    args: { index: integer(0, 4096), action: text(64) },
    check: (desk, a) => requireMapping(desk.oscMappings(), a),
    run: (desk, a) => desk.changeOscMappings(without(desk.oscMappings(), a.index)),
  },
  "osc.start": {
    args: { bindIp: optional(text(64), "0.0.0.0"), port: optional(integer(1, 65535), 9000) },
    run: async (desk, a) => { await desk.startOsc(a.bindIp, a.port); return desk.inputs().oscRunning; },
  },
  "osc.stop": { args: {}, run: async (desk) => { await desk.stopOsc(); return !desk.inputs().oscRunning; } },
  "sound_link.add": {
    args: {
      ...oneTarget, attribute: optional(text(256), "Dimmer"), source: oneOf("Low", "Mid", "High", "Level", "Kick", "Snare", "Onset"),
      mode: optional(oneOf("Flash", "Dim"), "Flash" as const), amount: optional(unit, 1),
    },
    check: (desk, a) => requireAttribute(fixtureTarget(desk, a).members, a.attribute),
    run: async (desk, a) => {
      const before = new Set(desk.soundLinks().map((entry) => entry.id));
      const { fixtureId, groupId, attribute, source, mode, amount } = a;
      await desk.addSoundLink({ fixtureId, groupId, attribute, source, mode, amount });
      const added = desk.soundLinks().find((entry) => !before.has(entry.id));
      return { ok: added !== undefined, result: { sound_link_id: added?.id ?? null } };
    },
  },
  "sound_link.enable": {
    args: { soundLinkId: id, enabled: flag },
    check: (desk, a) => requireSoundLink(desk, a.soundLinkId),
    run: async (desk, a) => {
      await desk.enableSoundLink(a.soundLinkId, a.enabled);
      return desk.soundLinks().find((entry) => entry.id === a.soundLinkId)?.enabled === a.enabled;
    },
  },
  "sound_link.remove": {
    args: { soundLinkId: id },
    check: (desk, a) => requireSoundLink(desk, a.soundLinkId),
    run: async (desk, a) => { await desk.removeSoundLink(a.soundLinkId); return !desk.soundLinks().some((entry) => entry.id === a.soundLinkId); },
  },
  "timeline.seek": { args: { positionMs: ms }, run: (desk, a) => desk.seekTimeline(a.positionMs) },
  "timeline.select": {
    args: { timelineId: id, play: optional(flag, false) },
    check: (desk, a) => {
      if (!timelines(desk.snapshot()).some((timeline) => timeline.id === a.timelineId)) throw new Error(`Timeline ${a.timelineId} does not exist.`);
    },
    run: async (desk, a) => {
      await desk.selectTimeline(a.timelineId, a.play);
      await desk.refreshSnapshot();
      const { id: selected, playing } = desk.snapshot().timeline;
      return selected === a.timelineId && playing === a.play;
    },
  },
  "video.clip.stop": {
    args: { layerId: id, fadeMs: optional(ms, 0) },
    check: (desk, a) => { requireLayer(desk, a.layerId); },
    run: (desk, a) => desk.stopClip(a.layerId, a.fadeMs),
  },
  "video.composition.add": {
    args: { label: text(128), layerIds: listOf(id, 0, 256) },
    check: (desk, a) => { a.layerIds.forEach((layerId: number) => requireLayer(desk, layerId)); },
    run: async (desk, a) => {
      const before = new Set(desk.snapshot().video.compositions.map((item) => item.id));
      await desk.addComposition(a.label, a.layerIds);
      const added = desk.snapshot().video.compositions.find((item) => !before.has(item.id));
      return { ok: added !== undefined, result: { composition_id: added?.id ?? null } };
    },
  },
  "video.composition.remove": {
    args: { compositionId: id },
    check: (desk, a) => requireComposition(desk, a.compositionId),
    run: async (desk, a) => { await desk.removeComposition(a.compositionId); return !desk.snapshot().video.compositions.some((item) => item.id === a.compositionId); },
  },
  "video.composition.set_layers": {
    args: { compositionId: id, layerIds: listOf(id, 0, 256) },
    check: (desk, a) => { requireComposition(desk, a.compositionId); a.layerIds.forEach((layerId: number) => requireLayer(desk, layerId)); },
    run: async (desk, a) => {
      await desk.setCompositionLayers(a.compositionId, a.layerIds);
      return sameIds(desk.snapshot().video.compositions.find((item) => item.id === a.compositionId)?.layer_ids, a.layerIds);
    },
  },
  "video.cue_point.add": {
    args: { layerId: id, positionMs: ms },
    check: (desk, a) => { requireLayer(desk, a.layerId); },
    run: async (desk, a) => { await desk.addCuePoint(a.layerId, a.positionMs); return layerOf(desk, a.layerId)?.state.cue_points.some((point) => point.position_ms === a.positionMs) ?? false; },
  },
  "video.cue_point.jump": {
    args: { layerId: id, index: integer(0, 4096) },
    check: (desk, a) => { if (a.index >= requireLayer(desk, a.layerId).state.cue_points.length) throw new Error(`Layer ${a.layerId} has no cue point ${a.index}.`); },
    run: (desk, a) => desk.jumpCuePoint(a.layerId, a.index),
  },
  "video.cue_point.remove": {
    args: { layerId: id, positionMs: ms },
    check: (desk, a) => { if (!requireLayer(desk, a.layerId).state.cue_points.some((point) => point.position_ms === a.positionMs)) throw new Error(`Layer ${a.layerId} has no cue point at ${a.positionMs} ms.`); },
    run: async (desk, a) => { await desk.removeCuePoint(a.layerId, a.positionMs); return !(layerOf(desk, a.layerId)?.state.cue_points.some((point) => point.position_ms === a.positionMs) ?? true); },
  },
  "video.deck.assign": {
    args: { deck: oneOf("A", "B"), layerId: id },
    check: (desk, a) => { requireLayer(desk, a.layerId); },
    run: async (desk, a) => { desk.assignDeck(a.deck, a.layerId); const now = desk.videoDesk(); return (a.deck === "A" ? now.deckA : now.deckB) === a.layerId; },
  },
  "video.deck.launch": {
    args: { deck: oneOf("A", "B") },
    check: (desk, a) => { const now = desk.videoDesk(); if ((a.deck === "A" ? now.deckA : now.deckB) === null) throw new Error(`Deck ${a.deck} has no layer.`); },
    run: (desk, a) => desk.launchDeck(a.deck),
  },
  "video.deck.mix": { args: { mix: unit }, run: (desk, a) => desk.mixDecks(a.mix) },
  "video.layer.add_generator": {
    args: { label: text(128), generator },
    run: (desk, a) => layerCreated(desk, () => desk.addGeneratorLayer(a.label, a.generator)),
  },
  "video.layer.duplicate": {
    args: { layerId: id },
    check: (desk, a) => { requireLayer(desk, a.layerId); },
    run: (desk, a) => layerCreated(desk, () => desk.duplicateLayer(layerOf(desk, a.layerId)!)),
  },
  "video.layer.move": {
    args: { layerId: id, direction: oneOf("up", "down") },
    check: (desk, a) => {
      requireLayer(desk, a.layerId);
      const ids = desk.snapshot().video.layers.map((layer) => layer.id);
      a.target = ids.indexOf(a.layerId) + (a.direction === "up" ? -1 : 1);
      if (a.target < 0 || a.target >= ids.length) throw new Error(`Layer ${a.layerId} is already at that end.`);
    },
    run: async (desk, a) => { await desk.moveLayer(a.layerId, a.direction === "up" ? -1 : 1); return desk.snapshot().video.layers[a.target]?.id === a.layerId; },
  },
  "video.layer.remove": {
    args: { layerId: id },
    check: (desk, a) => { requireLayer(desk, a.layerId); },
    run: async (desk, a) => { await desk.removeLayer(a.layerId); return layerOf(desk, a.layerId) === undefined; },
  },
  "video.layer.set_blend": {
    args: { layerId: id, blend: oneOf("Normal", "Add", "Multiply", "Screen", "Overlay", "Subtract", "Difference", "Lighten", "Darken", "SoftLight") },
    check: (desk, a) => { requireLayer(desk, a.layerId); },
    run: async (desk, a) => { await desk.setLayerBlend(a.layerId, a.blend); return layerOf(desk, a.layerId)?.blend_mode === a.blend; },
  },
  "video.layer.set_label": {
    args: { layerId: id, label: text(128) },
    check: (desk, a) => { requireLayer(desk, a.layerId); },
    run: async (desk, a) => { await desk.setLayerLabel(a.layerId, a.label); return layerOf(desk, a.layerId)?.label === a.label; },
  },
  "video.layer.set_state": {
    args: { layerId: id, state: (value, name) => record(value) && Object.keys(value).length > 0 ? value : reject(name, "an object with at least one field") },
    check: (desk, a) => { a.next = mergeLayerState(requireLayer(desk, a.layerId).state, a.state); },
    run: async (desk, a) => { await desk.setLayerState(a.layerId, a.next); const layer = layerOf(desk, a.layerId); return layer !== undefined && layerStateMatches(layer.state, a.state); },
  },
  "video.media.add_layers": {
    args: { kind: oneOf("File", "StillImage"), paths: listOf(absolutePath, 1, 64) },
    run: async (desk, a) => { const ids = await desk.addMediaLayers(a.kind, a.paths); return { ok: Array.isArray(ids) && ids.length === a.paths.length, result: { layer_ids: ids } }; },
  },
  "video.media.import": {
    args: { paths: listOf(absolutePath, 1, 64) },
    run: async (desk, a) => {
      const report = await desk.importMedia(a.paths) as { imported: number; reused: number; skipped: number; failed: number } | null;
      return { ok: report !== null && report.failed === 0 && report.skipped === 0,
        result: report && { imported: report.imported, reused: report.reused, skipped: report.skipped, failed: report.failed } };
    },
  },
  "video.recording.start": {
    args: { outputId: id, path: absolutePath, includeAudio: optional(flag, false) },
    check: (desk, a) => { if (!desk.snapshot().video.outputs.some((output) => output.id === a.outputId)) throw new Error(`Video output ${a.outputId} does not exist.`); },
    run: async (desk, a) => { const status = await desk.startRecording(a.outputId, a.path, a.includeAudio); return { ok: status?.active === true, result: status }; },
  },
  "video.recording.stop": {
    args: {},
    run: async (desk) => { const status = await desk.stopRecording(); return { ok: status !== null && !status.active && !status.last_error, result: status }; },
  },
  "video.slot.assign": {
    args: { layerId: id, slotId: id, mediaAssetId: id },
    check: (desk, a) => { requireSlot(desk, a.layerId, a.slotId); requireAsset(desk, a.mediaAssetId); },
    run: async (desk, a) => done(await desk.assignSlot(a.layerId, a.slotId, a.mediaAssetId)),
  },
  "video.slot.cancel_queue": {
    args: { layerId: id },
    check: (desk, a) => { requireLayer(desk, a.layerId); },
    run: async (desk, a) => done(await desk.cancelQueuedSlot(a.layerId)),
  },
  "video.slot.create": {
    args: { layerId: id, mediaAssetId: id },
    check: (desk, a) => { requireLayer(desk, a.layerId); requireAsset(desk, a.mediaAssetId); },
    run: async (desk, a) => {
      const created = await desk.createSlot(a.layerId, a.mediaAssetId) as { focus_slot_id?: number | null } | null;
      return { ok: created !== null, result: { slot_id: created?.focus_slot_id ?? null } };
    },
  },
  "video.slot.launch": {
    args: { layerId: id, slotId: id, crossfadeMs: optional(ms, 0) },
    check: (desk, a) => requireSlot(desk, a.layerId, a.slotId),
    run: async (desk, a) => done(await desk.launchSlot(a.layerId, a.slotId, a.crossfadeMs)),
  },
  "video.slot.queue": {
    args: { layerId: id, slotId: id },
    check: (desk, a) => requireSlot(desk, a.layerId, a.slotId),
    run: async (desk, a) => done(await desk.queueSlot(a.layerId, a.slotId)),
  },
  "video.slot.remove": {
    args: { layerId: id, slotId: id },
    check: (desk, a) => requireSlot(desk, a.layerId, a.slotId),
    run: async (desk, a) => done(await desk.removeSlot(a.layerId, a.slotId)),
  },
  "video.slot.seek": {
    args: { layerId: id, positionMs: ms },
    check: (desk, a) => { requireLayer(desk, a.layerId); },
    run: async (desk, a) => done(await desk.seekSlot(a.layerId, a.positionMs)),
  },
};

const requireSoundLink = (desk: AgentOperatorDesk, graphId: number) => {
  if (!desk.soundLinks().some((entry) => entry.id === graphId)) throw new Error(`Sound link ${graphId} does not exist.`);
};
const timelines = (snapshot: EngineSnapshot) => snapshot.timeline_bank?.length ? snapshot.timeline_bank : [snapshot.timeline];
const MAX_ROWS = 256;
const bounded = <T, R>(rows: readonly T[], view: (row: T) => R) => ({
  items: rows.slice(0, MAX_ROWS).map(view), total: rows.length, truncated: rows.length > MAX_ROWS,
});

/** A mapping without its empty fields; its place in the list is its index. */
const compactMapping = (mapping: MidiControlMapping | OscControlMapping) =>
  Object.fromEntries(Object.entries(mapping).filter(([, value]) => value !== null && value !== undefined));

const lightingState = (snapshot: EngineSnapshot) => ({
  blackout: snapshot.blackout,
  lighting_master: snapshot.lighting_master,
  submasters: bounded(snapshot.submasters, ({ group_id, label, level }) => ({ group_id, label, level })),
  bpm: snapshot.clock.bpm,
  active_cue_id: snapshot.active_cue_id ?? null,
  cue_lists: bounded(snapshot.cue_lists, ({ id, label, active_cue_id }) => ({ id, label, active_cue_id: active_cue_id ?? null })),
  cues: bounded(snapshot.cues, ({ id, cue_list_id, cue_number, label, group_id }) => ({ id, cue_list_id, cue_number, label, group_id: group_id ?? null })),
  active_group_cue_ids: snapshot.active_group_cue_ids ?? {},
  timeline: { id: snapshot.timeline.id ?? null, playing: snapshot.timeline.playing, position_ms: snapshot.timeline.position_ms, duration_ms: snapshot.timeline.duration_ms },
  timelines: bounded(timelines(snapshot), ({ id, label, duration_ms }) => ({ id: id ?? null, label: label ?? "", duration_ms })),
});
const fixtureState = (snapshot: EngineSnapshot) => ({
  programmer: snapshot.programmer.enabled,
  // Fits the answer limit: a large rig is read in full, a very large one only in part.
  fixtures: {
    items: snapshot.fixtures.slice(0, 128).map((fixture) => ({
      id: fixture.id, label: fixture.label, group_ids: fixture.group_ids,
      highlighted: fixture.highlighted, soloed: fixture.soloed, parked: fixture.parked,
      levels: Object.fromEntries(fixture.attribute_values.slice(0, 48).map(({ attribute, value }) => [attribute, Math.round(value / 65.535) / 1000])),
    })),
    total: snapshot.fixtures.length, truncated: snapshot.fixtures.length > 128 || snapshot.fixtures.some((fixture) => fixture.attribute_values.length > 48),
  },
});
const automationState = async (desk: AgentOperatorDesk) => {
  const { clock, video } = desk.snapshot();
  const { backend, deviceId, devices, status } = desk.audioInput();
  return {
    clock: { bpm: clock.bpm, source: clock.source },
    audio_input: {
      backend, selected: devices.find((entry) => entry.id === deviceId)?.label ?? null, inputs: devices.slice(0, 64).map((entry) => entry.label),
      status: status && {
        running: status.running, stale: status.stale, device: status.device_name ?? null, level: status.rms, peak: status.peak,
        bpm: status.bpm ?? null, bpm_confidence: status.bpm_confidence, last_error: status.last_error ?? null,
      },
    },
    auto_lighting: desk.autoLighting(),
    auto_vj: video.auto_vj ? { config: video.auto_vj.config, mode: video.auto_vj.status.mode, armed: video.auto_vj.status.armed, hold: video.auto_vj.status.hold, fault: video.auto_vj.status.fault ?? null } : null,
    sound_links: bounded(desk.soundLinks(), (entry) => entry),
    timecode: await desk.timecode(),
  };
};
const videoState = (desk: AgentOperatorDesk) => {
  const { video } = desk.snapshot();
  return {
    blackout: video.blackout,
    master_opacity: video.master_opacity,
    layers: bounded(video.layers, (layer) => ({
      id: layer.id, label: layer.label, blend_mode: layer.blend_mode, media_asset_id: layer.media_asset_id ?? null,
      enabled: layer.state.enabled, solo: layer.state.solo, opacity: layer.state.opacity, speed: layer.state.speed,
      playing: layer.state.playing, position_ms: layer.state.position_ms, loop_enabled: layer.state.loop_enabled,
      cue_points_ms: layer.state.cue_points.slice(0, 32).map((point) => point.position_ms),
      clip_slots: (layer.clip_slots ?? []).slice(0, 64).map((slot) => ({ id: slot.id, media_asset_id: slot.media_asset_id })),
    })),
    media_assets: bounded(video.media_assets, (asset) => ({ id: asset.id, label: asset.label, kind: typeof asset.source.kind === "string" ? asset.source.kind : "Generator" })),
    compositions: bounded(video.compositions, ({ id, label, layer_ids, output_ids }) => ({ id, label, layer_ids, output_ids })),
    outputs: bounded(video.outputs, ({ id, label, kind, enabled, composition_id, width, height, blackout, opacity }) => ({ id, label, kind, enabled, composition_id, width, height, blackout, opacity })),
    ...desk.videoDesk(),
  };
};

const projectOf = (desk: AgentOperatorDesk) => {
  const { project_epoch, project_revision, checkpoint_hash } = desk.project();
  return { project_epoch, project_revision, checkpoint_hash };
};

export async function readAgentOperatorState(desk: AgentOperatorDesk, params: Record<string, unknown>) {
  const { section } = params;
  if (typeof section !== "string" || !["automation", "fixtures", "inputs", "lighting", "video"].includes(section)) throw new Error("Unknown operator state section.");
  if (section === "inputs") await Promise.all([desk.refreshDmx(), desk.refreshMidi()]);
  else await desk.refreshSnapshot();
  const state = section === "inputs"
    ? { ...desk.inputs(), networkRoutes: desk.networkRoutes(), midiMappings: bounded(desk.midiMappings(), compactMapping), oscMappings: bounded(desk.oscMappings(), compactMapping) }
    : section === "automation" ? await automationState(desk) : section === "fixtures" ? fixtureState(desk.snapshot()) : section === "lighting" ? lightingState(desk.snapshot()) : videoState(desk);
  return { ok: true, project: projectOf(desk), operator_lock: desk.operatorLock(), section, state };
}

export async function executeAgentOperatorOperation(
  desk: AgentOperatorDesk,
  params: Record<string, unknown>,
  onMutationStart: () => void,
) {
  const name = params.operation;
  if (typeof name !== "string" || !Object.hasOwn(AGENT_OPERATOR_OPERATIONS, name)) throw new Error("Unknown operator operation.");
  // The desk itself is locked; an agent must not work around the operator's lock.
  if (desk.operatorLock() === "Full") throw new Error("Operator Full Lock is active on the desk. Nothing was changed.");
  const operation = AGENT_OPERATOR_OPERATIONS[name];
  const args = object(operation.args as { [key: string]: Check<unknown> })(params.args, "args") as Args;
  const requireProject = () => {
    const expected = params.expectedProject as ProjectAuthorityToken | null | undefined;
    if (!expected) return;
    const now = desk.project();
    if (now.project_epoch !== expected.project_epoch || now.project_revision !== expected.project_revision
      || now.checkpoint_hash !== expected.checkpoint_hash) throw new Error("The project changed since it was read. Read the state again before a new request.");
  };
  requireProject();
  await operation.check?.(desk, args);
  // A device scan in the check takes time; the show may have been replaced meanwhile.
  requireProject();
  onMutationStart();
  const outcome = await operation.run(desk, args);
  const { ok, result } = typeof outcome === "boolean" ? { ok: outcome, result: undefined } : outcome;
  const report = { operation: name, project: projectOf(desk), desk_message: desk.message().slice(0, 1024), ...(result === undefined ? {} : { result }) };
  return ok ? { ok: true, ...report }
    : { ok: false, error: { code: "verification_failed", message: `The desk did not confirm ${name}. Desk status: ${desk.message().slice(0, 900)}` }, ...report };
}
