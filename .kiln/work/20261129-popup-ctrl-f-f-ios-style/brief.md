# Brief — 20261129-popup-ctrl-f-f-ios-style

## What is asked

The user's words (2026-11-29):
- "I want a behavior like DeepL app. I select the text → enter the hotkey → a popup displays. Can we do the same 'Ctrl f f' → then open a popup with iOS style." They attached a screenshot of DeepL's Windows popup: a dark card with tabs, a result box, and Copy and Replace buttons.
- "Research the iOS style instead of copy of Chord."
- "We cover any style (animations, effect, shadow, border, ...)."
- "Also, include a short guide (step 1, 2, 3, ...) at fill API key UI when installing."

Decided by the user through questions on 2026-11-29:
- **Trigger:** Ctrl+F F, as asked. They chose it over Ctrl+Alt+F and Ctrl+C C knowing it needs a keyboard hook that delays Find by about 0.3 s.
- **Content:** style tabs only (Fix / Better / Casual / Professional), with no Translate tab.
- **UI:** native, drawn by fixit, iOS 17/18 style from the research, as a **self-drawn card**: solid background, 13 px continuous corners, its own shadow, no acrylic.

**Success:** select text in any app (terminals excepted), hold Ctrl and tap F twice. An iOS-style card appears near the text, already working on the first tab. It shows the result, switches style on a tab click, and offers Copy and Replace. The installer's key page tells a new user, in numbered steps, how to get a Gemini key.

**Out of scope:** translation, editing the result text, Liquid Glass effects, acrylic blur, and changes to the existing instant hotkeys (Ctrl+Alt+G / B), which stay as they are.

## What I found

- Research on iOS style (subagent, 2026-11-29) produced a token table, an animation table, component states, accessibility mappings and Windows API mapping. Apple publishes only some of the values: type ramp, system colors, the 44 pt hit target, contrast rules and the material tiers. The rest are measured values, marked [U] in the research.
- **Licenses:** SF Pro and SF Symbols may not ship on Windows. The popup uses Segoe UI Variable (Segoe UI on Win10) and Lucide-style icons (ISC), drawn as vector paths.
- **The user's PC:** Windows 11 23H2, build 22631, transparency on. Chord (with its own WH_KEYBOARD_LL hook) and AutoHotkey (window.ahk, only Win+Alt hotkeys) are running.
- **Existing code to reuse:**
  - `rewrite.rs`: `foreground_exe`, clipboard save/copy/restore, `ask_gemini`, `send_ctrl`, `wait_modifiers_released`, the window-changed guard.
  - `tray.rs`: the message loop, config reload and balloons.
  - `config.rs`: `Config`, `resolve` and `style`.
  - `gemini.rs`: `fit`.
  - None of the current code draws a window. Direct2D/DirectWrite features would be new to the `windows` crate feature list.
- **Ctrl+F F needs a WH_KEYBOARD_LL hook.** The first Ctrl+F must be held back until it is clear whether a second F follows, then replayed with SendInput when it doesn't. The design notes ruled out a hook to avoid clashing with Chord; the user has now accepted that trade-off. Chord's hook runs too, and the two hooks must ignore each other's injected keys.
- The installer key page today (`installer/fixit.iss`) shows one paragraph. The guide becomes numbered steps plus a link that opens https://aistudio.google.com/apikey.

## Still unknown

- How the hook behaves next to Chord's hook on the user's PC. This needs a manual check.
- Where the selection is on screen in apps that do not report a caret (Chrome, Electron). The fallback is the mouse position.

## Past learnings

none relevant: the project keeps no learnings.

## Classification

**full**: a new subsystem (keyboard hook, popup window, drawing and animation) plus an installer change.
