type OperatorCapability = "runtime" | "live" | "authored" | "output" | "file";

/** Desk operations and the capability each exact grant names. Mirrors `agent_operator_operations.rs`. */
export const AGENT_OPERATOR_CAPABILITIES: Readonly<Record<string, OperatorCapability>> = {
  "cue.release": "live",
  "cue.trigger": "live",
  "dmx.apply_universes": "output",
  "dmx.refresh": "runtime",
  "midi.control.connect": "live",
  "midi.control.disconnect": "live",
  "midi.feedback.connect": "live",
  "midi.feedback.disconnect": "live",
  "midi.refresh": "runtime",
  "osc.start": "live",
  "osc.stop": "live",
  "timeline.seek": "live",
  "timeline.select": "live",
  "video.clip.stop": "live",
  "video.composition.add": "authored",
  "video.composition.remove": "authored",
  "video.composition.set_layers": "authored",
  "video.cue_point.add": "authored",
  "video.cue_point.jump": "live",
  "video.cue_point.remove": "authored",
  "video.deck.assign": "live",
  "video.deck.launch": "live",
  "video.deck.mix": "live",
  "video.layer.add_generator": "authored",
  "video.layer.duplicate": "authored",
  "video.layer.move": "authored",
  "video.layer.remove": "authored",
  "video.layer.set_blend": "authored",
  "video.layer.set_label": "authored",
  "video.layer.set_state": "authored",
  "video.media.add_layers": "file",
  "video.media.import": "file",
  "video.recording.start": "file",
  "video.recording.stop": "output",
  "video.slot.assign": "authored",
  "video.slot.cancel_queue": "live",
  "video.slot.create": "authored",
  "video.slot.launch": "live",
  "video.slot.queue": "live",
  "video.slot.remove": "authored",
  "video.slot.seek": "live",
};

/** Reads every desk client needs: tool discovery, state and recording status. */
const DESK_READS = [
  "syndocal.query.control_plane.capabilities.v1",
  "syndocal.query.operator.state.v1",
  "syndocal.query.agent_bridge.runtime.v1",
  "syndocal.query.recording.status.v1",
];

export type AgentDeskPreset = "lighting" | "video";

/** The exact grants one preset installs; each stays an ordinary, revocable grant. */
export const agentDeskPresetGrants = (preset: AgentDeskPreset) => [
  ...DESK_READS.map((operation_id) => ({ operation_id, capability: "read" as const })),
  ...Object.entries(AGENT_OPERATOR_CAPABILITIES)
    .filter(([operation]) => operation.startsWith("video.") === (preset === "video"))
    .map(([operation, capability]) => ({ operation_id: `syndocal.operator.${operation}.v1`, capability })),
];
