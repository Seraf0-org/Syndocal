import type { AudioReactiveFeature, AudioSpectrumBand, NodeGraphSummary } from "./types";

/** What a link listens to. */
export const SOUND_LINK_SOURCES = ["Low", "Mid", "High", "Level", "Kick", "Snare", "Onset"] as const;
export type SoundLinkSource = typeof SOUND_LINK_SOURCES[number];

/** `Flash` adds light on the sound; `Dim` opens the scene's own light with it. */
export const SOUND_LINK_MODES = ["Flash", "Dim"] as const;
export type SoundLinkMode = typeof SOUND_LINK_MODES[number];

export interface SoundLink {
  source: SoundLinkSource;
  /** Exactly one of the two is set. */
  groupId: string | null;
  fixtureId: number | null;
  attribute: string;
  mode: SoundLinkMode;
  /** 0 to 1: how far the sound moves the light. */
  amount: number;
}

const features: Record<SoundLinkSource, { feature: AudioReactiveFeature; band: AudioSpectrumBand }> = {
  Low: { feature: "LegacyBand", band: "Bass" },
  Mid: { feature: "LegacyBand", band: "Mid" },
  High: { feature: "LegacyBand", band: "High" },
  Level: { feature: "Rms", band: "Bass" },
  Kick: { feature: "KickStrength", band: "Bass" },
  Snare: { feature: "SnareStrength", band: "Bass" },
  Onset: { feature: "OnsetStrength", band: "Bass" },
};
const FULL = 65_535;

/** A link is an ordinary Node Graph (sound in, light out). Without sound the graph does nothing. */
export const soundLinkGraph = (link: SoundLink, id = 0, enabled = true): NodeGraphSummary => ({
  id,
  label: `${link.source} > ${link.groupId ?? `#${link.fixtureId}`} ${link.attribute}`,
  enabled,
  nodes: [
    {
      id: 1, label: link.source, kind: "Audio", x: 8, y: 30,
      audio: {
        source: "Live", ...features[link.source], band_index: 0, gain: 1, bias: 0,
        attack_ms: 0, release_ms: link.source === "Level" ? 250 : 120, gate: 0, curve: "Linear", invert: false, hold_ms: 0,
      },
    },
    {
      id: 2, label: "Light", kind: "Output", x: 76, y: 30,
      output: {
        fixture_ids: link.fixtureId === null ? [] : [link.fixtureId],
        target_group_ids: link.groupId === null ? [] : [link.groupId],
        attribute: link.attribute, video_targets: [],
        low: link.mode === "Flash" ? 0 : Math.round((1 - link.amount) * FULL),
        high: link.mode === "Flash" ? Math.round(link.amount * FULL) : FULL,
        blend_mode: link.mode === "Flash" ? "Add" : "Multiply",
      },
    },
  ],
  edges: [{ from_node: 1, from_port: "value", to_node: 2, to_port: "input" }],
});

/** The link a graph stands for, or null for a graph made any other way. */
export const readSoundLink = (graph: NodeGraphSummary): SoundLink | null => {
  const audio = graph.nodes.find((node) => node.kind === "Audio")?.audio;
  const output = graph.nodes.find((node) => node.kind === "Output")?.output;
  if (graph.nodes.length !== 2 || !audio || !output || audio.source !== "Live" || output.video_targets.length > 0
    || output.fixture_ids.length + output.target_group_ids.length !== 1) return null;
  const source = SOUND_LINK_SOURCES.find((candidate) => features[candidate].feature === audio.feature
    && (audio.feature !== "LegacyBand" || features[candidate].band === audio.band));
  const mode = output.blend_mode === "Add" ? "Flash" : output.blend_mode === "Multiply" ? "Dim" : null;
  if (!source || !mode) return null;
  return {
    source, mode, attribute: output.attribute,
    groupId: output.target_group_ids[0] ?? null, fixtureId: output.fixture_ids[0] ?? null,
    amount: mode === "Flash" ? output.high / FULL : 1 - output.low / FULL,
  };
};

/** Attributes every fixture of the target can take, the brightness first. */
export const soundLinkAttributes = (
  fixtures: readonly { id: number; group_ids: string[]; controls: { attribute: string }[] }[],
  target: { groupId: string | null; fixtureId: number | null },
): string[] => {
  const members = fixtures.filter((fixture) => target.fixtureId !== null
    ? fixture.id === target.fixtureId : fixture.group_ids.includes(target.groupId ?? ""));
  const [first, ...rest] = members.map((fixture) => fixture.controls.map((control) => control.attribute));
  return [...new Set(first ?? [])].filter((attribute) => rest.every((attributes) => attributes.includes(attribute)))
    .sort((a, b) => Number(b === "Dimmer") - Number(a === "Dimmer"));
};
