import { createMemo, createSignal, For, Show, type ComponentProps } from "solid-js";
import { autoLightingScenes, SONG_LEVELS, toggleAutoLightingScene } from "../autoLighting";
import {
  readSoundLink, SOUND_LINK_MODES, SOUND_LINK_SOURCES, soundLinkAttributes, type SoundLink, type SoundLinkMode, type SoundLinkSource,
} from "../soundLinks";
import type {
  AutoLightingAction, AutoLightingConfig, AutoLightingSnapshot, CueListSummary, CueSummary, EngineSnapshot, NodeGraphSummary, SongLevel,
} from "../types";
import { AutoVjStrip } from "./AutoVjStrip";
import { LiveAudioInputRail } from "./LiveAudioInputRail";
import { WorkspacePaneHeader } from "./WorkspacePaneHeader";

export interface AutoPanelProps {
  localize: (source: string) => string;
  audioInput: ComponentProps<typeof LiveAudioInputRail>;
  autoVj: ComponentProps<typeof AutoVjStrip>;
  lighting: AutoLightingSnapshot;
  cues: CueSummary[];
  cueLists: CueListSummary[];
  groupIds: string[];
  fixtures: EngineSnapshot["fixtures"];
  beat: number;
  graphs: NodeGraphSummary[];
  onConfigure: (config: AutoLightingConfig) => Promise<boolean>;
  onControl: (action: AutoLightingAction) => Promise<boolean>;
  onAddLink: (link: SoundLink) => Promise<boolean>;
  onRemoveLink: (graphId: number) => Promise<boolean>;
  onEnableGraph: (graphId: number, enabled: boolean) => void | Promise<void>;
}

const modeLabels = {
  Off: "Off", Running: "Running", Hold: "Holding this scene",
  Timeline: "Waiting while the timeline plays", NoSound: "Waiting for sound",
} as const;
const levelLabels: Record<SongLevel, string> = { Calm: "Quiet", Normal: "Normal", Peak: "Peak" };
const levelHints: Record<SongLevel, string> = {
  Calm: "Scenes for quiet passages", Normal: "Scenes for the rest of the song", Peak: "Scenes for the loudest passages",
};
const sourceLabels: Record<SoundLinkSource, string> = {
  Low: "Low sounds", Mid: "Mid sounds", High: "High sounds", Level: "Volume", Kick: "Kick", Snare: "Snare", Onset: "Any hit",
};
const linkModeLabels: Record<SoundLinkMode, string> = { Flash: "Flash on it", Dim: "Follow it" };
const changeBeats = [4, 8, 16, 32, 64, 128];
const fades = [0, 250, 500, 1000, 2000, 4000, 8000];
const withCurrent = (options: number[], current: number) =>
  options.includes(current) ? options : [...options, current].sort((a, b) => a - b);

export function AutoPanel(props: AutoPanelProps) {
  const config = () => props.lighting.config;
  const status = () => props.lighting.status;
  const active = () => status().mode !== "Off";
  const configure = (patch: Partial<AutoLightingConfig>) => void props.onConfigure({ ...config(), ...patch });
  const scene = (cueId: number) => props.cues.find((cue) => cue.id === cueId);
  const listed = createMemo(() => new Set(SONG_LEVELS.flatMap((level) => autoLightingScenes(config(), level))));
  const usable = () => listed().size > 0 && status().unusable_cue_ids.length < listed().size;
  const beatsLeft = () => {
    const next = status().next_change_beat;
    return next === null ? null : Math.max(0, Math.ceil(next - props.beat));
  };
  const banks = createMemo(() => props.cueLists
    .map((list) => ({ list, cues: props.cues.filter((cue) => cue.cue_list_id === list.id) }))
    .filter((bank) => bank.cues.length > 0));
  const addScenes = (level: SongLevel, value: string) => {
    const [kind, id] = value.split(":");
    const added = kind === "bank" ? banks().find((bank) => bank.list.id === Number(id))?.cues.map((cue) => cue.id) ?? [] : [Number(id)];
    const current = autoLightingScenes(config(), level);
    void props.onConfigure(added.filter((cueId) => !current.includes(cueId))
      .reduce((next, cueId) => toggleAutoLightingScene(next, level, cueId), config()));
  };

  const soundGraphs = createMemo(() => props.graphs.filter((graph) => graph.nodes.some((node) => node.kind === "Audio")));
  const [target, setTarget] = createSignal("");
  const [source, setSource] = createSignal<SoundLinkSource>("Low");
  const [attribute, setAttribute] = createSignal("");
  const [mode, setMode] = createSignal<SoundLinkMode>("Flash");
  const [amount, setAmount] = createSignal(100);
  const linkTarget = () => ({
    groupId: target().startsWith("group:") ? target().slice(6) : null,
    fixtureId: target().startsWith("fixture:") ? Number(target().slice(8)) : null,
  });
  const attributes = createMemo(() => target() ? soundLinkAttributes(props.fixtures, linkTarget()) : []);
  const chosenAttribute = () => attributes().includes(attribute()) ? attribute() : attributes()[0] ?? "";
  const addLink = () => props.onAddLink({
    source: source(), mode: mode(), attribute: chosenAttribute(), amount: amount() / 100, ...linkTarget(),
  });
  const targetLabel = (link: SoundLink) => link.groupId
    ?? props.fixtures.find((fixture) => fixture.id === link.fixtureId)?.label ?? `#${link.fixtureId}`;
  const silent = (graph: NodeGraphSummary) => {
    const runtime = graph.audio_runtime?.[0];
    return graph.enabled && (!runtime?.source_available || runtime.safety_zeroed);
  };
  const meter = (graph: NodeGraphSummary) => graph.enabled ? graph.audio_runtime?.[0]?.output_value ?? 0 : 0;

  return (
    <section
      id="control-domain-panel-auto"
      role="tabpanel"
      aria-labelledby="control-domain-auto"
      class="panel autoPanel controlPanel"
      data-workspace-pane="upper"
    >
      <WorkspacePaneHeader title="Auto" context="Lights and video that follow the sound" />
      <div class="autoPanelBody">
        <section class="autoPanelCard autoPanelSound" aria-label="Sound">
          <header>
            <h3>1. Sound</h3>
            <span class="autoPanelTempo">
              <span>Tempo heard</span> <b class="tabularNums" data-no-localize>{props.audioInput.liveAudioInputStatus.bpm?.toFixed(1) ?? "-"}</b>
              <small>Drivers and channels are under Setup, I/O.</small>
            </span>
          </header>
          <LiveAudioInputRail {...props.audioInput} compact />
        </section>

        <section class="autoPanelCard autoPanelLighting" aria-label="Auto Lighting" data-auto-lighting-mode={status().mode}>
          <header>
            <h3>2. Auto Lighting</h3>
            <span class="autoPanelState" classList={{ active: status().mode === "Running", waiting: active() && status().mode !== "Running" }} role="status">
              {modeLabels[status().mode]}
            </span>
          </header>
          <div class="autoPanelActions">
            <button type="button" class={active() ? "danger" : "primary"} disabled={!active() && !usable()}
              title={!active() && !usable() ? "Add scenes below first" : undefined}
              onClick={() => void props.onControl({ action: active() ? "stop" : "start" })}>
              {active() ? "Stop" : "Start"}
            </button>
            <button type="button" disabled={!active()} aria-pressed={status().mode === "Hold"} class={status().mode === "Hold" ? "active" : ""}
              onClick={() => void props.onControl({ action: status().mode === "Hold" ? "resume" : "hold" })}>
              {status().mode === "Hold" ? "Resume" : "Hold"}
            </button>
            <button type="button" disabled={!active()} onClick={() => void props.onControl({ action: "next" })}>Next scene</button>
            <div class="autoPanelLevels" role="group" aria-label="Song level">
              <button type="button" aria-pressed={status().fixed_level === null} class={status().fixed_level === null ? "active" : ""}
                onClick={() => void props.onControl({ action: "fix_level", level: null })}>By ear</button>
              <For each={SONG_LEVELS}>
                {(level) => (
                  <button type="button" aria-pressed={status().fixed_level === level} class={status().fixed_level === level ? "active" : ""}
                    onClick={() => void props.onControl({ action: "fix_level", level })}>{levelLabels[level]}</button>
                )}
              </For>
            </div>
            <dl class="autoPanelNow">
              <div>
                <dt>Now</dt>
                <dd>
                  <Show when={active() && status().current_cue_id !== null ? scene(status().current_cue_id!) : undefined} fallback="-">
                    {(cue) => <span data-no-localize>{cue().label}</span>}
                  </Show>
                </dd>
              </div>
              <div>
                <dt>Beats to the next change</dt>
                <dd class="tabularNums" data-no-localize>{status().mode === "Running" ? beatsLeft() ?? "-" : "-"}</dd>
              </div>
            </dl>
          </div>

          <div class="autoPanelPools">
            <For each={SONG_LEVELS}>
              {(level) => (
                <section class="autoPanelPool" classList={{ heard: active() && (status().fixed_level ?? status().heard_level) === level }}
                  data-auto-lighting-level={level} aria-label={levelHints[level]}>
                  <h4>{levelLabels[level]}</h4>
                  <ul>
                    <For each={autoLightingScenes(config(), level)} fallback={<li class="autoPanelEmpty">{levelHints[level]}</li>}>
                      {(cueId) => (
                        <li classList={{ unusable: status().unusable_cue_ids.includes(cueId), current: active() && status().current_cue_id === cueId }}>
                          <span>
                            <span data-no-localize>{scene(cueId)?.label ?? `#${cueId}`}</span>
                            <Show when={status().unusable_cue_ids.includes(cueId)}>
                              <small>
                                {!scene(cueId) ? "This scene was deleted"
                                  : scene(cueId)!.follow_ms != null || scene(cueId)!.child_timeline ? "Skipped: it starts other scenes by itself"
                                    : "Skipped: it uses a group that is left out"}
                              </small>
                            </Show>
                          </span>
                          <button type="button" class="autoPanelRemove" title="Remove"
                            aria-label={`${props.localize("Remove")}: ${scene(cueId)?.label ?? cueId}`} data-no-localize
                            onClick={() => void props.onConfigure(toggleAutoLightingScene(config(), level, cueId))}>×</button>
                        </li>
                      )}
                    </For>
                  </ul>
                  <select aria-label={`${props.localize(levelHints[level])}: ${props.localize("Add a scene")}`} disabled={banks().length === 0} value=""
                    onChange={(event) => { addScenes(level, event.currentTarget.value); event.currentTarget.value = ""; }}>
                    <option value="">{banks().length === 0 ? "No scenes in this project" : "Add a scene"}</option>
                    <For each={banks()}>
                      {(bank) => (
                        <optgroup label={bank.list.label} data-no-localize>
                          <option value={`bank:${bank.list.id}`}>{props.localize("All scenes in this Bank")}</option>
                          <For each={bank.cues}>{(cue) => <option value={`scene:${cue.id}`} data-no-localize>{cue.label}</option>}</For>
                        </optgroup>
                      )}
                    </For>
                  </select>
                </section>
              )}
            </For>
          </div>

          <div class="autoPanelSettings">
            <label><span>Change every</span>
              <select value={config().beats_per_change} onChange={(event) => configure({ beats_per_change: Number(event.currentTarget.value) })}>
                <For each={withCurrent(changeBeats, config().beats_per_change)}>
                  {(beats) => <option value={beats} selected={beats === config().beats_per_change}>{`${beats} beats`}</option>}
                </For>
              </select>
            </label>
            <label><span>Fade</span>
              <select value={config().fade_ms ?? ""} onChange={(event) => configure({ fade_ms: event.currentTarget.value === "" ? null : Number(event.currentTarget.value) })}>
                <option value="" selected={config().fade_ms === null}>As stored in the scene</option>
                <For each={withCurrent(fades, config().fade_ms ?? 0)}>
                  {(ms) => <option value={ms} selected={ms === config().fade_ms}>{ms === 0 ? "None" : `${ms / 1000} s`}</option>}
                </For>
              </select>
            </label>
            <label><span>How easily it reaches Peak</span>
              <input type="range" min="0" max="100" step="5" value={config().sensitivity}
                onChange={(event) => configure({ sensitivity: Number(event.currentTarget.value) })} />
            </label>
            <label class="autoPanelCheck">
              <input type="checkbox" checked={config().follow_tempo} onChange={(event) => configure({ follow_tempo: event.currentTarget.checked })} />
              <span>Set the tempo from the sound</span>
            </label>
          </div>
          <Show when={listed().size > 0 && props.groupIds.length > 0}>
            <fieldset class="autoPanelGroups">
              <legend>Groups to leave out: scenes that light them are skipped</legend>
              <For each={props.groupIds}>
                {(groupId) => (
                  <label class="autoPanelCheck">
                    <input type="checkbox" checked={config().excluded_group_ids.includes(groupId)}
                      onChange={(event) => configure({
                        excluded_group_ids: event.currentTarget.checked
                          ? [...config().excluded_group_ids, groupId] : config().excluded_group_ids.filter((candidate) => candidate !== groupId),
                      })} />
                    <span data-no-localize>{groupId}</span>
                  </label>
                )}
              </For>
            </fieldset>
          </Show>
        </section>

        <section class="autoPanelCard autoPanelLinks" aria-label="Lights that move with the sound">
          <h3>3. Lights that move with the sound</h3>
          <ul class="autoPanelLinkList">
            <For each={soundGraphs()} fallback={<li class="autoPanelEmpty">Choose a light and a sound below, then Add.</li>}>
              {(graph) => {
                const link = createMemo(() => readSoundLink(graph));
                return (
                  <li data-sound-link={graph.id} classList={{ off: !graph.enabled }}>
                    <Show when={link()} fallback={<span class="autoPanelLinkName" data-no-localize>{graph.label}</span>}>
                      {(row) => (
                        <span class="autoPanelLinkName">
                          <b data-no-localize>{targetLabel(row())}</b> <span data-no-localize>{row().attribute}</span>
                          <small><span>{sourceLabels[row().source]}</span> · <span>{linkModeLabels[row().mode]}</span> · <span data-no-localize>{Math.round(row().amount * 100)}%</span></small>
                        </span>
                      )}
                    </Show>
                    <Show when={!silent(graph)} fallback={<small class="autoPanelNoSound">No sound</small>}>
                      <meter min="0" max="1" value={meter(graph)} aria-label="Sound now" />
                    </Show>
                    <button type="button" aria-pressed={graph.enabled} class={graph.enabled ? "active" : ""}
                      onClick={() => void props.onEnableGraph(graph.id, !graph.enabled)}>{graph.enabled ? "On" : "Off"}</button>
                    <button type="button" class="autoPanelRemove" title="Remove" data-no-localize
                      aria-label={`${props.localize("Remove")}: ${graph.label}`} disabled={!link()}
                      onClick={() => void props.onRemoveLink(graph.id)}>×</button>
                  </li>
                );
              }}
            </For>
          </ul>
          <form class="autoPanelLinkForm" onSubmit={(event) => { event.preventDefault(); void addLink(); }}>
            <label><span>Light</span>
              <select value={target()} onChange={(event) => setTarget(event.currentTarget.value)}>
                <option value="">Choose a light</option>
                <optgroup label="Groups">
                  <For each={props.groupIds}>{(groupId) => <option value={`group:${groupId}`} data-no-localize>{groupId}</option>}</For>
                </optgroup>
                <optgroup label="Fixtures">
                  <For each={props.fixtures}>{(fixture) => <option value={`fixture:${fixture.id}`} data-no-localize>{fixture.label}</option>}</For>
                </optgroup>
              </select>
            </label>
            <label><span>What moves</span>
              <select value={chosenAttribute()} disabled={attributes().length === 0} onChange={(event) => setAttribute(event.currentTarget.value)}>
                <For each={attributes()}>{(name) => <option value={name} selected={name === chosenAttribute()} data-no-localize>{name}</option>}</For>
              </select>
            </label>
            <label><span>Sound</span>
              <select value={source()} onChange={(event) => setSource(event.currentTarget.value as SoundLinkSource)}>
                <For each={SOUND_LINK_SOURCES}>{(name) => <option value={name}>{sourceLabels[name]}</option>}</For>
              </select>
            </label>
            <label><span>How</span>
              <select value={mode()} onChange={(event) => setMode(event.currentTarget.value as SoundLinkMode)}
                title={mode() === "Flash" ? "Adds light on the sound" : "Opens the light of the scene with the sound"}>
                <For each={SOUND_LINK_MODES}>{(name) => <option value={name}>{linkModeLabels[name]}</option>}</For>
              </select>
            </label>
            <label><span>Amount <output data-no-localize>{amount()}%</output></span>
              <input type="range" min="5" max="100" step="5" value={amount()} onInput={(event) => setAmount(Number(event.currentTarget.value))} />
            </label>
            <button type="submit" class="primary" disabled={!chosenAttribute()}>Add</button>
          </form>
        </section>

        <section class="autoPanelCard autoPanelVideo" aria-label="Auto VJ">
          <h3>4. Auto VJ</h3>
          <AutoVjStrip {...props.autoVj} />
        </section>
      </div>
    </section>
  );
}
