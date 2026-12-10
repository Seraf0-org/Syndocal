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

## Next rounds

- Setup > Security (AI access) reads as a developer console: keep status,
  paired clients, Pair and Revoke all visible; fold exact grants / operation
  consent into an advanced disclosure (M).
- Edit > Video Media Properties: Layer groups form shows under the empty
  state; put it in its own closed disclosure.
- Control > Lighting has two EDIT/LIVE toggles (desk arrange vs fader write).
- Timeline toolbar Speed/Repeat resize modes have no group caption.
- Control > Both shows no safety-blackout state while Timeline does.
