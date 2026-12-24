//! Live output levels the operator drives from this machine's own screen:
//! blackout, the Lighting/Video masters and the group submasters.
//!
//! These only change the level of an output that is already running, exactly
//! like the mapped MIDI controls admitted by `midi_live_level_command`. They
//! take the project admission gate only for the engine send, so a blackout
//! reaches the outputs at once and OSC/MIDI commands are not dropped behind a
//! whole-project check. Output routing, ownership and enabling stay on the
//! OutputControl R4 path.
use super::{lock_project_external_command_admission, normalize_control_group_id, AppState};
use engine::EngineCommand;
use protocol::control_plane_command::OutputControlTargetRoleV1;
use serde::Deserialize;
use std::time::{Duration, Instant};

const BLACKOUT_CONFIRMATION_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum LiveOutputLevelV1 {
    Blackout {
        target: OutputControlTargetRoleV1,
        enabled: bool,
    },
    LightingMaster {
        level: f32,
    },
    GroupSubmaster {
        group_id: String,
        level: f32,
    },
    VideoMaster {
        level: f32,
    },
}

impl LiveOutputLevelV1 {
    fn target(&self) -> OutputControlTargetRoleV1 {
        match self {
            Self::Blackout { target, .. } => *target,
            Self::LightingMaster { .. } | Self::GroupSubmaster { .. } => {
                OutputControlTargetRoleV1::Lighting
            }
            Self::VideoMaster { .. } => OutputControlTargetRoleV1::Video,
        }
    }

    fn into_command(self) -> Result<EngineCommand, String> {
        let unit = |level: f32| {
            (level.is_finite() && (0.0..=1.0).contains(&level))
                .then_some(level)
                .ok_or_else(|| "Output level must be between 0 and 1".to_string())
        };
        Ok(match self {
            Self::Blackout { target, enabled } => match target {
                OutputControlTargetRoleV1::Lighting => EngineCommand::Blackout(enabled),
                OutputControlTargetRoleV1::Video => EngineCommand::SetVideoBlackout(enabled),
                OutputControlTargetRoleV1::Both => EngineCommand::SetAllBlackout(enabled),
            },
            Self::LightingMaster { level } => EngineCommand::SetLightingMaster(unit(level)?),
            Self::GroupSubmaster { group_id, level } => EngineCommand::SetGroupSubmaster {
                group_id: normalize_control_group_id(group_id)?,
                level: unit(level)?,
            },
            Self::VideoMaster { level } => EngineCommand::SetVideoMasterOpacity(unit(level)?),
        })
    }
}

/// Send one live level. The machine must currently own the targeted outputs;
/// a Standby or fenced machine is refused before anything reaches the engine.
pub(crate) fn set_live_output_level(
    state: &AppState,
    level: LiveOutputLevelV1,
) -> Result<(), String> {
    let target = level.target();
    let blackout = match &level {
        LiveOutputLevelV1::Blackout { enabled, .. } => Some(*enabled),
        _ => None,
    };
    let command = level.into_command()?;
    {
        let _external_admission = lock_project_external_command_admission(state)?;
        let _lighting = (target != OutputControlTargetRoleV1::Video)
            .then(|| state.engine.acquire_lighting_output())
            .transpose()?;
        let _video = (target != OutputControlTargetRoleV1::Lighting)
            .then(|| state.engine.acquire_video_output())
            .transpose()?;
        let mutates_persistence = command.mutates_persistence_snapshot();
        state
            .engine
            .send(command)
            .map_err(|error| error.to_string())?;
        if mutates_persistence {
            state
                .project_external_command_admission
                .note_admitted_external_command();
        }
    }
    // Outside the gate: the caller's next snapshot read must show the new
    // blackout, but nobody else waits for that.
    match blackout {
        Some(enabled) => confirm_blackout_is_visible(state, target, enabled),
        None => Ok(()),
    }
}

/// Wait for the engine's own regular publication. An acknowledged publication
/// is not used: on a large project it was observed to fail repeatedly although
/// the blackout itself had been applied.
fn confirm_blackout_is_visible(
    state: &AppState,
    target: OutputControlTargetRoleV1,
    enabled: bool,
) -> Result<(), String> {
    let deadline = Instant::now() + BLACKOUT_CONFIRMATION_TIMEOUT;
    loop {
        let (lighting, video) = state.engine.published_blackout();
        let visible = match target {
            OutputControlTargetRoleV1::Lighting => lighting == enabled,
            OutputControlTargetRoleV1::Video => video == enabled,
            OutputControlTargetRoleV1::Both => lighting == enabled && video == enabled,
        };
        if visible {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err("The blackout was sent, but the engine did not confirm it".to_string());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(test)]
#[path = "live_output_levels_tests.rs"]
mod tests;
