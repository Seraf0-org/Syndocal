# Commercial readiness loop (2026-12-10)

Owner request: keep improving bugs and UI clutter until the app is fit to sell,
using a Fable advisor review. Each round fixes one batch, verifies it in the
native app with VL2027 loaded, commits, and re-audits only the touched screens.
The loop stops when no S/M item with real user impact remains.

Audit input: Fable review of every workspace screenshot (2560x1504, VL2027,
38 fixtures). Capture rule: click only `data-workspace-option`,
`data-control-mode-option` and named tabs; a generic-button sweep once pressed
`+ Scene` (an autosave backup at 11:55 holds that dirty state; the `.sdc` was
never written).

## Round 1 — done

| Item | Result | Commit |
| --- | --- | --- |
| Listing devices tore down Follow PROGRAM Timeline audio ("Topology changed") | Fixed, unit test, native check shows "Waiting for PROGRAM" after Setup > Audio | 1d9bf166 |
| Status line full path / internal counts | File name only | 85b33197 |
| Media health paths, hash jargon, KiB | Folder + name, plain states, KB/MB | 85b33197 |
| Perform "Not verified: N" when N=0, conflicting empty-video hints | Hidden at 0; one hint | 85b33197 |
| Audio setup developer wording | Rewritten | 85b33197 |
| "REPLACE G…" badge clip, lowercase Follow state | "Replace", capitalised | 85b33197 |
| DMX "1 outputs", "Device unavailable" | "1 output", "Not connected" | 85b33197 |

Not run: `check-media-health-browser.mjs` (Playwright is not installed here).

## Round 2 — done

- The Setup DMX card read the legacy single-output `enabled` flag, so it said
  "Output disabled" whatever the universe table held. It now derives one state
  from the table's own truth: Status unavailable > Fault > Not connected >
  Blackout > Output on > Output off / No universes (`dmxConnectionState`,
  rules tested in `check-dmx-universe-table.mjs`). Native check with VL2027:
  card "Not connected" (warning) matches the COM5 row.
- Audio header vs Timeline route: the contradiction came from the false
  "Topology changed" fixed in round 1; no separate change.
- Top-bar DMX / VID / ALL already carry state tooltips, aria-pressed and an
  engaged style; left unchanged.
- `check-vj-first-run.mjs` fails on the unchanged baseline too (its
  `createFirstRunVjShow` anchor no longer exists); not caused by this loop.

## Round 3 — done

- Sync: heading "Output from this computer"; while output is on, the greyed-out
  Enable Output primary is replaced by an "Output is on" state in the same
  slot, so Standby keeps its half width instead of becoming a full-width
  primary. Standby/lease/takeover disclosures were already collapsed.
- Edit > Lighting attributes: with fixtures patched the empty text says
  "Select a fixture on the stage or a group above."
- Perform shortcuts dialog: notes are spaced paragraphs and Close sits 24 px
  below the last one.
- The suspected blackout flicker was the verification probe pressing the
  top-bar DMX button (its "DMX" text matched first); not an app bug.

## Round 4 — done (second Fable audit: Setup Lighting/Video/Security, Edit Video/Timeline, Control Lighting/Both/Timeline)

- Edit > Video: the Clips header said "0 available" while counting layers; it
  now says "N layers". Media Properties shows the availability label
  ("Not checked", "Verified", ...) instead of the raw kind id.
- Control > Both: the Lighting card's transport pill is "TIMELINE STOPPED /
  PLAYING" (it is the timeline state); footer reads "DMX outputs on 0/1 ·
  Video outputs on 0/0".
- Stage readout: value before noun ("38 fixtures 0 surfaces 9 objects"); the
  duplicate "Tool Select" readout is gone (the tool rail shows it).
- New Output screen picker shows "Display 2 · 1920x1080", not `\\.\DISPLAY2`.
- Timeline loop readout says "LOOP OFF" rather than a bare "OFF".
- DMX table: "Refresh status" merged into "Rescan devices" (USB state also
  polls every 2 s).
- Visible "(s)" plurals fixed in Setup Video, Edit Video, patch map and the
  stage Selections count.

## Round 5 — done

- Edit > Video Media Properties: Layer groups sits in its own closed
  disclosure under the empty state; its form legend is "New layer group".
- Control > Lighting desk toggle reads LAYOUT / PERFORM (with tooltips), so it
  no longer shares EDIT/LIVE with the fader write-mode header.
- Setup > Security: plain-language intro and headings ("Pair an AI client",
  "Paired AI clients", "Client name"); grant and consent sections are marked
  "(advanced)". Folding them into a disclosure was not done:
  `ui-density-batch2-contract.mjs` requires those controls to stay reachable
  by scrolling the panel (security-advanced phase), so that needs a contract
  change first.

## Consolidation after round 5

- Ran every static `scripts/*.mjs` check that needs no browser or app launch
  and compared against `4e24a029` (before round 1) and `b08a245a`.
  29 fail at HEAD; 24 of those already failed before round 1 (environment or
  platform checks such as macOS artifacts, ASIO, warning ratchet). Rounds 3–5
  added none. Rounds 1–2 added five, now fixed:
  - `projectControlMappingsAuthorityBridge.ts` imported `./mediaFileTypes`
    without the `.ts` extension that Node's type-stripping loader needs, which
    broke check-project-authority, check-project-mapping-cas-recovery,
    check-project-mapping-flush-single-flight and check-project-recovery-e3.
  - check-empty-state-guidance pinned the old TouchVideoPanel text that
    pointed at a "Setup > Output" tab that does not exist.
- The Edit Video FX empty state now points at Import Media like the Control
  video empty state.
- Fresh launch shows the DMX safety blackout engaged with the project's own
  blackout false. The engine latches safety blackout when a bound USB-DMX
  cable fails activation (`independent_usb_dmx.rs`), and COM5 is absent on
  this machine; most likely that, not the earlier probe misclick. Not proven.

## CI recovery (pre-existing breaks)

Every push in this loop cancelled the previous Cross-platform run, so no run
finished until a0074e01. Its Ubuntu job then failed in `check:release:static`
on breaks that predate the loop:
- `set_fixture_selections` (84aa0221) grew the frontend invoke manifest to 516
  and the renderer-ticketed classification to 138 without updating
  check-ai0-source-coverage, check-frontend-command-routing and
  check-ai7-adversarial-proof. Counts and the routing ledger comment updated.
- check-timeline-follow-runtime still matched the hardcoded "Pedal 1待機中"
  that 5ccb74a9 replaced with "Waiting for Pedal 1" (localized to the same
  Japanese). Assertion follows the English source string.
`pnpm run check:release:static` now passes locally end to end.

## Round 6 — done (Fable audit of the Japanese UI with a group picked and the timeline playing, on a project copy)

- Control > Timeline cue list scrolls its own scrollport to the active (else
  next) cue as playback moves; it stayed on LX01 while B01 ran.
- Japanese: In/Out now イン/アウト (dimmer and video master quick buttons,
  curve tangents, fade edges; it read 入力/出力). One term 安全ブラックアウト
  (was also セーフティブラックアウト). "Timeline fires in" → 自動実行まで
  (was 発火). Next card label is 次のキュー. Media Library sentences use
  メディアライブラリ. Sidecar count reads 接続中のAIクライアント.
- The engine error "Managed output authority is already Faulted and remains
  retained" has a Japanese line. It appeared only after the probe reloaded
  the renderer to switch locale; normal launches showed "Loaded project".
- 検索 and 新しいユニバース captions no longer wrap mid-word.
- Left as designed: Speed/Half/Full/Dimmer/Color... and the "label, U1 A24,
  group" placeholder are in check-localization's locale-invariant console
  vocabulary.

## Next rounds

- Control > Timeline: done — the pane header carries the transport state and
  running timecode, so the clock stays visible when the Timeline card sits
  below the fold (the upper pane is ~250 CSS px tall at the default split; a
  side-by-side reflow could not fit at 674 CSS px column width).
- Investigate the output-lease RetainedFaulted state after a renderer reload.
- Edit > Timeline transport shows no numeric timecode while playing (unsure).
- Security: "選択中: none" and grant capability options are English.
- Timeline toolbar Speed/Repeat resize modes have no group caption.
- Control > Both shows no safety-blackout state while Timeline does.
