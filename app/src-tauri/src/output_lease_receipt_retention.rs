//! Bound the canonical/public receipt pair together. Physical pending barriers
//! and the fixed one-shot probe receipts cannot be evicted by ordinary traffic.
use super::*;

pub(super) fn trim(state: &mut PersistedOutputLeaseReceiptState) -> Result<(), output_lease::OutputLeaseError> {
    while state.receipts.len() > MAX_DURABLE_OUTPUT_LEASE_RECEIPTS {
        // The newest receipt is the operation currently committing. Never
        // report success after evicting the very receipt being published.
        let index = state.receipts.iter().take(state.receipts.len() - 1).position(|receipt| {
            receipt.key.domain != OUTPUT_LEASE_DSF2026_PROBE_DOMAIN
                && receipt.key.domain != OUTPUT_LEASE_DSF2026_PROBE_RECONCILE_DOMAIN
                && !state.managed_exact_both_output_control_pending_terminals.iter().any(|pending| {
                    pending.private_receipt.key == receipt.key || (pending.principal == receipt.key.principal
                        && pending.request_id == receipt.key.request_id
                        && agent_bridge_output::receipt_domain_matches_operation(&receipt.key.domain, &pending.operation_id))
                })
        }).ok_or(output_lease::OutputLeaseError::RequestCapacity)?;
        let evicted = state.receipts.remove(index);
        let before = state.managed_exact_both_output_control_terminals.len();
        state.managed_exact_both_output_control_terminals.retain(|terminal| {
            !matches!(&terminal.response, OutputControlResponseV2::Receipt(public)
                if terminal.principal == evicted.key.principal && public.request_id == evicted.key.request_id
                    && agent_bridge_output::receipt_domain_matches_operation(&evicted.key.domain, &public.operation_id))
        });
        if before != state.managed_exact_both_output_control_terminals.len() {
            // A retired physical terminal must never become a fresh physical
            // request after its last ordinary receipt leaves this origin.
            if let Some(origin) = state.origins.iter_mut().find(|origin| {
                origin.principal == evicted.key.principal && origin.domain == evicted.key.domain
            }) { origin.retired_physical_replay_guard = true; }
        }
    }
    Ok(())
}

/// Renderer principals are minted per page load (`renderer:<random UUID>`) and
/// the webview never outlives the backend process, so after a restart no
/// renderer can retry under a previous process's principal. An origin kept only
/// by its retired physical replay guard is therefore unreachable once loaded by
/// a new process. Dropping it at load keeps per-launch origins from filling the
/// bounded origin table, which otherwise rejects every later output-control
/// request with `RequestCapacity` (surfaced as `internal`). Origins with a
/// receipt, a Pending barrier, an active replay guard or a retained public
/// terminal, and every non-renderer principal, are kept.
pub(super) fn drop_unreachable_retired_renderer_origins(state: &mut PersistedOutputLeaseReceiptState) -> usize {
    let before = state.origins.len();
    let PersistedOutputLeaseReceiptState {
        origins, receipts, pending, managed_exact_both_output_control_terminals: terminals,
        managed_exact_both_output_control_pending_terminals: pending_terminals, ..
    } = state;
    origins.retain(|origin| {
        let unreachable = origin.retired_physical_replay_guard
            && !origin.replay_guard
            && origin.principal.starts_with("renderer:")
            && !receipts.iter().any(|receipt| receipt.key.principal == origin.principal && receipt.key.domain == origin.domain)
            && !pending.iter().any(|row| row.key.principal == origin.principal && row.key.domain == origin.domain)
            && !terminals.iter().any(|terminal| terminal.principal == origin.principal)
            && !pending_terminals.iter().any(|terminal| terminal.principal == origin.principal);
        !unreachable
    });
    before - origins.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> PersistedOutputLeaseReceiptState {
        let mut state = serde_json::from_str(include_str!("../tests/fixtures/output-receipt-retention.json")).unwrap();
        assert!(migrate_output_lease_receipt_state_to_current(&mut state).unwrap());
        state
    }
    #[test]
    fn full_journal_advances_public_private_receipts_atomically_and_keeps_replay_guard_after_restart() {
        let mut state = fixture();
        validate_output_lease_receipt_state(&state).unwrap();
        let original = state.receipts[0].clone();
        for id in 1..=MAX_DURABLE_OUTPUT_LEASE_RECEIPTS + 2 {
            let mut receipt = original.clone();
            receipt.key.request_id = original.key.request_id + id as u64;
            receipt.audit_sequence += id as u64;
            OutputLeaseDurableReceiptJournal::record_receipt_in_candidate(&mut state, &receipt).unwrap();
            validate_output_lease_receipt_state(&state).unwrap();
        }
        assert_eq!(state.receipts.len(), MAX_DURABLE_OUTPUT_LEASE_RECEIPTS);
        assert!(state.managed_exact_both_output_control_terminals.is_empty());
        for id in 1..=MAX_DURABLE_OUTPUT_LEASE_RECEIPTS {
            let mut receipt = original.clone();
            receipt.key.domain = "retention-other-domain".to_string();
            receipt.key.request_id += id as u64;
            receipt.audit_sequence += id as u64;
            OutputLeaseDurableReceiptJournal::record_receipt_in_candidate(&mut state, &receipt).unwrap();
        }
        let reloaded = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        validate_output_lease_receipt_state(&reloaded).unwrap();
        let mut journal = OutputLeaseDurableReceiptJournal::in_memory(); journal.state = reloaded;
        let origin = journal.state.origins.iter().find(|origin| origin.principal == original.key.principal && origin.domain == original.key.domain).unwrap();
        assert!(origin.retired_physical_replay_guard);
        assert!(journal.origin_is_retained(origin));
        assert!(origin.high_water_request_id > original.key.request_id);
        let retired = OutputLeaseRequest::from_action(original.key.principal.clone(), original.key.domain.clone(),
            original.key.request_id, OutputLeaseRequestAction::ObserveExpiry { lease_id: original.lease_id.unwrap() }).unwrap();
        assert_eq!(journal.lookup(&retired), Err(output_lease::OutputLeaseError::ReceiptNotRetained));
    }
    #[test]
    fn legacy_two_migrates_once_and_future_or_mislabeled_guards_are_rejected() {
        let state = fixture(); assert_eq!(state.version, 3);
        let mut current = state.clone(); assert!(!migrate_output_lease_receipt_state_to_current(&mut current).unwrap());
        let mut future = state.clone(); future.version = 4; assert!(migrate_output_lease_receipt_state_to_current(&mut future).is_err());
        let mut invalid = state; invalid.version = 2; invalid.origins[0].retired_physical_replay_guard = true;
        assert!(migrate_output_lease_receipt_state_to_current(&mut invalid).is_err());
    }
    #[test]
    fn restart_drops_only_unreachable_retired_renderer_origins_and_reopens_capacity() {
        let mut state = fixture();
        let retired = |principal: String, high_water_request_id: u64| PersistedOutputLeaseReceiptOrigin {
            principal, domain: OUTPUT_LEASE_OUTPUT_CONTROL_DOMAIN.to_string(), high_water_request_id,
            replay_guard: false, retired_physical_replay_guard: true,
        };
        let receipt_owner = state.origins[0].principal.clone();
        while state.origins.len() < MAX_DURABLE_OUTPUT_LEASE_ORIGINS - 1 {
            let id = state.origins.len() as u64;
            state.origins.push(retired(format!("renderer:dead-{id}"), id));
        }
        // A non-renderer principal keeps its guard: it may outlive the process.
        state.origins.push(retired("agent:persistent".to_string(), 1));
        assert_eq!(state.origins.len(), MAX_DURABLE_OUTPUT_LEASE_ORIGINS);
        validate_output_lease_receipt_state(&state).unwrap();

        let lease_id = state.receipts[0].lease_id.unwrap();
        let fresh = || OutputLeaseRequest::from_action("renderer:new-launch".to_string(), OUTPUT_LEASE_OUTPUT_CONTROL_DOMAIN.to_string(),
            1, OutputLeaseRequestAction::ObserveExpiry { lease_id }).unwrap();
        let mut full = OutputLeaseDurableReceiptJournal::in_memory(); full.state = state.clone();
        assert_eq!(full.prepare(&fresh()), Err(output_lease::OutputLeaseError::RequestCapacity));

        let dropped = drop_unreachable_retired_renderer_origins(&mut state);
        assert_eq!(dropped, MAX_DURABLE_OUTPUT_LEASE_ORIGINS - 2);
        validate_output_lease_receipt_state(&state).unwrap();
        let kept = state.origins.iter().map(|origin| origin.principal.as_str()).collect::<Vec<_>>();
        assert_eq!(kept, [receipt_owner.as_str(), "agent:persistent"]);
        let mut reopened = OutputLeaseDurableReceiptJournal::in_memory(); reopened.state = state;
        assert_eq!(reopened.prepare(&fresh()), Ok(OutputLeaseDurablePrepareResult::Fresh));
    }
    #[test]
    fn one_shot_probe_receipts_survive_ordinary_receipt_pressure() {
        let mut state = fixture();
        state.managed_exact_both_output_control_terminals.clear();
        state.receipts[0].key.domain = OUTPUT_LEASE_DSF2026_PROBE_DOMAIN.to_string();
        let pinned = state.receipts[0].clone();
        for id in 1..=MAX_DURABLE_OUTPUT_LEASE_RECEIPTS + 2 {
            let mut receipt = pinned.clone(); receipt.key.domain = OUTPUT_LEASE_OUTPUT_CONTROL_DOMAIN.to_string();
            receipt.key.request_id += id as u64; state.receipts.push(receipt); trim(&mut state).unwrap();
        }
        assert!(state.receipts.iter().any(|receipt| receipt.key == pinned.key));
        assert_eq!(state.receipts.len(), MAX_DURABLE_OUTPUT_LEASE_RECEIPTS);
    }

    #[test]
    fn journal_with_a_retired_blackout_release_terminal_still_loads() {
        let mut raw: serde_json::Value = serde_json::from_str(include_str!(
            "../tests/fixtures/output-receipt-retention.json"
        ))
        .unwrap();
        let mut retired = raw["managed_exact_both_output_control_terminals"][0].clone();
        retired["response"]["receipt"]["operation_id"] =
            serde_json::Value::from("syndocal.output.blackout.release.v2");
        for list in [
            "managed_exact_both_output_control_terminals",
            "managed_exact_both_output_control_pending_terminals",
        ] {
            raw[list].as_array_mut().unwrap().push(retired.clone());
        }
        let undropped = serde_json::from_value::<PersistedOutputLeaseReceiptState>(raw.clone())
            .map_err(|error| error.to_string())
            .and_then(|mut state| {
                migrate_output_lease_receipt_state_to_current(&mut state)?;
                validate_output_lease_receipt_state(&state)
            });
        assert!(
            undropped.is_err(),
            "a retired-operation terminal must not validate as-is"
        );

        drop_retired_output_control_terminals(&mut raw);
        let mut state: PersistedOutputLeaseReceiptState = serde_json::from_value(raw).unwrap();
        migrate_output_lease_receipt_state_to_current(&mut state).unwrap();
        validate_output_lease_receipt_state(&state).unwrap();
        assert_eq!(state.managed_exact_both_output_control_terminals.len(), 1);
        assert!(state
            .managed_exact_both_output_control_pending_terminals
            .is_empty());
        let kept =
            serde_json::to_value(&state.managed_exact_both_output_control_terminals[0]).unwrap();
        assert_eq!(
            kept["response"]["receipt"]["operation_id"],
            protocol::control_plane_command::OUTPUT_BLACKOUT_SET_OPERATION_ID
        );
    }
}
