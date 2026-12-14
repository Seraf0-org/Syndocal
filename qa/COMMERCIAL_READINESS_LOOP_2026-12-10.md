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

## Round 9 — lighting and VJ workflows (owner: "照明、VJ共に完璧に")

Stop condition: each workflow below passes end-to-end in the native build
with no S/M defect, stale checks are repaired, and CI is green. Work on
project copies only, click named controls only, and keep outputs Off.

- Lighting: patch -> scene -> FX -> bank trigger and live modifiers ->
  timeline -> save/reload.
- VJ: first-run import -> Preview -> Take/Program -> layer FX -> output FX
  -> crossfade -> missing-media relink -> save/reload.

Progress:

- `check-vj-first-run.mjs` had three stale anchors (the first-run function
  now takes dropped paths; the picker phase depends on them; the staging
  check also compares the slot). The behaviour it guards is intact: a
  successful P retry clears the first-run Preview failure
  (`clearVjFirstRunPreviewFailure`). Competitive-review rank 2 is closed.
- Edit > Timeline toolbar: the running position (`m:ss.mmm / total`) now
  sits beside the transport instead of inside the tools disclosure, and the
  stretch modes read Stretch / Repeat (ストレッチ / 繰り返し) instead of a
  pinned-English "Speed" beside a translated "Repeat". No toolbar overflow
  at 1280x720 or 1600x900 (browser preview). Under a minute the position
  now also reads `0:14.516`, not `14.516s` beside `4:22.494`.

Native evidence (release build driven over the WebView2 debug port, test
media generated with ffmpeg, project copies in the session scratchpad):

- VJ first run: dropping three clips builds a show. Fixed: Take stayed
  disabled after the first run and after P on a layer, because the
  Preview staged the layer without its clip slot; P now stages the
  layer's active (or default) slot, so Take reads "Take Preview" and puts
  the clip live.
- Fixed: media health read "Not checked" for clips the first run had just
  imported and verified; the first run now records them as verified.
- Fixed: the Program monitor was black with no reason when the output is
  Off or blacked out; it now says so and where to change it.
- Fixed: status lines named internal ids ("Launched video clip slot 3",
  "Triggered cue 7", "Removed cue 12", FX "on layer 2"); they now name the
  clip, scene, fixture or layer. A built-in FX Add no longer replaces its
  own message with "Updated video preview diagnostics."
- Fixed: Add in the FX browser while a Try audition was open on the same
  layer left the audition panel ("PREVIEW ONLY", A/B) comparing against a
  chain Program no longer had; Add now ends that audition.
- Lighting on the VL2027 copy (DMX outputs disabled, USB only): scene
  trigger, FX scene with Speed/Size/Phase live modifiers (LIVE + Reset
  shown), add scene, timeline play/pause all work.
- **S fix — save could fail silently-in-effect.** Save, Save As, templates,
  update backups and the 60 s autosave backup share one durable
  publication intent slot but were not serialised. Ctrl+S during an
  autosave backup (a ~3 s window) settled the other request's intent;
  the save reported "The local project publication acknowledgement changed
  before it was cleared" / "...was not available for durable
  acknowledgement" and the file was not written (reproduced twice on the
  native build). All publications and startup recovery now run through
  one queue; `check-project-publication-e4.mjs` asserts it.
- Fixed: a 1 s Crossfade between two clips on one layer runs (about 1.05 s
  from Take to the incoming clip reading LIVE), but the incoming cell read
  "Queued" meanwhile and the status line kept naming the outgoing clip.
  The cell now reads "Fading in" (◐) and the status names the incoming clip.
- Save and reload: a scene added to the VL2027 copy survives Ctrl+S and
  reopening the file (10 scenes in Base Color after reload).
- Publication queue follow-up: the autosave backup now skips (no 60 s
  attempt reserved) while any publication is in flight instead of queueing,
  so an open Save As dialog cannot stall recovery checkpoints.
- Fixed: Add in the FX browser ended an open Try audition even when the Add
  was refused; it now ends it only when the layer's chain changed.
- Crossfade pixels: with a local Spout test output added to the copy (no
  screen, no network), Program frames across a 3 s Crossfade blend bars into
  mandel (faint at 0.7 s, about half at 1.5 s, mandel alone at 3.6 s). The
  debug preview (`get_debug_video_preview`) renders without transitions and
  is not evidence for Takes.
- **M fix — selects showed the wrong value after a workspace switch.** Solid
  assigns a bound `value` before `<For>` options exist, so the select fell
  back to its first option and never re-synced: the Perform Transition read
  "Cut" while Take ran the stored Crossfade/Dip, and a layer blended Screen
  read "Normal" (both reproduced natively). About 130 selects use this
  pattern. `selectValueSync.ts` (installed at startup beside `rangeFill`)
  remembers each programmatic value and re-applies it when options arrive
  or are replaced; an operator's own pick is never overridden.
- Fixed: switching the new-output type from Display to NDI/Spout kept the
  screen-derived name ("Display 2") on the sender.
- Library "Add layer" creates layers at 0 % so a layer added mid-show does
  not reach Program; Take reveals it (verified: 0 % -> 100 % on Take).
- Native verification of the select fix: Perform Transition Crossfade and
  layer blend Screen both survive two workspace switches.
- FX Try -> Add: Add ends the audition, the FX tab shows LIVE Invert, status
  "Added FX Invert to bars.".
- Missing media: moving a library clip away and pressing Verify All marks it
  Missing ("5 verified, 1 need attention"); restoring it returns Verified.
  The Relink picker is a native dialog (owner check).
- **M fix — live controls remounted on every snapshot poll.** Control >
  Lighting placed group faders (13/13) and the Output/Composition/Group/Bus
  FX panels were rebuilt several times a second because polling hands in
  fresh objects and `<For>` keys by identity. A fader drag could be cut off
  and the FX panels closed themselves, dropping the picked FX. The touch
  surface memo now keeps the previous surface while its content is equal;
  the scoped FX lists use `<Index>`. Native survey after the fix: 0 of 151
  visible controls remounted across Edit/Control/Setup Video and Control
  Lighting.
- **M fix — Output FX could only come from an ISF file.** Output,
  Composition, Group and Bus FX panels now offer the built-in shaders
  (Built-in FX -> Add FX). Native: Invert on the local Spout test output
  inverts Program (layer Invert alone -> inverted bars; with output Invert
  -> double inversion, original colours).
- Fixed: the new-output label kept "Display 2" after switching the type to
  Spout; it now resets to "Output 1".
- Lighting patch on the copy: RGBW PAR patched at the next free address
  ("Patched ... at U0 A471-474. Next free A475."); the optional "Register
  group?" dialog follows a patch.
- Save -> reopen of the copy keeps 39 fixtures, both VJ layers and slots,
  the Spout output, layer Invert and output Invert.
- Drag evidence on the final build: a Control > Lighting group fader driven
  7 % -> 100 % over 3 s (about six polls) stayed the same mounted element
  and its readout followed every step.
- Regression rerun on the final build (select shim + surface memo): scene
  Warm White trigger/release; live direction Forward survives a workspace
  switch and Reset returns Authored; timeline position advances while
  playing and holds while paused; Crossfade Take shows Preview -> Fading in
  -> LIVE with "Now live: bars.".
- Select shim audit: no `<select multiple>`; the two option-level
  `selected=` selects either bind no value (clip inspector) or bind the
  same value (FX tempo count), so the shim cannot fight them.
- Fixed: audio-only library assets (reference audio) no longer offer "Add
  layer" or "Seamless loop".
- FX browser legend: on the final build "Try = Preview · Add = LIVE" fits.
  The category chips share one row with search in narrow panes and scroll
  sideways (wheel scrolls them; by design, to keep the Inspector short).
  Native: audio assets show only Verify / Relink; clips keep Add layer and
  Seamless loop. Scoped FX panels use
  `<Index>`, so removing an output in the middle hands its open state and
  picked FX to the next output (rare, harmless).
- Owner checks: Relink picker and ISF file dialog (native dialogs), and a
  physical fader drag on the touch surface.
- **Open, owner decision (S for VJ):** the first-run "VJ Program" output is
  created Off and blacked out (`safe_first_run_vj_output`), and nothing in
  the app can turn an output's own Off/Blackout back on: the legacy
  enable/blackout commands are rejected by design and
  `setVideoOutputEnabled` / opacity / fade / mapping are stubs ("unavailable
  until a canonical operation exists"). A display output added with Add
  display output starts on, so the working path today is to add one (and
  remove the first-run output). The Program monitor note now says exactly
  that instead of pointing at a toggle that does not exist. Options: create
  the first-run output on (still behind Standby/Enable Output and the VID
  blackout), or add a canonical per-output enable operation. Not changed
  here: it is an output-safety decision.
- **Owner decision 2026-12-11: create it On.** `safe_first_run_vj_output`
  now builds an enabled, non-blacked-out, windowed Display routed to Main,
  and the engine's first-run guard requires exactly that (it rejected
  anything but disabled + blacked-out before). Nothing appears on a screen
  until the operator opens the output window; Standby/Enable Output and the
  VID blackout still gate it. Older projects keep whatever Off output they
  hold, and the Program note still points at Add display output for them.
- Turning the output On exposed an S: the three first-run layers were born
  paused at 100 %, so the top paused frame (life) covered Program and Take
  on bars changed nothing visible. First-run layers now start at 0 % like
  library Add layer; each launch reveals its own layer. Native on a blank
  project: first run -> output On / not blacked out / windowed, no gate
  note; Program black (1,1,1) -> Take bars shows the bars frame (layer 1
  0 -> 100 %) -> Take mandel on layer 2 shows mandel (layer 2 0 -> 100 %).
  Engine 1216 and app 2362 unit tests pass.
- Stale checks repaired (both failed on the unchanged baseline; not in
  CI): `check-video-clip-slot-bank.mjs` now reads the workspace view and
  `fileDropRouting.ts` where the bank mount and drop routing moved, and
  only flags viewport breakpoints that reach Clip Slot selectors;
  `check-vj-media-import-access.mjs` accepts the shared
  `--pane-header-h` header row, reads the workspace views, and matches the
  Media Library rail tag that now carries its drag handlers.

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
- Edit > Timeline transport timecode: done (round 9).
- Security: "選択中: none" done (なし). Grant capability options (read,
  runtime, live...) are protocol identifiers, left as is.
- Timeline toolbar Speed/Repeat: relabelled Stretch / Repeat (round 9).
- Control > Both safety state: done (round 7).

## Perform Output / Inspector space (owner 2026-12-11)

Owner: the Output pane wasted space and the Inspector was too narrow.
Measured at 1280x752 (dpr 2): the controls column (256px+) beside the
monitors made them width-bound at 271x153 with a ~76px dead band below, and
the Inspector sat at 414px, just above its 400px minimum.

- Transition, P/Take and Master now move into one 44px strip under the
  monitors whenever that gives larger monitors (container aspect below
  ~3.9, or ~4.2 for short panes); a pane too narrow for one row wraps it to
  two and the monitors leave room. The monitors then fill the height.
- Perform lower split default 0.67 -> 0.52. A stored layout that still holds
  exactly the old default (never dragged) follows the new one; dragged
  values stay.
- Monitor footers no longer repeat "No video source" / "Select a clip" (the
  viewport already says it); "Protecting output" shows only with a frame.
- Quick FX with no layer selected shows only "Select a layer for Quick FX."
  (no LIVE scope, disabled Full FX editor, "0 stages" or LIVE safety text).
- Results: 1280x752 empty desk monitors 271 -> 307 wide, Inspector 414 ->
  ~600. With three first-run layers the lower row is shorter and the
  monitors are height-bound at ~258. Trade-off on shorter screens: 1366x768
  304 -> 279, 1280x720 268 -> 201 (check-perform-layout floors updated with
  the reason). Output maximised: 614x345 monitors with one strip row.
- A first build placed the new rules before the base control rules and lost
  on source order (1920 Master clipped); the short-pane Master layout also
  squeezed the slider. Both fixed; check-perform-layout passes all 6
  viewport/locale and 5 focus cases, static chain 52/52.

## Stage plan: fixtures at real length (owner 2026-12-12)

Owner: "barの向きおかしい" — the six MEGA BARs on Setup > Lighting drew as
40-unit glyphs (one 5-unit grid square per cell) in a rig where one unit is
about 10 cm, so they could not sit end to end in front of the LED wall. The
owner picked "draw at real size".

- `PatchedFixtureSummary.plan_length` (optional, stage units): the length the
  fixture's cell columns span on the plan. Cells stay square, centred on the
  fixture position, with no half-cell grid shift. Ignored when the fixture
  carries imported exact `stage_layout` cells.
- Validated finite, > 0, <= the stage-layout world cap at the request, at the
  engine mutation and on every project load path. Absent in older projects.
- Set through `set_fixture_transforms` items: `planLength` absent keeps it,
  `null` returns to the grid size, a number sets it. One transaction, one
  history entry; undo/redo restore it (app test
  `stage_fixture_plan_length_batch_is_one_undo_redo_entry`).
- Inspector: "Plan length" / 「プラン上の長さ」 beside X/Z/Y/Yaw, empty =
  grid. Editing it with several fixtures selected sets them all.
- Live colour cells, cell marquee picking and the hit target follow the drawn
  size (picking reads the rendered cells). Colour mapping uses fixture
  positions only, so it is unaffected.

## Stage plan: clicks pick the fixture under the pointer (owner 2026-12-12)

Owner: "クリック判定がおかしい。明らかにmovingの位置なのにbarになる". Every
fixture had an invisible hit target of at least ±6 stage units plus a
1.5-unit margin. Zoomed in, that grew to ~118 CSS px around a 22 px mover, and
a later-drawn fixture's target covered its neighbours' bodies.

- Hit target floor and margin are now screen sized (12 CSS px radius, 4 CSS
  px margin), capped at the previous stage-unit values, so zoomed-out
  behaviour is unchanged and zooming in no longer inflates them.
- A press that lands on a hit margin resolves to the topmost fixture whose
  drawn shape contains the point (geometry test in the shape's rotated space,
  since shapes take no pointer events). Native VL2027: MOVE-01..04,
  STROBE-01..03 and BAR-01/06 each select themselves when clicked on their
  body, although the bars' margins lie on top of the movers.
- `multiSegmentHitTargetRemainsStageScaled` became
  `multiSegmentHitTargetHugsBodyWhenZoomed`.
- `check:stage-middle-pan` and `check:control-stage-fixture-edit` fail
  ("did not settle") on the parent commit too; not from this change.

## Stage plan: thin object outlines, object names follow Labels (owner 2026-12-12)

- "トラスとかステージ？オブジェクトの線が太すぎて邪魔": stage object outlines
  were 0.75 stage units with 2/1.2-unit dashes, so they grew with zoom. They are
  now 1.5 CSS px (selected 2 px) with `vector-effect: non-scaling-stroke`.
  Native VL2027 at 364% and 711%: truss and stage edges stay thin dashed lines.
- "ラベルを消しているのに出ている": the Labels toggle hid fixture labels only.
  Stage object names now follow it in the Setup/Control stage and the stage
  preview. Native: Labels off → 0 object names, on → 7.
- Screen L / Screen R stage objects were removed from VL2027 at the owner's
  request ("スクリーンとかいうオブジェクトはいらん"); the LED screen stays.

## Stage plan: facing tick stays small (owner 2026-12-12)

- "ムービングの向きを表すやつ？がでかい": the moving-head facing tick overhang
  (1.3 units) and dot (0.6 units radius) were stage sized, so zooming in made a
  large white disc and thick bar. The overhang is now at most 7 CSS px, the dot
  at most 3 CSS px radius, strokes non-scaling. Native VL2027: dot 5.2 px at the
  default zoom, 6 px after six zoom-ins (was growing with zoom).

## Scene Matrix: name plays, one-row meta, Excl badge (owner 2026-12-12)

- "名前のところをクリックすると選択？になってしまって再生されない": the scene
  name selected the scene instead of playing it. The whole card now plays; the
  name no longer swallows the click. Rename stays on F2 and right-click >
  Rename (double-click on the name was the old path and would now also fire
  the scene). `check-scene-rename-browser` renames through the context menu and
  asserts a name click triggers (fails on the old code). Native: clicking LX01's
  name played it, clicking again released it.
- "縦に長い。Staticと2000msは同じ縦位置に": kind badge, recall badge and fade
  time share one row; fade shows seconds (2s, 1.5s, 0.3s, ms in the tooltip).
- "REPLACEは言い換えろ。背景つけてラベル的な感じに": the Replace-group badge
  reads EXCL (exclusive in its group, JA 排他) with a tooltip; kind and recall
  badges have a filled background. Native at the default layout: no badge clipped.
- `check:scene-matrix-strip-drag` fails "cross-bank Undo restoration did not
  settle" on the base code too; not caused by this change.
- `check-scene-rename-browser` needs `PLAYWRIGHT_MODULE_PATH` pointed at an
  installed Playwright on this machine.

## Timeline lanes, Stage icon, write-mode toggle (owner 2026-12-12)

- "このitems数を出す行は不要では": the expanded lane's item-count row is gone
  (the lane's aria label still states the count). The lane number is 11 px dim,
  the lane name 13 px bright, both centred on the same line.
- "バグってる": the Edit in Stage icon was redrawn (box with an outward arrow).
- "なんか大きさが違うな？": EDIT, Blind (eye) and LIVE were 48 / 28 / 48 px;
  all three are now 48 px.

## Scene settings density: palette, Effect Recall, Scene/Props (owner 2026-12-12)

- "でかすぎんだろ ... Daslightとちゃんと見ろ" and "Scene,Props,Cueもだな":
  the owner chose to merge, fold and use 32 px rows in this pane (Daslight's FX
  panel uses ~28 px one-line rows and one strip of palette swatches).
- Colour palette: one strip of 32 x 24 swatches plus "+", and one 32 px editor
  row (colour, hex, position, remove) for the picked swatch. Six stops went
  from about 600 px to 125 px. Selecting a swatch keeps its own colour with an
  outline (the pressed-button fill used to paint it white).
- Effect Recall: one ~34 px line per Effect (include, name, #id and kind, FX
  fade ms, ON/OFF); was a ~156 px card. Only cue-owned params keep a preview.
  The explanation moved into the header tooltip.
- Scene: Fade ms + Beats and Pre-wait ms + Follow ms share rows (full labels in
  tooltips). Props: Cue number + Bank share a row; Tracking, Mark and Flash
  mode sit in one strip. Pane controls are 32 px (were 40 px); fonts unchanged.
- `check:fx-scroll` and the scene-settings viewport contracts now expect the
  swatch strip, one stop row and 32 px controls.

## Static steps in beats (owner 2026-12-12)

- "拍指定にする": steps may carry `fade_beats` / `hold_beats`. The engine derives
  `fade_ms` / `hold_ms` at the project tempo and re-derives them whenever the
  tempo changes (set, tap, MIDI, timeline tempo), retiming built sequences in
  place; a free-running scene keeps its musical position across the change.
  Engine test `cue_step_beat_timing_follows_tempo_and_keeps_musical_position`
  halves the tempo mid-sequence.
- The step editor has a Beats / ms switch and one 32 px line per step
  (number, values, fade, hold, icon actions). Saving a fully beat-timed
  sequence fills the scene's Beats length when it was Auto, so timeline
  blocks conform to tempo. `check:viewport --cue-recall-only` covers the switch.
- Control live strip: Speed, Size, Phase and Play are boxed groups so a value
  no longer reads as the next label ("x1 Size").
- Setup Stage Settings type chips: a broader button grid rule dropped each
  chip's count under its name and the chip overlapped its neighbour. Chips are
  one line again (glyph, name with ellipsis, count); checked natively by
  injecting the rule into VL2027.
- Timeline Sources: Scene sources are one 36 px line (number + name left,
  kind / Excl / TL badges + fade in seconds right), matching the Scene Matrix
  card words; were 65 px two-row cards saying "Replace" and "2000ms".
  `--timeline-slim-only` fails the same three checks on the base code
  (block two-line name, implicit layers, shelf local scroll at 2 sizes).
- `check-theme-browser.mjs` caught two regressions from this loop: the shelf
  TIMELINE badge kept the Bank identity text colour (3.65:1 on the neutral
  shelf card; now theme text, the Bank colour stays on the left edge), and the
  lane number had been shrunk to 11px (back to the control size, only dimmed).
  Theme check passes in all themes and both locales.
- Disabled buttons keep a faint `--theme-line` outline. Their fill is nearly
  the panel colour, so with a transparent border Setup's PATCH, Next Free,
  Clear Selection, Move Selected and the Selections Add / Remove / Set read as
  plain labels. Checked natively in VL2027 Setup; theme check passes.
- Control > Perform placed faders reserve two name lines, so a one-line name
  ("MegaPar EP (7)") no longer lifts its fader above its wrapping neighbours;
  every fader track in a row now starts at the same height (checked natively
  in VL2027). Theme check passes. `check-touch-scene-panel-browser.mjs` fails
  "toggle keeps the 48px Touch target" on HEAD without this change: the
  rc.1 rule `.layoutTouch .touchSurfaceToolbar button` caps the Scenes
  toggle at the pane-header height (30px); not changed here.
- Setup > Video with no outputs said "No configured video outputs. Add an
  available video output to send a composition." twice (Outputs list and the
  status pane). The status pane now stays empty in that case and only asks
  "Select an output to see its status." when outputs exist but none is
  selected (ja localized).
- Edit > Video clip pane header puts the title and count on one line
  ("Clips  0 layers"), matching "Media Library  2 assets" below it; the row
  keeps its 40px contract. Checked natively.
- Edit > Video Master is a narrow vertical strip (132px: readout, vertical
  Level fader, Out / Full at 44px) beside the transport instead of a 432px
  pane holding one horizontal slider and two 23px buttons above empty space.
  The transport keeps its 264px column, so Preview and Program grow from
  270px to 420px wide at 1280x752. Checked natively in VL2027.
  Viewport `--pane-mixer-only`, `--edit-ia-video-only` and
  `--operator-vj-only` pass; theme check passes. `--fullscreen-vj`
  (sharedTwoRowGrid / focusPaneWidths at 1920x1080, compactHeaderPreserved at
  1366x768 and 1280x720) and `--vj-empty` fail identically with this change
  stashed, so they predate it. `check-control-upper-workspaces-browser.mjs`
  cannot start headless Chrome or Edge on this machine (browser exits before
  DevToolsActivePort), so it was not run.
- Edit > Video lower band (Thumbnail / Media Properties) can be dragged down
  to 160px instead of 220px; other desks keep the 310px floor. At 1280x752
  the stored 0.68 split now gives the band 192px and the clip pane 146px
  (was 220 / 136); dragged to the floor the band is 160px with Media
  Properties' empty state and both disclosures still visible. The mixer's
  0.64 / 0.36 row split sends most of the freed height to the monitors
  (260 -> 280px at the floor). Static chain 52/52; viewport
  `--pane-mixer-only`, `--edit-ia-video-only`, `--operator-vj-only` pass.
- Edit > Video mixer rows split 0.58 / 0.42 (monitors / Clip + Outputs)
  instead of 0.64 / 0.36, in every mixer row declaration including the pane
  window and fullscreen. At 1280x752 with the stored 0.68 split the clip pane
  is 170px (was 146) and the monitor row 235px (was 260); at the 160px floor
  the clip pane is 184px and the monitors 254px. Transport and the Master
  strip stay contained. Static chain 52/52; viewport `--pane-mixer-only`,
  `--edit-ia-video-only`, `--operator-vj-only` pass. Checked natively.
- Edit > Video clip pane leads with what the operator works with. The Clip
  Bank now sits directly under the Media Library row, above the Audio In /
  Auto VJ / Reactive drawers (it was below all three, so at 1280x752 it
  started off-screen). With no layers and nothing imported the bank has
  nothing to address, so the mixer shows the first-run / Import card in its
  place instead of
  folding it under "Layer transport & capture" below the bank; the card
  drops the duplicate "Clip Grid 0 clip(s)" column and its 44px "Choose
  Media & Set Up" button is inside the pane at 1920x1080 (it was 140px below
  the pane's bottom edge). Once media is imported (VL2027: 2 assets, 0
  layers) the Media Library row keeps its place above the bank instead, so
  the card cannot push the assets below the fold.
- Edit > Video Outputs with no outputs offers "Set up outputs…" (the same
  jump to Setup > Video as the Perform desk) under "No configured video
  outputs." instead of a dead end.
- `--fullscreen-vj` acceptance followed the retired stacked Outputs-over-
  Layers recipe and a 35px header. The mixer context is one Outputs / Layers
  tab set in Edit and Fullscreen (see the "share one tabbed context" rule in
  styles.css) and pane headers use the 32px `--pane-header-h` token, so the
  gate now asserts exactly one tabbed context pane spanning the context below
  its tabs (>= 760px wide at 1920x1080) and a >= 32px compact header.
- Edit > Video drawers (Audio In / Auto VJ / Reactive) now sit below the
  Clip Bank, so opening one (or reloading with one left open) scrolls only
  the clip pane until its strip is visible with its bar still on screen; an
  active media operation rail stays pinned to the top of that pane so its
  status and Cancel stay reachable. Natively at 1280x752 the opened Auto VJ
  strip lands at 467-527 inside a 356-527 pane.
- `--auto-vj-only` passes again. Its in-page mock predated the strict
  project transaction protocol: it now accepts owner registration, returns a
  ticket from begin and a terminal authority mutation from commit / cancel
  (same shape as the Control Stage mock), answers acknowledge / query /
  history status, and wraps get_snapshot in the `{ snapshot,
  timeline_runtime }` envelope. Under load right after other gates its
  "Program audio default-device config registration" wait (2.5 s) can time
  out once; two immediate reruns passed.

### Control and Setup density pass (2026-12-12)

- Control FADERS header: the EDIT / eye / LIVE write toggle is three 48px
  segments plus a border on each side (146px), but its header slot was
  124px, so LIVE was clipped past the window edge at 1280px in Control >
  Lighting and Control > Both. The slot is now 146px in the base, 1500px and
  timeline-desk rules.
- Control > Both no longer scrolls at 1280x752 (grid 302/220 before, 216/216
  after in the browser preview): card titles read on one line, each master
  is one row (label, slider, value), the Video detail cells read inline, and
  Back / GO / Release get 96px widths (GO was 34px). Targets stay 48px tall.
- Control > Timeline cue list rows use the 32px cue-row density the owner
  allowed for Scene / Props / Cue rows: one line (number, label, cue list,
  fade, badge) instead of two-line 56px cards; natively at 1280x752 the
  144px list shows four whole cues where two and a half did.
- Native check (VL2027, 1280x752): LIVE segment right edge 1275 in Control
  > Lighting and Both; Both grid 216/216; Setup > Video tools at x330 beside
  the Outputs list, Add display output bottom 327.
- Setup > Video with no output selected: the status column is only a
  heading, so Compositions / New Output move up beside the Outputs list
  instead of wrapping below it; "Add display output" is visible without
  scrolling at 1280x752.
- Checks: static chain 52/52; `--cue-recall-only` and
  `--live-desk-header-only` pass. `--control-mode-surface-only` (5 fail /
  1 pass), `--workspace-operator-only` (fullOverlay, 5 fail),
  `--live-edit-types-only` (legacyTargetSummaryRowRemovedForMultipleSelection,
  5 fail) and `--control-stage-chrome-only` (waitForApp error after 1 pass)
  fail with the same labels on the parent commit with these changes stashed,
  so they predate this pass and are left for a separate fix.

### Pre-existing Control gate failures (2026-12-12)

The four gates noted above as failing on the parent commit were diagnosed:

- `--workspace-operator-only` fullOverlay: 90a16647 (remove the separate
  safety blackout) renamed the Full Lock deck button from
  緊急ブラックアウト（全出力） to ブラックアウト（全出力）; the checker still
  required the old prefix. Expectation updated; the deck contract (one
  enabled ALL blackout, one disabled release) is unchanged.
- `--live-edit-types-only` and the Live Edit header contract expected the
  Task 13b 44px pane header; the `--pane-header-h` token is 32px. Updated.
- `--control-mode-surface-only`: the Timeline arranger header row is 46px
  since c9a47c72 (checker wanted 47-49), and the Media Library summary reads
  "N assets" since d601fa84 (checker matched "N asset(s)"). Both updated.
  The Scene Color FX editor really did scroll sideways by 5px: the 100% stop
  marker hangs half a rotated diamond past the gradient bar. The bar is now
  inset 8px so every marker stays inside the editor.
- `--control-stage-chrome-only` hit a runtime exception: the mapping
  controller called setPointerCapture for a pointer that was no longer
  active (NotFoundError). Capture is now best-effort through one helper for
  all eleven call sites, so a drag still starts without capture.
- All four now pass with the static chain at 52/52.
- `--control-stage-fixture-edit-only` (and `--stage-middle-pan-only`, noted
  as failing at 402829d0) now pass. Its Control Stage mock had fallen behind
  the backend contract in four places, none of them product faults:
  get_snapshot returned a bare snapshot instead of the `{ snapshot,
  timeline_runtime }` envelope, so every drag read back as unpersisted;
  terminal authority bundles lacked `timeline_transport_epoch / _generation`
  and `timeline_runtime`, so the commit was dropped as stale and Undo stayed
  disabled; yaw drags use the batch `set_fixture_transforms`, which the mock
  did not implement (now held to the same strict ticket and persistence
  outcomes, and counted as a transform call); trigger_cue left the cue
  list's active cue behind, so the matrix showed two active scenes.
- The drag now starts on the first exposed part of fixture 1 (an eight-cell
  bar rotated 30 degrees whose centre sits under fixture 2's glyph); the
  `topHitFixtureId === 1` assertion is unchanged.
- Edit > Timeline lanes that are expanded (the lane chevron) are 54px with
  28px blocks; collapsed lanes are 30px. That is the operator's per-lane
  choice, so it is left as is.
- Setup > Security: the panel is a scrolling flex column, so its two-line
  header (SECURITY over AI Access) shrank to a 23px row and clipped above
  the panel edge at 1280x752. The header now reads on one line in a 32px
  row and does not shrink. Control > Video (no layers) was reviewed and
  left as is.
- Setup > Security: Exact grants and Single-use operation consent (both
  labelled advanced) now fold, so pairing, the client list, the kill switch
  and the audit fit 1280x752 without scrolling (642/642 natively). Select on
  a paired client opens the grants fold so the selection stays visible.
- Edit > Timeline: the named-lane gutter is 196px (was 156px), giving names
  about 100px beside the number, details, eye and lock controls, and an
  expanded (54px) lane lets its name take a second line. Natively all nine
  VL2027 lighting lane names now display in full.
- `--timeline-expansion-only` failed on its parent with a stale 47-49px
  arranger header range; c9a47c72 set that row to 46px, so it now expects
  45-47px like the sibling check fixed in 3981bcf7.
- `--timeline-slim-only` (failing since at least the Sources rework noted
  above) passes again. Two-line blocks: the 28px block gives each line a
  14px band, and the 13px text floor gives a ~17.5px em box, so the old
  em-box containment test could never pass; the check now requires the
  label's centre in the upper half, the duration's in the lower half, and at
  least 10px between them (the font floor check is unchanged). This also
  clears the implicit-layer block contract. Shelf scroll: the checker opened
  the Tools popover to count its controls and measured the shelf with it
  still open; at 1366 and 1280 wide the popover covers the shelf's last
  card. It now closes Tools before measuring the shelf, as it already did
  before the later Tools steps.
- Edit > Lighting scene cards: the number sat in its own flex column, so at
  1280 a name had about 86px of a 147px card and 23 of VL2027's 151 scene
  names ellipsized at two lines. The number now flows inline at the start
  of the name and the primary row is the two-line clamp box, so the second
  line runs under the number; natively 7 names still need a third line and
  card heights are unchanged. Every name carries its full text as a tooltip,
  which those 7 need. The matrix gate's name-clipping measurement
  moved from the (now inline) name to that row; `--scene-matrix-only`,
  `--cue-recall-only` and `check:scene-rename-browser` pass.
- Held Flash scenes: holding a Flash scene while the Bank authority was lost
  left the scene latched on, in both Control's Scene panel and the Edit
  matrix, because the guarded release handler no longer ran. Both surfaces
  now use one helper that releases every held scene when the surface becomes
  unavailable or unmounts.
- Control's Scene panel rebuilt every pad on each engine poll, so a press
  that spanned a poll could lose its click or its release. The Bank rows are
  now a keyed store and the pads keep their DOM nodes.
- `--scene-live-modifier-only` (failing on the parent) passes: the checker
  still looked for the pre-rework pads. It now opens the lighting domain,
  addresses pads by `data-touch-scene`, and additionally asserts that a poll
  does not remount a Flash pad.
- `--scene-matrix-strip-drag-only` (failing on the parent) passes. The
  browser fixture's Undo took the native path while Redo took the fixture
  path, so a moved scene could not be undone there; both now use the fixture
  path. The mock bundle gained the timeline transport fields the app reads,
  and the four background status polls are recorded apart from the gesture's
  strict command list. One acceptance assertion changed: after move + Undo
  the page must now leave without a beforeunload prompt (it expected one).
  The old value was only reached because Undo had failed, leaving the move
  unsaved; with the move undone there is nothing to lose.
- Scene settings pane (Scene, FX, Props, Cue): owner feedback was that the
  pane read as flat, unorganized HTML, that the Cue tab showed information
  nobody needs, and that the lower half of the FX editors was weak, with
  Daslight as the reference. Every tab is now a stack of titled panels.
  - FX: one setting per 32px line, two short numbers may share a line, beat
    sync is a dropdown beside the period, and presets, points and orders fold
    into one line each. The Colour palette library sits under the swatches it
    loads into. Level, phase and blend form an Output panel; only the Save bar
    stays pinned, instead of the whole dock covering the form. A plain LFO now
    has an editor (shape, beat sync, period); it had none.
  - Scene: the runtime controls come first while the scene plays, a bar drawn
    to scale shows wait, fade and hold over its four fields, and the identity
    colour has one-press swatches.
  - Props: Playback, Location and Notes. Tracking, Mark and Flash each say
    what they do.
  - Cue: what the scene stores is listed without its zero counts, storing from
    the stage says what it does, and MIB, IFCB, Parts, Reference Palettes and
    Effect Recall share one closed Advanced fold. VL2027 uses the first four
    in none of its 151 scenes.
- `--scene-settings-only` (six checks failing on the parent) passes.
  Acceptance changes, all following the layout above:
  - the pane's row floor is 32px (owner decision 2026-12-12); the family menu
    and the Save bar keep their 40px floor;
  - the Cue checks open the Advanced fold by its summary, after asserting it
    starts closed, before they measure IFCB and Effect Recall;
  - Update Look and Save Recall are in different panels, so each is scrolled
    to and then must be fully visible; before, both were measured at one
    scroll position;
  - `check-fx-scroll-browser` opens the Points fold, after asserting it
    starts closed; its measurements are unchanged.
- Failing on the parent with the same result, not touched here:
  `--scene-block-only` (the 500-block Timeline overview has 4242 nodes
  against a 3500 budget) and `--ui-density-batch4-only` (the "Excl" badge on
  an Edit matrix card is squeezed to 17px and clips).
- FX editors, second pass (owner: the palette, the timing rows and the Props
  explanations should take far less room, as in Daslight). Heights in the same
  fixture pane: Colour 481px, Chaser 667px, Colour Mapping 793px.
  - Colour: the palette is one line of joined swatches with "+" and "...".
    Pressing a swatch opens that stop; "..." lists every palette as name and
    colors, and one press applies it (it was a dropdown plus Load).
  - Beat sync and the period share one line; the ms field hides while a beat
    drives the FX, because the engine ignores it then.
  - Rows the engine ignores are hidden: Algorithm and Fixture spread exist only
    for Palette flow, Interpolation only for the patterns that blend, and the
    Value spread only for a custom envelope.
  - The LIVE / Save / Cancel bar is gone. FX edits store themselves 0.35s after
    the last change, so it had nothing left to do. If an edit cannot be stored,
    one line says why and offers Try again or Revert.
  - Editing an FX keeps its name. Before, the first edit of "Rainbow" renamed
    it "Color Selection".
  - Props and "Store from stage" explain themselves on hover.
  - STATIC / FX / FLASH / EXCL on scene cards stay filled badges, with 11px
    text instead of 13px (owner 2026-12-13: smaller text, badges kept; an
    interim build had dropped the fill). `--fs-badge` is their only use, and
    `--scene-matrix-only` now requires 11px and a visible fill.
- Acceptance changes for that pass:
  - `check-fx-scroll-browser`, batch 3 and `--scene-settings-only` looked for a
    reachable Save button. They now require the last control of the form to be
    reachable and no "not saved" line on a healthy form;
  - the palette checks press the palette in the list instead of select + Load,
    and additionally require its color to arrive in the swatches;
  - the Value hint and the Colour Mapping media note are read from the tooltip.
- `--ui-density-batch4-only`, listed above as failing on the parent, passes:
  the Excl label no longer clips.
- Whole-app pass for rows that say nothing new (owner: use all of Daslight as
  the reference, not only its Colour editor):
  - Control > Both: the header repeated the tab and offered Open Lighting /
    Open Video beside the tabs that do the same. The output states from the
    footer now sit in that header and the footer row is gone.
  - Control > Timeline: one clock instead of two; the card keeps length,
    remaining time, the seek bar and its keys.
  - Edit > Video: the Media Library line shares the clip header, so the Clip
    Bank's layer, Import and first slots show at 1280x752. Below 741px height
    the fixed short-desk rows are unchanged.
  - Edit > Timeline: the Sources explanation moved to hover. "Timeline click
    controls" was the lane for clicked sources, and its Japanese text called it
    metronome settings; it is now "Lane for clicked sources".
  - Stage: with no saved selection the list is only its + key.
  - Setup > I/O: every connection card sits on one row from 1140px of width.
  - Scene FX targets: the summary is not repeated inside the open section, and
    an FX with no channel to choose has no empty "Channels" box.
  - Programmer, Palettes, Playback executors and MTC explain themselves on
    hover.
- Acceptance changes for that pass: the Both checks use the Lighting and Video
  tabs instead of the removed duplicate buttons, and look for the output states
  in the pane header instead of the footer.
- Defects that pass uncovered, both older than it: on desks up to 1366x768
  the open Media Library covered the line that closes it, and the closed
  Import Media key showed through the catalog and took clicks meant for it on
  the smallest window. The catalog now ends above its line there, and only an
  open menu is raised.
- Checks that had fallen behind earlier approved changes and failed on the
  parent commit too, brought up to the current screens:
  - I/O DMX zone: 14 controls, since Refresh status was removed.
  - Security: three sections plus two folds. The check now also requires the
    folds to start closed and to open from their summaries.
  - Colour FX: pick the plain palette flow before its algorithm, which only
    shows there.
  - Timeline Tools: select each tab before measuring its section, and find the
    loop keys inside Tools on narrow windows.
  - Timeline Sources: the shelf fills the pane it is given (it used to be
    required to stay shorter than the pane).
  - Timeline authority: output ownership status is a known read at start-up.
    Any other new call still fails.
  - Edit > Video at 2560x1440: the monitor share is measured over the rows it
    shares with the clip desk, without the fixed header and divider. The layout
    is the same as the parent.
  - Sync: the fixture starts with output on, so the state shown in the Enable
    Output slot is what must be 44px high.
  - Chaser and Move: direction and path shape are drop-downs now; the checks
    still require every choice (5, 3 and 8) and the same toggles and inputs.
  - Workspace split: moving a splitter changes no project data, so its reload
    must not prompt. Five transport keys share the title-bar row, with the
    other three in the Tools menu. The status toggle is opened on the Lighting
    desk, where it lives, and must show its named region.

## Opening a scene shows what it holds (owner 2026-12-13)

- Before: opening a scene for editing left the stage with nothing picked, so
  the attribute desk was empty, and a value stored at its default (a blackout
  scene's Dimmer 0) read "OFF" like a channel the scene does not touch.
- Opening a scene in Edit > Lighting now picks the fixtures it uses (static
  values and FX targets). An FX that edits a stage pick still picks its own
  fixtures. The group filter returns to All so none of them is hidden.
- In EDIT mode a channel counts as written when the scene holds it, whatever
  the value. LIVE mode is unchanged.
- Closing the scene, or opening an empty one, returns to what the operator had
  picked before, unless they changed the pick meanwhile. The same happens
  while Setup is open, where Delete and the arrow keys act on the pick; the
  scene's pick returns with Edit.
- Turning on Blind keeps fixtures the operator had already picked.
- Native with VL2027: LX05 38 fixtures, 2.1 Warm White 22, 3.1 Center Home 8,
  Dimmer Pulse (FX only) 18, Laser OFF 2. Movers Blackout shows 0 for stored
  channels and OFF for CH 7-10.
- Acceptance changes: `--edit-live-only` picks every fixture type again after
  opening a scene before it reads the per-type faders, and `--blind-only`
  uses the per-type colour picker once the FX has picked two fixtures. Their
  conditions are unchanged.
- Covered by `check:scene-edit-selection-browser` and `check:scene-edit-faders`.
- Setup > I/O in Japanese at 1280x752: the one-row cards had cut "DMX" to
  "D..." beside its long state (batch 4 failed). Cards now size to their text.

## Channel values read in DMX (owner 2026-12-14)

- Every channel value in the attribute desk, for one fixture or several, reads
  as DMX 0-255, 16-bit Pan and Tilt included (the owner rejected 0-65535 on
  screen). It is the stored value's high byte, which is the byte the engine
  outputs on the (coarse) channel. The pad, faders and Nudge keep the 16-bit
  steps; a typed number does not. `OFF` still means not stored, and `Mixed`
  that the fixtures differ.
- The Color and Position columns for several fixtures gained a fader per
  channel beside the picker and the pad, so Amber, White, UV, Pan and Tilt show
  their channel number and value. The Pan/Tilt caption they replace was cut off.
- Function ranges, wheel slots, limits, Touch, FX Min/Max, Chaser levels and
  lighting automation use the same readout through `dmxReadout.ts` and
  `DmxValueInput`. The duplicate percent fields are gone. Submasters, masters
  and opacity stay in percent, since they are not channels.
- The dot above a colour fader now recognises GDTF letter names (`ColorAdd_R`,
  `ColorSub_C`). They were all grey, so VL2027's R, G and B looked alike.
- Acceptance changes: `--live-edit-types-only` expects six Position faders
  (the pads' own axes now count) and three beside the colour picker, and fails
  on any channel value that is not DMX. `--color-wheel-only` reads the stored
  midpoint from the fader and requires the DMX field to match its high byte.
  `--attribute-categories-only` expects the Dimmer range as 0-255, and
  `--fixture-groups-only` requires the red, green and blue dots.
- `--setup-stage-band-sequence-only` failed before this change too: it wanted
  the patch map's usage text visible, while the patch surface check requires it
  inside the closed universe disclosure. It now expects the same as that check.

## Columns follow values, and the stage shows the open scene (owner 2026-12-14)

- The attribute desk made one column per fixture type, so two types on the same
  values repeated each other, and one type on two values read `Mixed`. Fixtures
  with the same channels and the same values now share a column, whatever their
  type. Where values differ, each value has its own column, behind an "All"
  column that still moves them together.
- A column names its fixtures ("EP-01–07, PLUS-01–05") and lists their types
  below. Types with different channels or channel functions stay apart.
- Columns regroup one second after the last edit, so a fader passing another
  column's value does not pick up its fixtures.
- While a scene is open in EDIT the stage shows that scene and its unsaved
  edits instead of the output. All its enabled FX run there, and keep running
  while other channels are edited.
- A channel an FX sets while it runs carries an "FX" mark and a dimmed value:
  the number is what is stored under the FX and returns when it is off. A
  colour column also shows the colour the FX gives each fixture now. A colour
  FX owns the other emitters too (UV and Amber off, White from the mix), as in
  the engine; the stage preview now does the same.
- A scene holding only an FX is played over another scene and is dark alone, so
  its preview takes a dimmer or colour that neither it holds nor the FX sets
  as full.
- The preview is the engine's own FX code (`EffectPreview`, read through
  `sample_scene_fx_preview`) over a private copy of the patch. A colour FX with
  a pattern therefore runs across fixtures and bar cells as it will in the show;
  before, the stage drew its own approximation with all fixtures alike. The
  approximation stays for the browser build, which has no engine.
- Found by that: an FX colour without a pattern set only the first cell of a
  multi-cell fixture, in the output too (scene 2.9 left 7 of 8 cells of each bar
  white). A fixture-wide colour now covers every cell. This changes DMX output.
- The preview ran at 8 updates a second on VL2027. Localization wrote
  `<html lang>` again on every page change, which restyled all 3357 elements;
  it now writes only a new value, and the stage keeps its cells and labels in
  place. Scene 2.9 runs at about 49 updates a second in the native app.
- A column can hold the whole rig, so its write is shown in one update; fixture
  by fixture, 41 fixtures delayed the save past 360 ms.
- Discarding Blind edits now also takes them off the faders and the stage.
- Changed acceptance: `--blind-only` makes and discards its plain edit before it
  adds an FX, and reads the open scene's colour (half dimmer), because EDIT
  shows that scene and keeps its FX running. The output stays byte-identical as
  before. The type audit allows 11px for the STATIC / FX badges only.
- The colour swatch is 44px high (it filled the column), in a 68px column.
- FX previews now colour fixtures with GDTF channel names (`ColorAdd_R`) and
  reach the members of an FX's target groups. Spatial patterns, LFO spread and
  BPM sync remain approximate.
- The FX palette strip is a 16px band of colour inside its 32px press target.
- Native with VL2027: scene 7 Color went from four columns to three; scene 48
  shows EP-01–04 apart from EP-05–07 and PLUS; a colour picked for EP and PLUS
  appeared on the stage within 0.3 s; the rainbow of scene 15 runs on opening
  and goes on, at half level, after its dimmer is set to 128.
- Acceptance changes: `--live-edit-types-only` expects two Dimmer columns and
  one for Gobo, Focus and Other, because two of its three types share those
  channels and values. It also requires the split, the "All" column, and that
  columns join only after the edit ends. `--attribute-categories-only` narrows
  to one fixture from Fader, where that fixture still has its own column.
- Covered by the new `check:fixture-value-columns` and by
  `check:scene-edit-faders`; the web harness cannot write scene values, so the
  live edit on the stage was checked natively.

## Syndocal 3D in the Windows installers (owner 2026-12-14)

- The NSIS and MSI installers add `syndocal-3d.exe`, its third-party notices and
  a Start menu shortcut, and remove all three. macOS and Linux packages are
  unchanged.
- `app/scripts/build-viewer.mjs` builds the viewer from the same source at bundle
  time and stages it beside `syndocal.exe`. It is not a Tauri resource: those are
  pinned by hash and must exist before every compile.
- A running viewer is closed first. Setup asks in every visible mode, because the
  viewer can hold an unsaved 3D layout; a silent install closes it.
- An update adds the shortcut only when the installed version had no viewer.
- Changed acceptance: the approved payload is nineteen files instead of seventeen.
  The viewer is a required project binary in the signing inventory, so a package
  without it, or with a damaged one, is rejected. The signed route signs it too.
- The product version stays `1.2.0-rc.3`. A published build needs the next
  candidate number with its tag and evidence.
- Changed acceptance: the bundling audit of parent processes ignores Chromium's
  own `--enable-features=` and `--disable-features=` arguments, which stopped a
  local bundle started from a Chromium-based desktop app. Cargo and Tauri have
  neither option. Every Cargo feature form is still rejected beside them, and a
  command line that names the toolchain is audited unchanged.

## Browser checks clean up after themselves (2026-12-14)

- Headless Edge relaunches itself, so the spawned process exits at once. Several
  checks took that as "already closed" and left about 13 processes per run.
- `app/scripts/headless-browser-lib.mjs` now ends every process that uses the
  run's own profile, and nothing else. FX UX, FX thumbnail, Perform first show and
  the monitor benchmark also clear what a killed run left behind.
- Edge signed test profiles in with the Windows account and synced the owner's
  extensions. Their welcome tabs covered the page under test and made screenshots
  time out. Spawned test browsers now run without sign-in, sync or extensions.
- CI ran three commands in one PowerShell step, which reports only the last exit
  code and hid a line-ending mismatch in the generated installer hook. The hook
  sources are now LF and each command has its own step.
- Three checks had fallen behind the app and pass again without product changes:
  group canvas and clip slots now open the right disclosure, since Layer groups
  start closed; cue audio allows the two read-only guards (`standby_sync_status`,
  `agent_authority_status_v1`) that the viewport checks already allowed.

## Opening Syndocal 3D from Syndocal (2026-12-14)

- The viewer was installed but nothing in Syndocal opened it. The stage header has
  a "3D" button and Tools has "Open the stage in 3D". Either starts the viewer
  already connected to the open show; pressing again brings it forward.
- The app starts only the viewer beside its own executable. It serves the stage on
  a loopback-only port with a fresh PIN and ignores every command sent back, so
  the viewer can read the show and cannot operate it. Web Remote is separate and
  stays as the operator left it.
- The viewer closes with Syndocal unless its 3D layout is unsaved or it shows
  another source. The release viewer no longer opens a console window.
- The engine republishes its snapshot many times a second. A viewer read that landed
  on one of those moments was answered as busy, so the viewer stalled on "Editor
  busy". The viewer's feed now tries again for up to 0.2 s before saying so.
- Changed acceptance: one command, `open_stage_viewer`, joins the frozen
  inventories (515 to 516 frontend commands) with a new fingerprint. "3D" joins
  the terms that read the same in every language.

## The plan's facing mark follows the beam (2026-12-14)

- At yaw 0 the beam leaves down the plan, in 2D and in 3D, but the facing mark and
  the turn handle pointed up. They agreed only at 90 and 270 degrees. Both now
  point the way the beam leaves, and dragging the handle aims the beam.
- A fixture drawn as a row of cells (bars, strobes) keeps its handle square to the
  row: stored cell offsets, also from Daslight, turn clockwise on the plan. The two
  agree at 90 and 270 degrees. At other angles the plan and the 3D view still turn
  a bar opposite ways; changing that would reorder cells in saved shows.
- Changed acceptance: the installation orientation check also requires the mark,
  the handle and its drag to match the beam at seven angles.

## No selection column beside the CONTROL stage (2026-12-14)

- The owner asked for the column left of the EDIT stage to go: select all, invert,
  keep every 2nd/3rd/4th and previous/next cell. The stage takes its width.
- Select all stays on the stage header and Ctrl/Cmd+A. Invert, keep every Nth and
  stepping the pick are removed, with their code.
- Changed acceptance: the stage chrome check requires the column to be absent
  instead of present with seven tools. The cell pick checks for the removed
  operations are gone with them.
