//! Desk operations an external agent may ask the main window to perform.
//!
//! Each entry names one on-screen action. The renderer runs it through the same
//! controller the button uses, so operator lock, output ownership, leases and
//! project fences stay in force; this table only decides which exact grant a
//! paired client needs. Actions that already have a reviewed canonical operation
//! (blackout, masters, Take, output windows) are deliberately absent.
//! `app/src/agentBridgeOperations.ts` holds the matching handlers and
//! `check-agent-operator-operations.mjs` keeps both sides equal.
use protocol::control_plane::OperationRisk;

pub(crate) const STATE_OPERATION_ID: &str = "syndocal.query.operator.state.v1";
pub(crate) const STATE_SECTIONS: &[&str] =
    &["automation", "fixtures", "inputs", "lighting", "video"];

pub(crate) const OPERATIONS: &[(&str, OperationRisk)] = &[
    ("audio_input.refresh", OperationRisk::R1),
    ("audio_input.start", OperationRisk::R2),
    ("audio_input.stop", OperationRisk::R2),
    ("auto_lighting.configure", OperationRisk::R3),
    ("auto_lighting.control", OperationRisk::R2),
    ("auto_lighting.fix_level", OperationRisk::R2),
    ("auto_vj.configure", OperationRisk::R3),
    ("auto_vj.control", OperationRisk::R2),
    ("clock.set_bpm", OperationRisk::R2),
    ("clock.tap", OperationRisk::R2),
    ("cue.create", OperationRisk::R3),
    ("cue.overwrite", OperationRisk::R3),
    ("cue.release", OperationRisk::R2),
    ("cue.set_details", OperationRisk::R3),
    ("cue.step", OperationRisk::R2),
    ("cue.trigger", OperationRisk::R2),
    ("dmx.apply_universes", OperationRisk::R4),
    ("dmx.refresh", OperationRisk::R1),
    ("fixture.clear_flags", OperationRisk::R2),
    ("fixture.set", OperationRisk::R2),
    ("fixture.set_flag", OperationRisk::R2),
    ("ltc.start", OperationRisk::R2),
    ("ltc.stop", OperationRisk::R2),
    ("midi.control.connect", OperationRisk::R2),
    ("midi.control.disconnect", OperationRisk::R2),
    ("midi.feedback.connect", OperationRisk::R2),
    ("midi.feedback.disconnect", OperationRisk::R2),
    ("midi.mapping.add", OperationRisk::R3),
    ("midi.mapping.remove", OperationRisk::R3),
    ("midi.refresh", OperationRisk::R1),
    ("mtc.start", OperationRisk::R2),
    ("mtc.stop", OperationRisk::R2),
    ("osc.mapping.add", OperationRisk::R3),
    ("osc.mapping.remove", OperationRisk::R3),
    ("osc.start", OperationRisk::R2),
    ("osc.stop", OperationRisk::R2),
    ("sound_link.add", OperationRisk::R3),
    ("sound_link.enable", OperationRisk::R2),
    ("sound_link.remove", OperationRisk::R3),
    ("timeline.seek", OperationRisk::R2),
    ("timeline.select", OperationRisk::R2),
    ("video.clip.stop", OperationRisk::R2),
    ("video.composition.add", OperationRisk::R3),
    ("video.composition.remove", OperationRisk::R3),
    ("video.composition.set_layers", OperationRisk::R3),
    ("video.cue_point.add", OperationRisk::R3),
    ("video.cue_point.jump", OperationRisk::R2),
    ("video.cue_point.remove", OperationRisk::R3),
    ("video.deck.assign", OperationRisk::R2),
    ("video.deck.launch", OperationRisk::R2),
    ("video.deck.mix", OperationRisk::R2),
    ("video.layer.add_generator", OperationRisk::R3),
    ("video.layer.duplicate", OperationRisk::R3),
    ("video.layer.move", OperationRisk::R3),
    ("video.layer.remove", OperationRisk::R3),
    ("video.layer.set_blend", OperationRisk::R3),
    ("video.layer.set_label", OperationRisk::R3),
    ("video.layer.set_state", OperationRisk::R3),
    ("video.media.add_layers", OperationRisk::R5),
    ("video.media.import", OperationRisk::R5),
    ("video.recording.start", OperationRisk::R5),
    ("video.recording.stop", OperationRisk::R4),
    ("video.slot.assign", OperationRisk::R3),
    ("video.slot.cancel_queue", OperationRisk::R2),
    ("video.slot.create", OperationRisk::R3),
    ("video.slot.launch", OperationRisk::R2),
    ("video.slot.queue", OperationRisk::R2),
    ("video.slot.remove", OperationRisk::R3),
    ("video.slot.seek", OperationRisk::R2),
];

pub(crate) fn risk(operation: &str) -> Option<OperationRisk> {
    OPERATIONS
        .binary_search_by(|(name, _)| name.cmp(&operation))
        .ok()
        .map(|index| OPERATIONS[index].1)
}

/// Live transport may run against whatever show is loaded; edits may not.
pub(crate) fn requires_project(risk: OperationRisk) -> bool {
    matches!(
        risk,
        OperationRisk::R3 | OperationRisk::R4 | OperationRisk::R5
    )
}

/// The exact id a grant must name for one operation.
pub(crate) fn operation_id(operation: &str) -> String {
    format!("syndocal.operator.{operation}.v1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_sorted_unique_and_never_read_only() {
        assert!(OPERATIONS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for (name, value) in OPERATIONS {
            assert_eq!(risk(name), Some(*value));
            assert_ne!(*value, OperationRisk::R0, "{name} changes something");
        }
        assert_eq!(risk("video.output"), None);
        assert_eq!(risk(""), None);
    }
}
