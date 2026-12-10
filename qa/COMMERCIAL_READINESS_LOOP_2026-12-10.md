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

## Next rounds

- DMX table: Refresh status / Rescan devices are near-synonyms; the "Safety
  blackout engaged" pill reads as a button.
- Fresh Fable audit of screens not yet reviewed (Edit > Video, Setup >
  Lighting patch, Security, Timeline inspector) before deciding the loop is done.
