//! A fresh empty project has no outputs to energize.

pub(crate) fn empty_project_snapshot() -> protocol::EngineSnapshot {
    let mut snapshot = protocol::EngineSnapshot::default();
    snapshot.output.enabled = false;
    for output in &mut snapshot.dmx_outputs {
        output.enabled = false;
    }
    for output in &mut snapshot.video.outputs {
        output.enabled = false;
    }
    snapshot
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_empty_project_has_every_output_disabled() {
        let prepared = crate::prepare_project_load(
            crate::ProjectFile {
                version: crate::PROJECT_FILE_VERSION,
                app: crate::APP_NAME.to_string(),
                operator_policy: None,
                custom_profiles: Vec::new(),
                fixture_groups: Vec::new(),
                snapshot: empty_project_snapshot(),
            },
            crate::ProjectControlMappings::default(),
            "New project".to_string(),
            None,
        )
        .unwrap();
        let canonical = engine::prepare_project_snapshot_persistence(prepared.snapshot).unwrap();
        assert!(canonical.fixtures.is_empty());
        assert!(!canonical.output.enabled);
        assert!(canonical.dmx_outputs.iter().all(|output| !output.enabled));
        assert!(canonical.video.outputs.iter().all(|output| !output.enabled));
        assert!(!canonical.blackout);
    }
}
