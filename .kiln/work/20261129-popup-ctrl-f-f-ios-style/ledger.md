# Ledger — 20261129-popup-ctrl-f-f-ios-style

Spec read. Baseline full verify green.
Pre-flight: T4 consumes T3 constants; T7 consumes T1 PopupConfig, T2 DoubleTap, T6 capture_selection; T8 consumes T3 tokens/geometry, T4 place/layout, T5 PopupState, T6 paste_into/set_text_visible/ask_gemini, T7 BUSY + messages — consistent with Interfaces.
Cross-model doubt skipped: non-interactive context. Browser check not run: no browser UI.
Task 1: complete (6 popup config tests RED→GREEN; design.md config, Two modes, Popup, Left out updated; Windows check: one expected dead-code warning, popup field read from Task 7)
Task 2: Ruling: a held Ctrl's autorepeat key-down passes without disarming — spec's "any other key replays" would cancel a double tap when Ctrl was held >500 ms before the first F — cost if wrong: none (Ctrl is already down at the app).
Task 2: Ruling: every Replay clears swallow_f_up — after a replay the app has seen F down+up, and later repeat downs pass, so the real F up must pass too or the app keeps F down — cost if wrong: an orphan F up (harmless).
Task 2: complete (12 doubletap tests RED→GREEN, incl. ctrl_repeat_while_armed_passes and shift_added_while_armed_replays beyond the plan's list)
Task 3: Ruling: spring test threshold ≥0.98 at t=d (math: 0.986), ≥0.999 at 2d; animations snap to 1 at t≥d — research's "99% at d" was wrong — cost if wrong: none.
Task 3: Ruling: shadow layer alphas are 1−(1−α)^wᵢ with normalised Gaussian weights, so the stack composites to exactly α — cost if wrong: shadow intensity off by eye, tunable.
Task 3: complete (7 style tests RED→GREEN incl. corner_path_small_rect_clamps)
Task 4: Ruling: Measured carries the button label widths (Copy width = max of "Copy"/"Copied") because the spec sizes buttons by content — cost if wrong: none.
Task 4: complete (10 layout tests RED→GREEN incl. tall_anchor_with_no_room_clamps_inside, buttons_sized_by_content_at_the_edges)
Task 5: Ruling: selecting a tab whose request failed re-requests it (retry) — spec silent on recovery; a network blip otherwise leaves the tab dead — cost if wrong: an extra request.
Task 5: Ruling: selecting another tab clears the "Copied" state — it refers to the previous tab's text — cost if wrong: none.
Task 5: complete (9 popup_state tests RED→GREEN incl. other_popup_response_ignored, failed_tab_retries_on_select)
Task 6: Ruling: in the hotkey path the clipboard is now restored right after the copy, before the Gemini call, instead of after the paste — same end state, and the user's clipboard is intact during the wait — cost if wrong: none observable.
Task 6: Ruling: run() keeps refusing to paste when the foreground changed (never pulls focus back); only paste_into's caller in the popup relies on bring_to_front — a hotkey user who alt-tabs to a terminal must not get text pasted there — cost if wrong: none.
Task 6: complete (Windows check: dead-code warnings only for not-yet-wired modules; 84 tests pass)
Task 7: complete (hook.rs + tray wiring + DPI awareness; Windows check: only dead-code warnings for Task 8's modules; WM_APP_SELECTION handler is a placeholder that Task 8 replaces)
Task 8: Ruling: hover and press highlights ease exponentially (τ = spec duration / 3) instead of a per-element bezier/spring — visually equivalent at 80–250 ms, far less state — cost if wrong: highlight timing slightly off, tunable.
Task 8: Ruling: popup state is taken out of its thread_local slot per message (with_popup) rather than borrowed — Win32 calls inside handlers (SetForegroundWindow, ShowWindow, DestroyWindow) send messages back synchronously and would hit a live RefCell borrow — cost if wrong: a message arriving mid-handler is ignored.
Task 8: Ruling: closing posts WM_APP_CLOSE instead of destroying inside the frame handler, for the same reentrancy reason — cost if wrong: one extra message.
Task 8: Ruling: WM_MOUSELEAVE defined locally (0x02A3) rather than enabling the Win32_UI_Controls feature for one constant — cost if wrong: none.
Task 8: Ruling: layout::BUTTON_GAP removed — Copy and Replace sit at opposite edges sized by content, so a gap constant is meaningless — cost if wrong: none.
Task 8: complete (popup.rs + icons.rs compile clean with no warnings; 84 tests pass; rendering verified only by CI build and on the PC)
Task 9: complete (key page SubCaption guide + Open Google AI Studio link; URL appears once; ISCC compile and page fit checked by the PR's CI build and on the PC)
Task 10: complete (README Popup section, [popup] config line, popup + installer-guide manual checks, Credits for Lucide; CHANGELOG 0.3.0 matched by the workflow regex; version 0.3.0 in Cargo.toml and Cargo.lock)
Handover: matrix audit — doubletap rows (9), placement rows, long text, stale response, error disables actions, [popup] config rows and missing-section default all have tests that ran green. Not unit-tested (Windows-only, manual checklist): "no selection → no popup, BUSY released" and "popup already open → hook passes Ctrl+F".
Review: fix pass applied for triage #1–#25 (see review.md); user kept "send on open" and "on for upgraders" (AskUserQuestion).
Review: Ruling: the hook moved to its own thread (bare GetMessageW loop, thread timer via SetTimer(None)) — the tray thread now renders the popup — cost if wrong: one more idle thread.
Review: Ruling: messages that arrive while a handler has the popup out of its slot are queued and re-posted (TAKEN/DEFERRED), not dropped — supersedes the Task 8 "a message arriving mid-handler is ignored" ruling.
Review: Ruling: Copy now copies `gemini::fit(selection, result)`, the text Replace pastes.
