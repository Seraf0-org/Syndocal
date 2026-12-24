use super::*;
use crate::tests::MediaAssetA6CommandHarness;
use engine::EngineCommand;

fn project(harness: &MediaAssetA6CommandHarness) -> (ProjectFile, ProjectControlMappings) {
    let coordinator = harness.state.project_coordinator.lock().unwrap();
    let snapshot = harness.state.engine.persistence_snapshot().unwrap();
    (
        crate::project_file_for_save_from_parts(snapshot, &coordinator.ancillary),
        coordinator.mappings.clone(),
    )
}

#[test]
fn a_known_image_returns_the_canonical_hash_after_every_kind_of_edit() {
    let harness = MediaAssetA6CommandHarness::new();
    let mut seen = std::collections::HashSet::new();
    let check = |project: &ProjectFile, mappings: &ProjectControlMappings| {
        let canonical = crate::canonical_project_checkpoint_hash(project, mappings).unwrap();
        for _ in 0..2 {
            assert_eq!(
                crate::project_checkpoint_hash(project, mappings).unwrap(),
                canonical
            );
        }
        canonical
    };
    let (first, mut mappings) = project(&harness);
    seen.insert(check(&first, &mappings));
    for command in [
        EngineCommand::SetLightingMaster(0.25),
        EngineCommand::SetVideoMasterOpacity(0.5),
        EngineCommand::Blackout(true),
        EngineCommand::SetBpm(133.0),
    ] {
        harness.state.engine.send(command).unwrap();
        let (edited, _) = project(&harness);
        assert!(seen.insert(check(&edited, &mappings)), "each edit is new");
    }
    mappings.osc_mappings.push(
        serde_json::from_value(serde_json::json!({
            "address": "/desk/go", "action": "TriggerNextCue", "low": 0.0, "high": 1.0,
        }))
        .unwrap(),
    );
    let (edited, _) = project(&harness);
    assert!(seen.insert(check(&edited, &mappings)), "mappings count too");
    // Going back is not a stale hit either.
    assert!(!seen.insert(check(&first, &ProjectControlMappings::default())));
}

#[test]
fn only_successful_results_are_kept_and_old_ones_leave() {
    let harness = MediaAssetA6CommandHarness::new();
    let (project, mappings) = project(&harness);
    let cache = ProjectCheckpointHashCache::new();
    let get = |project: &ProjectFile, result: Result<&str, &str>| {
        cache.get_or_compute(project, &mappings, || {
            result.map(str::to_string).map_err(str::to_string)
        })
    };
    assert_eq!(get(&project, Err("busy")), Err("busy".into()));
    assert_eq!(get(&project, Ok("a")), Ok("a".into()));
    assert_eq!(get(&project, Err("not asked again")), Ok("a".into()));
    for index in 0..CAPACITY {
        let mut other = project.clone();
        other.snapshot.lighting_master = 0.5 / (index + 1) as f32;
        assert_eq!(get(&other, Ok("b")), Ok("b".into()));
    }
    assert_eq!(get(&project, Ok("c")), Ok("c".into()));
}
