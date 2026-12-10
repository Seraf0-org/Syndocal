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

## Next rounds

Layout (viewport checks; check the completion flow before restructuring):
- Sync tab: lead with this computer's output state, fold standby/lease/takeover
  into one advanced disclosure; no disabled primary button.
- DMX table: merge Refresh status / Rescan devices; "Safety blackout engaged"
  pill reads as a button.
- Shortcuts dialog Close overlaps its last paragraph.
- Edit > Lighting attributes empty text with fixtures patched.
