# fixit Popup (Ctrl+F F) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: use kiln-implement to work this plan task by task. Steps use checkbox (`- [ ]`) syntax, and a checked box is a claim kiln re-checks rather than believes.

**Goal:** Ctrl+F F opens an iOS-style card that rewrites the selection in a chosen style, with Copy and Replace. The installer's key page gets a numbered guide.

**Architecture:**
- Five pure, Linux-tested modules hold every decision:
  - `doubletap` (key state machine);
  - `style` (tokens, motion math, corner and shadow geometry);
  - `layout` (placement and card rects);
  - `popup_state` (tabs, cache, generations, button states);
  - `config` (`[popup]`).
- Three Windows modules do the OS work:
  - `hook` (WH_KEYBOARD_LL glue and key replay);
  - `popup` (layered window, Direct2D/DirectWrite drawing, input, animation, focus);
  - `icons` (Lucide shapes as D2D geometry).
- `rewrite` is split into shared capture and paste routines.

**Tech Stack:** Rust 2024, `windows` 0.58 with Direct2D/DirectWrite features added, Inno Setup 6.

**Spec:** `.kiln/work/20261129-popup-ctrl-f-f-ios-style/spec.md` holds every value: tokens, timings, sizes, rules. Read it with this plan.

## Global Constraints

- Crates: `toml`, `windows` and `embed-resource` only.
- The hook callback never blocks. It passes every `LLKHF_INJECTED` event and passes everything when a terminal is in front or `BUSY` is set. It never logs keys or text.
- Every value, size, color, duration and message comes from the spec. Where the spec gives a number, the code uses that number.
- Full step: `$HOME/.cargo/bin/cargo test && $HOME/.cargo/bin/cargo check --target x86_64-pc-windows-gnu`, with no warnings.
- Version 0.3.0.

## Risk flags

- security: a global low-level keyboard hook sees every keystroke and injects input; it must not log, and must pass injected and terminal input untouched
- performance: hook latency (Windows unhooks slow hooks) and a ~60 fps redraw loop
- public-api: new `[popup]` config section, the Ctrl+F behaviour change in every app, the hotkey modifier timeout 1 s → 3 s
- ui: the popup card, its states and animations, the installer page

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected | Error handling |
|---|---|---|---|
| Double tap | Ctrl↓ F↓ F↑ F↓ F↑ | Arm, Swallow, Trigger, Swallow | — |
| Single Ctrl+F | Ctrl↓ F↓ F↑ … 300 ms | Arm, Swallow, Replay{false} | — |
| Ctrl+F then Ctrl+S | Ctrl↓ F↓ S↓ | Arm, Replay{true} on S↓ | — |
| Quick release | Ctrl↓ F↓ F↑ Ctrl↑ | Replay{true} on Ctrl↑ | — |
| Held Ctrl+F (repeat 500 ms) | F↓ … Timeout … F↓(repeat) | Arm; Replay{false}; Pass | — |
| Fast repeat (250 ms) | F↓ F↓(repeat while held) | Arm; Swallow (no trigger) | — |
| Shift+Ctrl+F | ctrl_only false | Pass | — |
| Triple tap | F↓F↑F↓F↑F↓ | …Trigger, then the third F arms | — |
| Timeout while idle | Timeout | Pass (no-op) | — |
| No selection | empty copy | no popup, `BUSY` released | silent |
| Popup already open | trigger while `BUSY` | hook passes Ctrl+F | — |
| Stale response | tab A requested, user on tab B, A answers | cached, B still shown | — |
| Error on a tab | Gemini error | red message in the result area; Copy and Replace disabled | message |
| Placement | anchor near the bottom or right edge | flipped above, clamped | — |
| Long text | text over 280 DIP | area 280, scroll range > 0 | — |
| `[popup]` tabs | unknown, empty, over 5, enabled not bool | error naming the key | message |
| Missing `[popup]` with 6 styles | — | first 5 sorted | — |

## Review Focus

1. **The hook never stalls input.** No `OpenProcess`, lock or allocation on keys that are not a fresh Ctrl+F. Pinned by the code shape in Task 7, checked by reading.
2. **Replace focus return.** The target window regains focus before Ctrl+V. Pinned by the 500 ms foreground wait in Task 6 and by the manual check.
3. **Chord coexistence.** Injected keys from Chord pass untouched. Pinned by the `LLKHF_INJECTED` rule in Task 7 and by the manual check.
4. **Dark/light and High Contrast colors.** Pinned by the `style` token tests in Task 3.
5. **Config backward compatibility.** A 0.2.0 config without `[popup]` still loads. Pinned by the `missing_popup_section_defaults` test in Task 1.

---

### Task 1: `[popup]` config, DEFAULT and design.md

**Files:** Modify `src/config.rs`, `docs/design.md`

**Acceptance:**
- `Config` gains `pub popup: PopupConfig { pub enabled: bool, pub tabs: Vec<String> }`.
- DEFAULT gains `[popup] enabled = true`, `tabs = ["fix", "better", "casual", "professional"]`.
- design.md's example matches DEFAULT, and the other 3 design.md edits from the spec are made.

**Verification:** `cargo test config` passes.
**Depends on:** none · **Size:** S

- [ ] **Step 1: Failing tests:**
  - `popup_section_parses`;
  - `missing_popup_section_defaults` (6 styles give the first 5 sorted; enabled true);
  - `rejects_popup_unknown_tab`;
  - `rejects_popup_empty_tabs`;
  - `rejects_popup_over_five_tabs`;
  - `rejects_popup_enabled_not_bool`.

  Each error message names `popup.tabs` or `popup.enabled`.
- [ ] **Step 2:** Run them: FAIL.
- [ ] **Step 3:** Implement. Update DEFAULT and design.md: the config block, "Two modes", "Left out on purpose", and a new "Popup" subsection.
- [ ] **Step 4:** Run `cargo test`: all pass, including `default_matches_design_doc`.

### Task 2: Double-tap state machine

**Files:** Create `src/doubletap.rs`

**Acceptance:** It implements the spec's rules exactly: `Event`, `Action` (Pass/Swallow/Arm/Trigger/Replay{reinject}) and `DoubleTap::on`. VK_F is 0x46 and VK_CONTROL is 0x11; other VKs are passed through as given.

**Verification:** `cargo test doubletap` passes, covering every doubletap row of the matrix.
**Depends on:** none · **Size:** S

- [ ] **Step 1: Failing tests,** one per matrix row plus the spec's list: `double_tap_triggers_and_swallows_second_up`, `single_tap_times_out`, `other_key_replays_and_reinjects`, `ctrl_release_replays`, `held_ctrl_f_replays_once_then_passes_repeats`, `fast_repeat_never_triggers`, `shift_ctrl_f_passes`, `f_alone_passes`, `triple_tap_triggers_once_then_rearms`, `timeout_when_idle_is_noop`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.

### Task 3: Style tokens, motion math, geometry

**Files:** Create `src/style.rs`

**Acceptance:**
- `pub struct Rgba(f32, f32, f32, f32)`.
- `pub enum Theme { Dark, Light, HighContrast(SysColors) }`.
- `pub fn tokens(theme) -> Tokens`, with every token in the spec's table; HighContrast takes them from the passed `SysColors`.
- `pub fn spring(t: f32, d: f32) -> f32`.
- `pub fn ease_in(t, x1, y1, x2, y2) -> f32` (cubic-bezier).
- `pub enum PathOp { Move(f32, f32), Line(f32, f32), Cubic(f32, f32, f32, f32, f32, f32) }`.
- `pub fn corner_path(x, y, w, h, r) -> Vec<PathOp>`.
- `pub fn shadow_layers(blur: f32, alpha: f32, steps: usize) -> Vec<(f32 /*outset*/, f32 /*alpha*/)>`.
- The radii, sizes and timings from the spec as constants.

**Verification:** `cargo test style` passes.
**Depends on:** none · **Size:** M

- [ ] **Step 1: Failing tests:**
  - `dark_and_light_tokens_match_spec`, spot-checking card.bg, tint, label.secondary and border.outer;
  - `high_contrast_uses_system_colors`;
  - `spring_endpoints`: 0 at t=0, ≥0.99 at t=d, monotonic;
  - `ease_in_endpoints`;
  - `corner_path_tangent_points` at 1.528R and the control points at 0.16R;
  - `shadow_layers_composite_to_alpha`, where 1−Π(1−aᵢ) equals alpha within 0.01.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.

### Task 4: Placement and card layout

**Files:** Create `src/layout.rs`

**Acceptance:**
- `pub struct Rect { x, y, w, h: f32 }`.
- `pub enum Edge { Top, Bottom }`.
- `pub fn place(anchor: Rect, card: (f32, f32), work: Rect, gap: f32) -> (f32, f32, Edge)`.
- `pub struct Measured { result_text_h: f32 }`.
- `pub struct CardLayout { card, segments: Vec<Rect>, close, result, copy, replace, scroll_max: f32 }`.
- `pub fn layout(tabs: usize, m: Measured) -> CardLayout`, in DIP, with the spec's sizes.

**Verification:** `cargo test layout` passes.
**Depends on:** Task 3 (constants) · **Size:** S

- [ ] **Step 1: Failing tests:**
  - `places_below_anchor`;
  - `flips_above_near_bottom`;
  - `clamps_right_edge`;
  - `clamps_left_edge`;
  - `uses_second_monitor_work_area`;
  - `short_text_min_height_64`;
  - `long_text_caps_at_280_with_scroll`;
  - `segments_equal_width_fill_row`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.

### Task 5: Popup state

**Files:** Create `src/popup_state.rs`

**Acceptance:**
- `pub enum TabResult { Loading, Done(String), Failed(String) }`.
- `pub struct PopupState`.
  - Fields: tabs, selected, generation, results, copied_until.
  - Methods:
    - `new(tabs)`;
    - `select(i) -> Option<Request>`, which returns a request only when the tab has no result and none is in flight;
    - `on_response(gen, style, Result<String, String>)`;
    - `shown() -> &TabResult`;
    - `can_act() -> bool`;
    - `copied(now_ms)`;
    - `is_copied(now_ms) -> bool`;
    - `label(style) -> String` (first letter upper-cased).
- `pub struct Request { pub generation: u64, pub style: String }`.

**Verification:** `cargo test popup_state` passes.
**Depends on:** none · **Size:** S

- [ ] **Step 1: Failing tests:**
  - `first_select_requests`;
  - `cached_tab_does_not_rerequest`;
  - `stale_response_cached_not_shown`;
  - `error_disables_actions`;
  - `loading_disables_actions`;
  - `copied_expires_after_1800ms`;
  - `label_capitalizes`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.

### Task 6: Shared capture and paste in `rewrite.rs`

**Files:** Modify `src/rewrite.rs`

**Acceptance:**
- `pub fn capture_selection(owner: HWND) -> Result<Option<String>, String>`: saves the clipboard, copies, reads, and restores at once.
- `pub fn paste_into(target: HWND, owner: HWND, text: &str) -> Outcome`: brings `target` to the foreground, waiting up to 500 ms; saves the clipboard at paste time; then `set_text`, Ctrl+V, a 500 ms wait, and restore.
- `pub fn set_text_visible(owner, text) -> Result<(), String>`: no history-exclusion marker.
- `pub fn ask_gemini` is exported.
- `wait_modifiers_released` times out at 3 s.
- `run` behaves as before, built on the shared pieces.

**Verification:** the full step passes, and Windows check is clean.
**Depends on:** none · **Size:** S

- [ ] **Step 1:** Refactor `run` onto `capture_selection` and `paste_into`, keeping the window-changed guard. Run the full step: green.

### Task 7: Keyboard hook and tray wiring

**Files:** Create `src/hook.rs`; Modify `src/tray.rs`, `src/main.rs`

**Acceptance:**
- **Hook:**
  - `hook::install(tray: HWND) -> Result<(), String>` and `hook::uninstall()`.
  - The callback follows the spec's rules: `LLKHF_INJECTED` passes; the `BUSY` and terminal checks run only on an arming F down; `Replay` injects with fixit's `dwExtraInfo` tag; `Trigger` posts `WM_APP_POPUP`.
  - Timer id 2 on the tray window drives `Timeout`.
- **Tray:**
  - Installs the hook when `popup.enabled`, and re-checks on reload.
  - On `WM_APP_POPUP`, takes `BUSY`, records the target and anchor, and spawns the capture worker. The worker posts `WM_APP_SELECTION` (boxed String) or releases `BUSY`.
- **Main:** sets per-monitor DPI awareness v2 first.

**Verification:** full step green; Windows check clean.
**Depends on:** Tasks 1, 2, 6 · **Size:** M

- [ ] **Step 1:** Implement `hook.rs` and the wiring.
- [ ] **Step 2:** Run the full step: green, no warnings.

### Task 8: Popup window

**Files:** Create `src/popup.rs`, `src/icons.rs`; Modify `Cargo.toml` (windows features), `src/tray.rs` (open on `WM_APP_SELECTION`)

**Acceptance:**
- **Window:** a layered `WS_POPUP` + `TOOLWINDOW` + `TOPMOST` window at the `layout::place` position. The size is the card plus a 24 DIP shadow margin, scaled by DPI.
- **Drawing:** `ID2D1DCRenderTarget` in software mode, grayscale text, into a premultiplied DIB, presented with `UpdateLayeredWindow`. The frame shows:
  - the shadow layers, the continuous-corner card, the hairline and the inner top stroke;
  - the segmented control: track, thumb with its shadow, labels, separators;
  - the close button;
  - the result text (DirectWrite, wrapped, ellipsis trimming on labels, scroll with fades), or the shimmer, or the error;
  - Copy and Replace with their icons.
- **States:** hover, pressed, disabled and the keyboard focus ring, as in the spec's state table.
- **Animations:** every row of the spec's motion table, driven by a 16 ms timer only while something animates. Reduce Motion and High Contrast as specified.
- **Input:** mouse (hover, press, click, wheel scroll) and keys (Tab, Shift+Tab, Left, Right, Enter, Esc, Ctrl+C).
- **Focus:** taken with `AttachThreadInput`. Dismissed by `WA_INACTIVE` or `EVENT_SYSTEM_FOREGROUND`, except during Replace.
- **Requests:** run on worker threads; responses come back through `PostMessage` to the popup, which feeds `PopupState`.
- **Actions:**
  - Copy calls `set_text_visible`, then starts the copied animation.
  - Replace fades out, then a worker calls `paste_into(target, tray, fit(sel, result))`. A `Failed` result becomes a tray balloon.
  - Close releases `BUSY`.

**Verification:** full step green; Windows check clean. Rendering and behaviour are checked by the PR's CI build and on the PC (Task 10).
**Depends on:** Tasks 3, 4, 5, 6, 7 · **Size:** L

- [ ] **Step 1:** `icons.rs`: Lucide `x`, `copy`, `check` and `arrow-left-right`, as D2D path geometry from their 24-unit SVG coordinates, scaled to 16 DIP.
- [ ] **Step 2:** `popup.rs`: window, render loop and drawing.
- [ ] **Step 3:** Input, focus, actions and animations.
- [ ] **Step 4:** Run the full step: green, no warnings.

### Task 9: Installer guide

**Files:** Modify `installer/fixit.iss`

**Acceptance:** the key page has the one-line description, the numbered guide in the SubCaption, and the "Open Google AI Studio" link label with `OnClick` → `ShellExec` to https://aistudio.google.com/apikey, exactly as in the spec.

**Verification:** `grep -n 'aistudio.google.com/apikey' installer/fixit.iss` finds the URL once. ISCC compiles it in the PR's CI.
**Depends on:** none · **Size:** XS

- [ ] **Step 1:** Edit the `.iss`. **Step 2:** Run the grep.

### Task 10: Docs, version, release check

**Files:** Modify `README.md`, `CHANGELOG.md`, `Cargo.toml` (0.3.0), `Cargo.lock`

**Acceptance:**
- **README:** a Popup section (use, keys, `[popup]`, the Find-delay trade-off, how to turn it off), the installer guide under Install, Lucide under Credits, and manual checklist items: popup flows, Chord coexistence, installer guide and link.
- **CHANGELOG:** a 0.3.0 section, including the 1 s → 3 s modifier timeout.

**Verification:** `grep -n '^## ' README.md` shows Popup; the CHANGELOG 0.3.0 section matches the workflow regex; the full step is green.
**Depends on:** Tasks 1–9 · **Size:** S

- [ ] **Step 1:** Edit. **Step 2:** Run the checks.
