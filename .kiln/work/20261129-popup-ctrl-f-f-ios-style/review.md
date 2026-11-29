# Review — 20261129-popup-ctrl-f-f-ios-style

lenses: reviewer reported, blind-hunter reported, edge-case-hunter reported, verification-gap reported, intent-alignment reported, code-review-specialist reported, security-auditor reported, test-engineer reported, performance reported

Learnings: none. The project keeps no learnings.
Bar: nothing lowers the bar. Cargo.lock was not scanned (lock file).
Rules: no rule is routed to this change, so there is no checklist.

Scope — predicted 17 · actual 17

Suite after the fix pass: 88 tests pass (`cargo test`), and `cargo check --target x86_64-pc-windows-gnu` is clean with no warnings. Nothing here ran on Windows: hook, popup drawing, focus and the installer page are proven only by the PR's CI build and the manual checklist on the PC.

User decisions at triage (AskUserQuestion, 2026-11-29): the card asks Gemini **on open** (security-auditor's "confirm first" declined), and a missing `[popup]` section means **on** for upgraders.

## Triage log

Grade = severity × likelihood, set by me after checking each finding against the code. Readers' own grades are disregarded.

| # | Reader(s) | Location | Finding | Verdict | Grade | Route |
|---|---|---|---|---|---|---|
| 1 | reviewer, blind-hunter, edge-case-hunter, code-review-specialist | popup.rs wndproc | Alt+F4 → WM_CLOSE → DestroyWindow; `WM_DESTROY => {}` leaves the popup in its slot and BUSY set: every hotkey dead until restart. | true | Critical × Likely | fixed: WM_CLOSE posts WM_APP_DISMISS (normal close); WM_DESTROY backstop cleans up and releases BUSY |
| 2 | test-engineer, edge-case-hunter, code-review-specialist, reviewer | config.rs `popup`, popup.rs `thumb_x`/`on_key` | No styles → `tabs = []` → `segments[0]` panics inside wndproc (process abort); `tabs - 1` underflows. | true | Critical × Unlikely | fixed: empty tabs force `enabled = false` (test `no_styles_turns_popup_off`); `open` refuses empty tabs |
| 3 | test-engineer, edge-case-hunter, code-review-specialist | popup.rs `render` | `ensure_surface` failure returns before `finish`, so a dismiss never ends and BUSY stays set. | true | Important × Unlikely | fixed: finishes the dismiss (or closes with a balloon) |
| 4 | edge-case-hunter, reviewer, code-review-specialist | popup.rs `with_popup` | Copy's clipboard wait pumps messages while the popup is out of its slot: a reply is dropped (tab stuck Loading), a dismiss or close is lost. | true | Important × Unlikely | fixed: TAKEN flag + DEFERRED queue re-posts replies, dismisses and closes once the popup is back |
| 5 | performance, blind-hunter, edge-case-hunter, reviewer | hook.rs on the tray thread | The LL hook shares the thread that renders the popup in software at 60 fps; slow frames delay every keystroke and can make Windows silently remove the hook. | true | Important × Possible | fixed: the hook runs on its own thread with a bare message loop and a thread timer |
| 6 | edge-case-hunter, blind-hunter, reviewer | popup.rs input during dismiss | Keys or clicks during the 150 ms Replace fade change the tab: Replace pastes another tab, or nothing. | true | Important × Possible | fixed: select/activate/copy/on_key ignore input once dismissing |
| 7 | reviewer, blind-hunter, code-review-specialist | popup.rs `on_key` | Tab focuses ×/Copy, but no key presses them; Enter on × replaces the text. | true | Important × Possible | fixed: Space presses the focused control; Enter presses × or Copy when focused, else Replace |
| 8 | test-engineer, edge-case-hunter, reviewer | doubletap.rs | Holding the second F after Trigger passes autorepeat Ctrl+F to the app (Find opens behind the card). | true | Minor × Likely | fixed: repeats of a swallowed F are swallowed (test `held_second_f_repeats_are_swallowed`) |
| 9 | verification-gap, test-engineer | doubletap.rs `(true, false)` | Armed + fresh F without Ctrl-only has no test. | true | Minor × Possible | fixed: test `f_without_ctrl_while_armed_replays` |
| 10 | security-auditor | tray.rs trigger worker | Target and terminal guard checked at arm time, not before the injected Ctrl+C (up to 3 s later). | true | Important × Unlikely | fixed: worker re-checks foreground == target and `guard::blocked` |
| 11 | security-auditor | rewrite.rs `paste_into` | Replace pastes into the stored window without re-checking the guard. | true | Important × Unlikely | fixed: refuses to paste when the front app is a terminal |
| 12 | edge-case-hunter, reviewer | hook.rs `popup_unavailable` | Elevated foreground (`foreground_exe` None) still arms; injected replay is dropped by UIPI, so Ctrl+F is lost. | true (mechanism per UIPI docs; not run) | Important × Possible | fixed: an app fixit cannot open is left alone; manual check added |
| 13 | blind-hunter, edge-case-hunter, reviewer | popup.rs `finish` | Replace's worker asks for the foreground after the popup is hidden; Windows may refuse. | maybe: depends on foreground-lock rules | Minor × Possible | fixed: `SetForegroundWindow(target)` before hiding |
| 14 | blind-hunter | popup.rs `copy` | Copy puts the raw result on the clipboard; Replace pastes `gemini::fit` of it. | true | Minor × Likely | fixed: Copy uses the same text |
| 15 | verification-gap, edge-case-hunter, blind-hunter | config.rs | Duplicate tabs accepted; two tabs share one result. | true | Minor × Unlikely | fixed: rejected (test `rejects_popup_tab_twice`) |
| 16 | verification-gap | popup.rs `select` | A failed tab cannot be retried by choosing it again. | true | Minor × Possible | fixed |
| 17 | performance, code-review-specialist, edge-case-hunter, reviewer | popup.rs `layout`/`measure` | Every frame and mouse move re-shapes the full result text. | true | Minor × Likely | fixed: layout cached, rebuilt when the shown text changes |
| 18 | reviewer | layout.rs SHADOW_MARGIN | 24 DIP margin clips the 8 + 24 DIP shadow. | true | Minor × Likely | fixed: 32 |
| 19 | reviewer | popup.rs Failed text | Long errors show scroll fades but do not scroll. | true | Minor × Unlikely | fixed |
| 20 | reviewer | popup.rs tab order | Tab order differs from the spec (tabs, Copy, Replace, Close). | true | Minor × Likely | fixed |
| 21 | reviewer, blind-hunter, edge-case-hunter, test-engineer | hook.rs `set_enabled(false)` while armed | The held Ctrl+F is lost. | true | Minor × Unlikely | fixed: the hook thread replays on exit |
| 22 | blind-hunter, reviewer | hook.rs `replay` | Reinjected key uses `MapVirtualKeyW` instead of its own scan code. | true | Minor × Unlikely | fixed |
| 23 | verification-gap | rewrite.rs `capture_selection` | A restore failure now discards a good copy (old code ignored it). | true | Minor × Unlikely | fixed: ignored again |
| 24 | code-review-specialist, reviewer, blind-hunter | README Credits | ISC/MIT notices missing for the copied icon geometry. | true | Important × Likely | fixed: both notices, verbatim from Lucide's LICENSE, in README (shipped by the installer) |
| 25 | blind-hunter, security-auditor | README | System-wide hook and Copy's clipboard-history behaviour undocumented; pure-module list stale; checklist misses Alt+F4, elevated app, fast typing, Space/Enter on focus. | true | Minor × Likely | fixed |
| 26 | security-auditor | design | Sends on open, on for upgraders; no app deny list. | true | Important × Possible | user decided: keep (on open, on for upgraders); deny list noted for later |
| 27 | intent-alignment | rewrite.rs / CHANGELOG | Old hotkeys change: 3 s release wait, clipboard restored right after copy. Brief said they stay as they are. | true; both are listed in CHANGELOG, and the 3 s wait answers the user's "release the hotkey" report | Minor × Likely | note |
| 28 | intent-alignment | spec | Card opens after Ctrl is released, not while held. | true; needed to copy the selection | Minor × Likely | note |
| 29 | reviewer, blind-hunter | popup.rs placement | Card re-placed every frame; may flip above the anchor when the result grows. | true | Minor × Possible | note |
| 30 | blind-hunter, edge-case-hunter, reviewer, code-review-specialist | hook.rs replay ordering | Physical keys queued behind the swallowed event may reach the app before the SendInput replay; other tools' injected keys pass while armed; replayed key reaches other hooks as injected (Chord may skip it). | maybe: depends on the input thread; not testable here | Minor × Possible | note (manual check "Ctrl+F then quickly typing") |
| 31 | blind-hunter, edge-case-hunter | popup.rs `take_focus` | If Windows refuses focus, nothing dismisses the card. | maybe | Minor × Unlikely | note |
| 32 | security-auditor, blind-hunter, reviewer | lparam boxes | Raw `Box` pointers in lparam; same-desktop process could post a bogus pointer; a reply to a destroyed window leaks its box. | true; same-user, no privilege gain | Minor × Unlikely | note |
| 33 | blind-hunter | a11y | No UI Automation; no keyboard scrolling; installer link not keyboard-reachable; High Contrast errors look like results. | true | Minor × Likely | note |
| 34 | performance | popup.rs drawing | Shadows/geometries/brushes rebuilt every frame; shimmer at 60 fps for the whole wait; 1.8 s of identical "Copied" frames. | true; no longer on the hook's thread | Minor × Likely | note |
| 35 | blind-hunter | popup.rs | Shadow pixels catch clicks; request threads never cancelled; non-text clipboard wiped by capture (pre-existing). | true | Minor × Possible | note |
| 36 | reviewer | tray.rs caret | Caret of a DPI-unaware app is in logical coordinates. | true; cosmetic, clamped on screen | Minor × Possible | note |
| 37 | code-review-specialist | nits | Copy resting fill midpoint; white shimmer band; long `use` line; module order in main.rs. | true | Minor × Likely | drop |
| 38 | verification-gap, test-engineer | popup.rs keyboard/hit logic | Pure logic on `Popup` has no test seam. | true | Minor × Possible | note |
| 39 | test-engineer | style.rs | `spring(t, 0)` / `shadow_layers(_, _, 0)` give NaN. | true; unreachable with current constants | Minor × Unlikely | drop |
