# Spec: fixit popup (Ctrl+F F) and installer key guide

## Objective

The user selects text and, holding Ctrl, taps F twice. A small iOS-style card appears near the text and immediately rewrites it with the first style tab. The user can switch tabs, copy the result, or replace the selection with it. The existing instant hotkeys (Ctrl+Alt+G / B) stay unchanged. The installer's key page gains a numbered guide for getting a Gemini key.

Acceptance criteria:

1. Ctrl+F F within 300 ms, with only Ctrl held, opens the popup over the app in front. A single Ctrl+F, or Ctrl+F held down, still reaches the app as Ctrl+F, at most 300 ms late, with keys in their original order. Ctrl+F sent by another program, such as Chord, is never delayed.
2. The popup opens with the first tab selected and a loading shimmer, then shows that style's result. Clicking another tab shows that tab's result. Each style is requested at most once per popup, and a response that arrives after the user moved to another tab never replaces the visible tab's text.
3. **Copy** puts the shown result on the clipboard and morphs to "✓ Copied" for 1.8 s.
4. **Replace** closes the popup, returns focus to the original window and pastes the result over the selection. The clipboard ends up as it was just before Replace, so a Copy made in the popup survives.
5. Esc, the close button, or clicking outside the popup closes it without changing anything.
6. The popup refuses terminals, the same as the hotkeys, and does nothing (no popup) when no text is selected.
7. The popup follows the dark and light Windows theme and the accessibility settings listed below.
8. The installer key page shows the numbered guide and a working "Open Google AI Studio" link.

## The trigger: `src/doubletap.rs` (pure) + `src/hook.rs` (Windows)

A `WH_KEYBOARD_LL` hook, installed on the tray thread, feeds a pure state machine.

```rust
pub enum Event { Down(u32 /*vk*/), Up(u32), Timeout }
pub enum Action {
    Pass,
    Swallow,
    /// Swallowed; the caller starts (on arm) or kills (on trigger) the 300 ms timer.
    Arm,
    Trigger,
    /// Swallow the current event, then inject F down, F up and, when `reinject` is true,
    /// the current event again. With `reinject` false (Timeout), nothing else is sent.
    Replay { reinject: bool },
}
pub struct DoubleTap { armed: bool, f_down: bool, swallow_f_up: bool }
impl DoubleTap {
    pub fn new() -> Self;
    /// `ctrl_only`: Ctrl down; Alt, Shift and Win up, at the time of the event.
    pub fn on(&mut self, event: Event, ctrl_only: bool) -> Action;
}
```

**F down (VK 0x46)**
- **F already held:** this is autorepeat. Armed → `Swallow`. Idle → `Pass`, and it never arms. Holding Ctrl+F therefore replays once at the timeout and then passes its repeats.
- **Fresh press, Idle and `ctrl_only`:** `Arm`. Armed is set, and so is `swallow_f_up`.
- **Fresh press, Armed and `ctrl_only`:** `Trigger`. Back to Idle, and `swallow_f_up` is set, so the second F's key-up is swallowed too.
- **Fresh press, Idle without `ctrl_only`:** `Pass`.
- **Fresh press, Armed without `ctrl_only`:** `Replay { reinject: true }`, then Idle.

**F up**
- Clears `f_down`.
- If `swallow_f_up` is set: `Swallow`, then clear it. Otherwise `Pass`.
- Stays Armed.

**Any other key, down or up, including Ctrl up**
- Armed → `Replay { reinject: true }`, then Idle.
  - The app receives F down, F up and then this key.
  - On Ctrl up that reads as Ctrl+F, because the app has seen Ctrl down and not yet Ctrl up.
- Idle → `Pass`.

**Timeout**
- Armed → `Replay { reinject: false }`, then Idle.
  - The caller also injects Ctrl down before and Ctrl up after if `GetAsyncKeyState(VK_CONTROL)` reads up. That covers an injected Ctrl up the hook never saw.
- Idle → no-op (`Pass`).
- Every path out of Armed calls `KillTimer`.

**The hook callback (`hook.rs`)**
- Events with `LLKHF_INJECTED` pass untouched and never reach the state machine. That covers fixit's replay and other tools' keys, including Chord's.
- Injected events carry fixit's tag in `dwExtraInfo`.
- On an F down that would arm, the callback first checks two things, and passes the key when either is true:
  - `BUSY`: a popup or rewrite is running;
  - `guard::blocked(foreground exe)`: a terminal is in front.

  `OpenProcess` runs only here, not on every key.
- `ctrl_only` comes from `GetAsyncKeyState`.
- On `Trigger`, the callback posts `WM_APP_POPUP` to the tray window and returns at once. Work never runs inside the callback.
- `[popup] enabled = false` installs no hook.

## Flow on trigger

1. On the tray thread:
   - Take `BUSY`. If it is already taken, do nothing.
   - Record `target = GetForegroundWindow()` and the anchor rect (see Position).
   - Spawn a worker.
2. The popup holds `BUSY` from trigger to close. While `BUSY`, the hotkeys are ignored, as today, and the hook passes Ctrl+F untouched.
3. The worker:
   - Waits for the modifiers to be released. **The timeout is 3 s, for both the hotkeys and the popup**: the user holds Ctrl after the double tap. On timeout it shows the existing "release the hotkey to continue" and releases `BUSY`. The CHANGELOG mentions the longer timeout for hotkeys.
   - Saves the clipboard, sends Ctrl+C, reads the selection, then **restores the clipboard at once**. The popup keeps the text in memory.
   - No selection, or whitespace only → stops silently and releases `BUSY`.
   - Posts the selection to the tray thread, which opens the popup.
4. The popup asks Gemini for the selected tab's style on a worker thread, using the same `ask_gemini` as the hotkeys.
   - A per-popup generation counter plus the style name tags each response.
   - A response for a tab other than the visible one is cached but not shown.
5. **Replace** runs on a worker thread, never on the hook's or the tray's thread. The clipboard owner is the tray HWND.
   - The popup fades out (150 ms), then `SetForegroundWindow(target)`.
   - It waits up to 500 ms for the target to become foreground. If it doesn't, the message is "The window changed, so nothing was pasted".
   - Then the existing paste path, which saves the clipboard **at paste time**: put the text on the clipboard (excluded from history), Ctrl+V, wait 500 ms, restore the saved clipboard.
   - The text is `fit(selection, result)`.
6. **Copy** uses a new `set_text_visible` that puts the plain result on the clipboard *without* the history-exclusion format. It is a normal copy the user asked for.

Refactor `rewrite.rs` so both paths share one copy routine and one paste routine:
- `capture_selection(owner) -> Result<Option<String>, String>`, which restores the clipboard before returning;
- `paste_into(target, owner, text) -> Outcome`, which saves at paste time and restores after.

`run` keeps its current behaviour.

## Position: `src/layout.rs` (pure)

- **Anchor:**
  - The caret rect from `GetGUIThreadInfo(target thread)`, mapped to the screen with `ClientToScreen(hwndCaret)`.
  - "No caret" means `hwndCaret` is null or `rcCaret` is empty. That is the case in Chrome and Electron, and the anchor is then a 1×1 rect at the cursor position.
- `place(anchor: Rect, card: Size, work_area: Rect, gap: f32) -> (Point, AnchorEdge)`:
  - The card goes below the anchor at `gap` = 8 DIP, left-aligned with the anchor.
  - If it doesn't fit below, it goes above.
  - It is then clamped inside `work_area`, the work area of the monitor holding the anchor.
  - `AnchorEdge` (top or bottom) sets the scale origin of the appear animation.

## Card layout (DIP; multiplied by DPI/96, per-monitor DPI aware)

- Card width 420. Padding 16.
- **Row 1:** the segmented control (height 32) fills the width minus the close button (30×30) and a 12 gap.
- 12 gap.
- **Result area:** the text wraps to the inner width.
  - Height = text height, clamped to 64–280.
  - Text taller than 280 scrolls with the mouse wheel, 40 DIP per notch. The top and bottom 12 DIP fade the text out when there is more to scroll.
- 12 gap.
- **Row 3:** Copy (gray) on the left, Replace (filled) on the right. Each is height 34, horizontal padding 14, with an icon (16) and a label. The gap between them is 8.
- **Hit targets:** at least 32×32; the close button's hit area is 44×44. These are desktop values, under iOS's 44.
- The window is the card plus a 24 DIP margin on every side for the shadow. `layout(...)` is a pure function: given text sizes measured by DirectWrite, it returns every rect.

## Visual tokens (from the iOS 17/18 research; `src/style.rs`, pure)

Theme comes from `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme`, read when the popup opens.

| Token | Dark | Light |
|---|---|---|
| card.bg | #1C1C1E | #FFFFFF |
| label | #FFFFFF | #000000 |
| label.secondary | rgba(235,235,245,0.60) | rgba(60,60,67,0.60) |
| label.tertiary | rgba(235,235,245,0.30) | rgba(60,60,67,0.30) |
| fill.secondary (gray button) | rgba(120,120,128,0.32) | rgba(120,120,128,0.16) |
| fill.tertiary (track, close circle) | rgba(118,118,128,0.24) | rgba(118,118,128,0.12) |
| segment.thumb | #636366 | #FFFFFF |
| tint (Replace, focus ring) | #0091FF | #0088FF |
| error (red) | #FF4245 | #FF383C |
| border.outer (1 physical px) | rgba(255,255,255,0.12) | rgba(0,0,0,0.08) |
| stroke.innerTop (1 px, fades to 0.3× by bottom) | rgba(255,255,255,0.10) | rgba(255,255,255,0.50) |
| shadow.tight | 0 1 3 rgba(0,0,0,0.30) | 0 1 3 rgba(0,0,0,0.08) |
| shadow.wide | 0 8 24 rgba(0,0,0,0.45) | 0 8 24 rgba(0,0,0,0.12) |
| shadow.thumb | none | 0 3 8 rgba(0,0,0,0.12) + 0 3 1 rgba(0,0,0,0.04) |

- **Radii:** card 13, track 9, thumb 7, buttons 8, close button a circle.
- **Corners:** continuous ("squircle"): one cubic per corner.
  - For the top-left corner at vertex V = (x, y), the curve runs from (x, y + 1.528R) to (x + 1.528R, y).
  - Its control points are cp1 = (x, y + 0.16R) and cp2 = (x + 0.16R, y).
  - The other corners are mirrored.
  - `corner_path(rect, r) -> Vec<PathOp>` is pure.
- **Type:** Segoe UI Variable Text (Segoe UI on Win10), no tracking.
  - Result text: 15/20 Regular.
  - Segment labels: 13 Semibold for the selected segment, Regular for the others.
  - Button labels: 15 Semibold.
  - Error text: 13/18.
- **Icons:** Lucide shapes (ISC license), drawn as Direct2D geometry. Stroke 1.75 at 16 DIP, round caps and joins.
  - `x` (close, 12 inside the 30 circle, secondary label);
  - `copy`, `check`;
  - `arrow-left-right` (Replace).
  - A LICENSE notice for Lucide goes in README "Credits".
- **Shadow:** drawn as 8 concentric rounded rects per shadow layer, with alpha falling off along a Gaussian.
  - It is an approximation.
  - Stacked layers composite as 1 − Π(1 − aᵢ), and that composite at the card edge equals the spec alpha.
  - `shadow_layers(spec) -> Vec<(inset, alpha)>` is pure. No D2D effects pipeline.

## States and keyboard

| State | Filled (Replace) | Gray (Copy) / segment / close |
|---|---|---|
| Hover | tint lightened 8% | fill one step up (tertiary → secondary) |
| Pressed | tint darkened 10% | fill two steps up; label alpha 0.7 |
| Disabled | fill.tertiary, label.tertiary | label.tertiary |
| Focused | 2 px tint ring, 2 px outside the shape, following its radius | same |

- **Disabled:** Copy and Replace are disabled while loading and when the tab shows an error.
- **Keys:**
  - Tab and Shift+Tab cycle tabs, Copy, Replace, Close.
  - Left and Right move between tabs.
  - Enter = Replace.
  - Esc = close.
  - Ctrl+C = Copy.
- **Focus ring:** shown only after keyboard use, not after a mouse click.
- **Taking focus:** the popup gets keyboard focus with `AttachThreadInput` to the foreground thread, then `SetForegroundWindow`, then detach.
- **If it can't take focus:** the popup still works by mouse.
  - `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` dismisses it when the foreground changes to any window other than the popup. That covers clicking outside.
  - The hook does not dismiss while Replace runs.

## Motion (`style.rs` pure math, driven by a 16 ms timer while anything animates)

| Name | Duration | Curve | Animates |
|---|---|---|---|
| appear | 0.35 s | critically damped spring, x(t)=1−(1+ωt)e^(−ωt), ω=2π/0.35 | opacity 0→1, scale 0.94→1 from the anchor edge |
| dismiss | 0.18 s | cubic-bezier(0.4,0,1,1) | opacity 1→0, scale 1→0.97 |
| thumb slide | 0.30 s | spring, ω=2π/0.30 | thumb x and width; selected label weight swaps at the midpoint |
| press | 0.08 s | ease-out | fill to pressed |
| release | 0.25 s | spring | back to rest |
| hover | 0.12 s | ease-out | fill alpha |
| result change | 0.22 s | ease-in-out | cross-fade old text → new |
| loading shimmer | 1.3 s loop | linear | three placeholder bars at label.tertiary, with a 0.15-alpha light band sweeping left to right |
| copied | 0.30 s in; holds 1.8 s; 0.25 s out | spring in, ease out | copy icon scales 1→0.5 and fades out, check scales 0.5→1; label "Copy" → "Copied" |

- **Reduce Motion** (Windows "Animation effects" off, `SPI_GETCLIENTAREAANIMATION` false):
  - appear and dismiss fade only, with no scale;
  - the thumb jumps;
  - the shimmer becomes a static "Working…" line.
- **Reduce Transparency** (`EnableTransparency` = 0): no visual change is needed, because the card is already opaque.
- **High Contrast** (`SPI_GETHIGHCONTRAST`):
  - every color comes from `GetSysColor`: window, window text, highlight and button face;
  - no shadow;
  - a 2 px border.

## Drawing

- A layered window: `WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`, `WS_POPUP`.
- Each frame is drawn with an `ID2D1DCRenderTarget` into a 32-bit premultiplied DIB section and presented with `UpdateLayeredWindow(ULW_ALPHA)`. Fade comes from `SourceConstantAlpha`; scale is a D2D transform.
- DirectWrite handles text layout, wrapping, Vietnamese diacritics and measurement.
- **Render target:** `D2D1_RENDER_TARGET_TYPE_SOFTWARE` (no GPU readback through the DC target), with `D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE`. ClearType fringes on a premultiplied-alpha target.
- **DPI:** `main` calls `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` before creating any window. The popup scales by `GetDpiForWindow`.
- `Win32_Graphics_Direct2D`, `Direct2D_Common`, `DirectWrite`, `Dxgi_Common` and `Win32_UI_HiDpi` are added to the `windows` features. No new crate.
- Deactivation (`WM_ACTIVATE` with `WA_INACTIVE`) dismisses the popup, except while Replace is running.

## Config

```toml
[popup]
enabled = true
tabs = ["fix", "better", "casual", "professional"]
```

- `DEFAULT` and the config example in `docs/design.md` both gain this section, so `default_matches_design_doc` keeps passing.
- A missing `[popup]` means enabled, with the first 5 styles in sorted order as tabs.
- **Tab label:** the style name with its first letter upper-cased ("fix" → "Fix"). A label too wide for its segment is trimmed with an ellipsis (DirectWrite trimming).
- Errors, each naming the key:
  - `tabs` names an unknown style;
  - `tabs` is empty;
  - `tabs` has more than 5 entries (HIG: segmented controls hold at most about 5);
  - `enabled` is not a boolean.
- The popup reads `tabs` from the current config when it opens. Turning `enabled` on or off takes effect at the next config reload, which installs or removes the hook.

## Installer key guide (`installer/fixit.iss`)

The `CreateInputQueryPage` header description stays one line ("fixit sends the text you select to Google Gemini."). The **SubCaption** (fourth argument) becomes the guide:

```
To use fixit you need a free Gemini API key:
  1. Click "Open Google AI Studio" below and sign in with your Google account.
  2. Click "Create API key".
  3. Copy the key and paste it into the box below.
On the free tier, Google may use what you send and people may read it: never select passwords or confidential text.
Leave the box empty to keep the key you already have.
```

**The link** is a `TNewStaticText` on `KeyPage.Surface`:
- `Top := KeyPage.Edits[0].Top + KeyPage.Edits[0].Height + ScaleY(8)`;
- caption "Open Google AI Studio";
- `Font.Color := clHotLight`, `Font.Style := [fsUnderline]`, `Cursor := crHand`;
- `OnClick` calls `ShellExec('open', 'https://aistudio.google.com/apikey', '', '', SW_SHOWNORMAL, ewNoWait, ErrorCode)`.

**Checks:**
- The page must fit the default wizard size. Check it in the CI-built installer, and shorten the wording if it is clipped.
- Check the wording "Create API key" against the live page in the manual check.

## Docs

`docs/design.md` is updated in four places:
- the config example gets the `[popup]` section;
- "Two modes" says background mode now also installs a keyboard hook for the popup;
- "Left out on purpose" drops "Own low-level keyboard hook";
- a short "Popup" subsection is added.

The README gains:
- a **Popup** section: how to use it, the keys, the `[popup]` config, the Find-delay trade-off, and how to turn it off;
- the installer guide, mentioned under Install;
- **Credits** for Lucide (ISC);
- manual checklist items for the popup and the hook next to Chord.

The CHANGELOG gets a 0.3.0 section, and the version becomes 0.3.0.

## Testing

Unit tests, written first:
- `doubletap`:
  - Ctrl+F F triggers, and the second F's key-up is swallowed;
  - Ctrl+F then timeout gives `Replay { reinject: false }`;
  - Ctrl+F then another key gives `Replay { reinject: true }`;
  - Ctrl released after the first F gives `Replay { reinject: true }` on the Ctrl up;
  - Ctrl+F held long: the timeout replays, and the autorepeat F downs pass and never arm;
  - autorepeat inside the window (repeat delay under 300 ms) is swallowed while Armed and never triggers;
  - Shift+Ctrl+F passes;
  - F alone passes;
  - a triple tap triggers once, and the third F arms again;
  - a Timeout while Idle is a no-op.
- `layout::place`: below, flipped above, clamped right, clamped left, and an anchor on a second monitor's work area.
- `layout::layout`: rects for short and long text, the 64/280 clamp, scroll range.
- `style`:
  - spring and ease values at t = 0, d and 2d;
  - the token lookup for dark, light and High Contrast;
  - `corner_path` endpoints at 1.528R;
  - shadow layers compositing (1 − Π(1 − aᵢ)) to the spec alpha.
- `config`: the `[popup]` cases above, plus `DEFAULT` with `[popup]`.
- Popup selection logic (pure `PopupState`):
  - tab switching;
  - the cache;
  - stale-response rejection by generation;
  - Copy and Replace disabled while loading or on error;
  - the Copied timer.

`hook.rs` and `popup.rs` are Windows-only: they are compile-checked, built by CI, and covered by the README's manual checklist.

## Boundaries

- Always: the hook callback does no blocking work, passes every injected event, and passes everything in terminals.
- Ask first: any crate beyond `toml`, `windows` and `embed-resource`.
- Never: log keystrokes or selected text; keep the selection after the popup closes.

## Non-goals

Translation, editing the result, acrylic or blur, Liquid Glass, animated scrolling, touch, changing the instant hotkeys, auto-update, and a configurable trigger key.

## Success criteria

1. `cargo test` passes with the new tests.
2. The Windows check is clean.
3. PR CI on windows-latest is green and its artifact holds `fixit-setup-0.3.0.exe`.
4. On the user's PC, the manual checklist passes: popup items, hook next to Chord, and installer guide.

## Open questions

None block planning. Two need a check on the PC: whether Chord's and fixit's hooks coexist, and the "Create API key" wording on AI Studio.
