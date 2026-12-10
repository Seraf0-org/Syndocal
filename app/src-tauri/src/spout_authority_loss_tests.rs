// Real engine authority with injected output definitions; no SDK/device calls.
#[test]
fn spout_authority_reports_removed_output_and_ownership_loss() {
    let engine = EngineHandle::start_for_tests(protocol::DmxOutputConfig {
        enabled: false,
        ..Default::default()
    });
    let id = 98_312;
    install_injected_spout_output(&engine, id);
    let old = injected_spout_authority(&engine, id);
    engine.remove_video_output_published(id).unwrap();
    assert!(
        matches!(revalidate_output_presentation_authority_classified(&engine, "Spout", &old),
        Err(OutputPresentationRevalidationError::Other(reason)) if reason.contains("removed"))
    );
    let _fence = engine.begin_output_ownership_failure_fence("injected ownership loss");
    assert!(
        matches!(revalidate_output_presentation_authority_classified(&engine, "Spout", &old),
        Err(OutputPresentationRevalidationError::Other(reason)) if reason.contains("authority changed"))
    );
}
