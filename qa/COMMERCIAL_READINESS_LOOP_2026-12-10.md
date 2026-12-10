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
  blackout false. Superseded by the round 7 finding below (the USB-DMX
  hypothesis was wrong: those paths set last_error, which stays null).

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

## Round 7 — done

- CI: the DJ Link generic tests captured their unchanged-engine baseline from
  the pre-startup placeholder snapshot; both now wait for
  `wait_for_test_engine_startup`. Run 48477808389 was the loop's first fully
  green Cross-platform run (Ubuntu and Windows).
- Control > Both footer carries the same Safety blackout / Blackout / Outputs
  live badge as Control > Timeline, inline on the footer line.
- Security pairing readout says None (なし) instead of English "none".
- Launch-time DMX safety blackout: every project replacement runs the output
  lease keepalive fail-stop (`execute_current_boundary` → `request_safety_blackout`,
  pinned with a temporary backtrace from `load_startup_project`), which raises
  the S0 latch to retire the outgoing outputs; only an empty New project ever
  released it, so VL2027 opened with the stage dark. The owner decided the
  separate safety blackout is unnecessary. Stage 1 (done):
  `replace_prepared_project_snapshot` now releases the exact latch its own
  replacement raised once the new project is published (a latch already
  engaged before the replacement is left alone). Verified on a project copy:
  `safety_blackout_engaged` false at launch; top-bar DMX toggles ordinary
  blackout on and off. Control > Timeline/Both and the Setup DMX header show
  ordinary Blackout / Outputs live, never 安全ブラックアウト. Full app Rust
  suite: 2370 passed.
- Stage 1 regression found and fixed: USB-DMX cables start, stop, rebind and
  recover only while the engine's zero-first S0 latch is engaged, and the
  operator had no engage control once project open stopped leaving it latched.
  Setup DMX Apply and the legacy worker stop now hold the latch themselves for
  the duration of the change and always release it afterwards
  (`holdOutputsForUsbChange`, `applyDmxUniverseTable` `holdOutputs`); covered
  by check-dmx-universe-apply. Not exercised on hardware (no USB-DMX device on
  this PC).
- Stage 2 (done, owner: 「そもそも完全に機能として消し飛ばしていい」): the S0
  feature is gone. Removed the `safety_blackout_engage_v1` and
  `release_blackout_output_control_v2` commands, the engine S0 authority and
  publications, the keepalive `RequestSafetyBlackout` fail-stop step, the
  `safety_blackout_engaged` snapshot field, the agent capability/risk, the
  frontend controller and USB-DMX hold, the Control > Timeline Blackout card
  (it sat below the fold), the native safety-pressure QA lane, the orphaned
  copy and the pinned counts. USB-DMX fault recovery now relies on the
  per-cable zero latch cleared by a fresh initial zero; ownership-loss
  fail-stop relies on the failure fence and retirement. Old journals holding
  release terminals load (the retired entries are dropped). Fence wire still
  accepts the legacy `safety_blackout_epoch/generation` keys. USB-DMX
  start/stop/fault still needs a hardware check (no device on this PC).
- The status line 「出力の管理が異常停止したままです。」 appears only after a
  renderer reload (the probe's locale switch); a normal launch shows
  「プロジェクトを読み込みました」. Not seen in operator use.

## Round 8 — done (Control > Timeline fit, Japanese source and attribute pass)

- Control > Timeline playback: the card header (title and PLAYING/STOPPED
  badge) is gone; the pane header already shows run state and clock. The
  transport and cue list sit side by side at every width (container query
  stacks the buttons 2×2 below 1240 px), so nothing needs scrolling at
  1366×768, 1600×900 or 1920×1080 in the browser preview, Japanese locale.
  Commit 28fae0a7.
- Japanese source pass: setMessage literals and templates were extracted and
  run through translateUiText. 387 of 2887 strings were English; after the
  `{}`-placeholder table (`japaneseMessageTemplates`) and the "prefix: detail"
  table, 99 remained. About a dozen of those were operator messages and were
  fixed by hand; the rest are identifiers, technical text, and templates whose
  ternary branches are covered by separate entries. Commits fca77db6,
  91fe6b75.
- Attribute pass (title, aria-label, placeholder, option) over every
  workspace and tab in the cue-recall fixture: Setup descriptions, I/O
  summaries, corner-pin/aspect/keystone controls, bank/scene controls and the
  Show Clock pill (now localized, same terms as elsewhere: 同期中 / 待機 /
  保護中) are Japanese. Left English on purpose: waveform names, "Position
  ms", protocol names, patch-map cell tooltips (U/A addresses), capability
  identifiers.
- User names: text render sites mostly carry `data-no-localize` (564 marks;
  a grep of six common JSX shapes found no unmarked text site). Attributes
  are different: 48 `title`/`aria-label` sites take a label directly, and
  some hold cue, bank or clip names. One-word catch-all templates ("Stop {}",
  "Preview {}", "Selected {}") were removed so they cannot rewrite names such
  as "Stop Strobe". The mapping-summary and "Area: description" patterns only
  fire on their real shapes, so "Stage Wash / A1 / 9ch" or "Video: Intro"
  stay as typed; check-localization pins these names. The clip Stop/Preview
  aria-labels are screen-reader only and stay English. Exact dictionary words
  ("Camera", "Still", "Group N") would still rewrite a name that is exactly
  that word.
- Re-scan (text, title, aria-label, placeholder, option) over every
  workspace and sub-tab in the cue-recall, timeline, workspace-operator and
  patch fixtures: what remains is user data (fixture, cue, bank, clip and
  composition names, profile names), console and attribute terms, protocol
  names, capability identifiers, an example file path, and the
  browser-preview-only backend message. Video output mapping summaries,
  patch placeholders, the "Pending fixture" patch tooltip and the
  "CHECKING · … · …" audio tooltip are now Japanese.
- Translation cost: a string that misses the dictionary takes about 21 µs
  (20000 timecode strings in 431 ms, Node), acceptable for DOM updates.
- PID 46300 (the previous release) had exited by 23:07 with no Application
  Error or WER entry in the event log; treated as a normal close. VL2027 load
  after relaunch is inferred from a `project_publication` transition at
  launch, not confirmed on screen.
- Checks: static chain 52/52, tsc clean, check-localization,
  check-in-app-dialog, check-workspace-operator. check-workspace-header-browser
  needs Playwright, which is not installed locally; the clock pill fit was
  measured in the preview instead, including the longest running label
  (同期切れ / 保護中, 113 px, no truncation). The Show Clock tooltip state
  word is Japanese too.

## Owner checks (not verifiable from this session)

Layout and Japanese were verified in the browser preview only. Still needed
on the real machine:

- Control > Timeline in the native window at the owner's real split height.
- The lock-overlay blackout and Standby ↔ Both switching in the native app.
- USB-DMX start, stop, rebind and cable-pull recovery on hardware (no device
  on this PC).
- The native harness lanes (they need an isolated QA build and maximize the
  window).

## Next rounds

- Control > Timeline: done — transport and cue list now sit side by side and
  fit without scrolling (round 8); the pane header carries state and clock.
- Output-lease RetainedFaulted after a renderer reload: reload-only (see
  round 7); operators do not reload the renderer. Left for the owner.
- Edit > Timeline transport shows no numeric timecode while playing (unsure).
- Security: "選択中: none" done (なし). Grant capability options (read,
  runtime, live...) are protocol identifiers, left as is.
- Timeline toolbar Speed/Repeat resize modes have no group caption.
- Control > Both safety state: done (round 7).
