//! The Ctrl+F F popup: an iOS-style card drawn with Direct2D into a per-pixel-alpha layered window.
//! Runs on the tray thread. Values (sizes, colors, timings) come from `style` and `layout`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::time::Instant;

use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_POINT_2F, D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F,
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN,
    D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_SOLID, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_GAMMA_2_2, D2D1_LINE_JOIN_ROUND, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Brush, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1PathGeometry, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_METRICS, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat,
    IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetMonitorInfoW, GetSysColor, HBITMAP, HDC, HGDIOBJ,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, SYS_COLOR_INDEX, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW, HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId,
    IDC_ARROW, IDC_HAND, KillTimer, LoadCursorW, SetCursor, PostMessageW, RegisterClassW, SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST,
    SW_HIDE, SW_SHOW, WM_CLOSE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetForegroundWindow, SetTimer, ShowWindow,
    SystemParametersInfoW, ULW_ALPHA, UpdateLayeredWindow, WINDOW_STYLE, WM_ACTIVATE, WM_APP, WM_DESTROY,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_TIMER, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use crate::icons::{self, Stroke};
use crate::layout::{self, CardLayout, Edge, Measured, Rect};
use crate::popup_state::{PopupState, Request, TabResult};
use crate::style::{self, PathOp, Rgba, Shadow, SysColors, Theme, Tokens, ms};
use crate::tray::{BUSY, Selection, post_balloon};
use crate::{gemini, rewrite};

/// lparam is a `Box<Reply>`, posted by a request thread.
const WM_APP_REPLY: u32 = WM_APP + 10;
const FRAME_TIMER: usize = 1;
const FRAME_MS: u32 = 16;
const EVENT_SYSTEM_FOREGROUND: u32 = 3;
const WM_MOUSELEAVE: u32 = 0x02A3;
const VK_TAB: u16 = 0x09;
const VK_RETURN: u16 = 0x0D;
const VK_ESCAPE: u16 = 0x1B;
const VK_LEFT: u16 = 0x25;
const VK_RIGHT: u16 = 0x27;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_C: u16 = 0x43;
const VK_R: u16 = 0x52;
const WM_SETCURSOR: u32 = 0x0020;
const HTCLIENT: usize = 1;
const VK_SPACE: u16 = 0x20;
/// Close the popup (focus left it, Alt+F4, the × button's keyboard path).
const WM_APP_DISMISS: u32 = WM_APP + 12;

static POPUP_HWND: AtomicIsize = AtomicIsize::new(0);
static GENERATION: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static POPUP: RefCell<Option<Popup>> = const { RefCell::new(None) };
    /// True while a handler has the popup out of `POPUP` (see `with_popup`).
    static TAKEN: Cell<bool> = const { Cell::new(false) };
    /// Messages that arrived while the popup was out; posted again once it is back.
    static DEFERRED: RefCell<Vec<(u32, WPARAM, LPARAM)>> = const { RefCell::new(Vec::new()) };
}

struct Reply {
    generation: u64,
    style: String,
    result: Result<String, String>,
}

/// Anything the user can point at or tab to. Segments first, in order, then the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Target {
    Segment(usize),
    Close,
    Copy,
    Replace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dismiss {
    Close,
    Replace,
}

struct Gfx {
    factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    rt: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle,
    result_format: IDWriteTextFormat,
    segment_format: IDWriteTextFormat,
    segment_selected_format: IDWriteTextFormat,
    button_format: IDWriteTextFormat,
    error_format: IDWriteTextFormat,
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    size: (i32, i32),
}

struct Popup {
    hwnd: HWND,
    tray: HWND,
    target: HWND,
    selection: String,
    prompts: HashMap<String, String>,
    state: PopupState,
    tokens: Tokens,
    reduce_motion: bool,
    high_contrast: bool,
    scale: f32,
    anchor: Rect,
    work: Rect,
    gfx: Gfx,
    surface: Option<Surface>,
    opened: Instant,
    last_frame: Instant,
    timer_on: bool,
    dismiss: Option<(Instant, Dismiss)>,
    /// Thumb slide: x it started from, when, and the segment it goes to.
    thumb_from: f32,
    thumb_started: Option<Instant>,
    hover: Option<Target>,
    pressed: Option<Target>,
    /// Card top-left (DIP) where the user dropped it; then it no longer follows the text.
    pinned: Option<(f32, f32)>,
    /// Where the card was last drawn (DIP), and a drag in progress: cursor and card at its start.
    origin: (f32, f32),
    drag: Option<(POINT, (f32, f32))>,
    focus: Option<Target>,
    focus_visible: bool,
    /// Eased 0..1 per target: hover and press highlights.
    hover_amount: HashMap<Target, f32>,
    press_amount: HashMap<Target, f32>,
    tracking_leave: bool,
    scroll: f32,
    /// The text shown before the latest change, and when it changed, for the cross-fade.
    previous_text: Option<(TabResult, Instant)>,
    copied_started: Option<Instant>,
    foreground_hook: HWINEVENTHOOK,
    /// Rebuilt only when the shown text changes: measuring the text is the costly part.
    layout_cache: RefCell<Option<CardLayout>>,
}

/// Opens the popup for a captured selection. On failure the caller still holds `BUSY`.
pub fn open(tray: HWND, selection: Box<Selection>, tabs: Vec<String>, prompts: HashMap<String, String>) -> Result<(), String> {
    if tabs.is_empty() {
        return Err("The popup has no styles to show".into());
    }
    let (scale, work_px) = monitor_of(&selection.anchor);
    let anchor = Rect::new(
        selection.anchor.left as f32 / scale,
        selection.anchor.top as f32 / scale,
        (selection.anchor.right - selection.anchor.left) as f32 / scale,
        (selection.anchor.bottom - selection.anchor.top) as f32 / scale,
    );
    let work = Rect::new(
        work_px.left as f32 / scale,
        work_px.top as f32 / scale,
        (work_px.right - work_px.left) as f32 / scale,
        (work_px.bottom - work_px.top) as f32 / scale,
    );
    let high_contrast = high_contrast_on();
    let theme = if high_contrast { Theme::HighContrast(system_colors()) } else if light_theme() { Theme::Light } else { Theme::Dark };

    let gfx = create_gfx().map_err(|e| format!("Could not draw the popup: {e}"))?;
    let hwnd = create_window().ok_or("Could not create the popup window")?;
    POPUP_HWND.store(hwnd.0 as isize, Ordering::Release);

    let generation = GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
    let mut state = PopupState::new(tabs, generation);
    let first = state.select(0);
    let now = Instant::now();
    let mut popup = Popup {
        hwnd,
        tray,
        target: HWND(selection.target as *mut _),
        selection: selection.text,
        prompts,
        state,
        tokens: style::tokens(theme),
        reduce_motion: !client_animation_on(),
        high_contrast,
        scale,
        anchor,
        work,
        gfx,
        surface: None,
        opened: now,
        last_frame: now,
        timer_on: false,
        dismiss: None,
        thumb_from: 0.0,
        thumb_started: None,
        hover: None,
        pressed: None,
        pinned: None,
        origin: (0.0, 0.0),
        drag: None,
        focus: None,
        focus_visible: false,
        hover_amount: HashMap::new(),
        press_amount: HashMap::new(),
        tracking_leave: false,
        scroll: 0.0,
        previous_text: None,
        copied_started: None,
        foreground_hook: HWINEVENTHOOK::default(),
        layout_cache: RefCell::new(None),
    };
    if let Some(request) = first {
        popup.send(request);
    }
    popup.render();
    popup.foreground_hook =
        unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_foreground), 0, 0, 0) };
    popup.kick();
    POPUP.with_borrow_mut(|slot| *slot = Some(popup));

    // Outside the borrow: showing and focusing send messages back to this window.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    take_focus(hwnd);
    Ok(())
}

impl Popup {
    fn now_ms(&self) -> u64 {
        self.opened.elapsed().as_millis() as u64
    }

    /// Asks Gemini on a worker thread; the reply comes back as `WM_APP_REPLY`.
    fn send(&self, request: Request) {
        let Some(prompt) = self.prompts.get(&request.style).cloned() else { return };
        let text = self.selection.clone();
        let hwnd = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let result = rewrite::ask_gemini(&prompt, &text);
            let reply = Box::into_raw(Box::new(Reply { generation: request.generation, style: request.style, result }));
            if unsafe { PostMessageW(HWND(hwnd as *mut _), WM_APP_REPLY, WPARAM(0), LPARAM(reply as isize)) }.is_err() {
                drop(unsafe { Box::from_raw(reply) });
            }
        });
    }

    /// Starts the frame timer; it stops itself once nothing moves.
    fn kick(&mut self) {
        if !self.timer_on {
            self.timer_on = true;
            self.last_frame = Instant::now();
            unsafe { SetTimer(self.hwnd, FRAME_TIMER, FRAME_MS, None) };
        }
    }

    fn select(&mut self, i: usize) {
        let failed = matches!(self.state.shown(), TabResult::Failed(_));
        if self.dismiss.is_some() || i >= self.state.tabs().len() || (i == self.state.selected() && !failed) {
            return;
        }
        self.thumb_from = self.thumb_x(&self.layout());
        self.thumb_started = (!self.reduce_motion).then(Instant::now);
        let before = self.state.shown().clone();
        if let Some(request) = self.state.select(i) {
            self.send(request);
        }
        self.text_changed(before);
        self.scroll = 0.0;
        self.copied_started = None;
        self.kick();
    }

    fn text_changed(&mut self, before: TabResult) {
        self.layout_cache.replace(None);
        if &before != self.state.shown() {
            self.previous_text = Some((before, Instant::now()));
        }
    }

    fn activate(&mut self, target: Target) {
        if self.dismiss.is_some() {
            return;
        }
        match target {
            Target::Segment(i) => self.select(i),
            Target::Close => self.begin_dismiss(Dismiss::Close),
            Target::Copy => self.copy(),
            Target::Replace if self.state.can_act() => self.begin_dismiss(Dismiss::Replace),
            Target::Replace => {}
        }
    }

    fn copy(&mut self) {
        let TabResult::Done(result) = self.state.shown().clone() else { return };
        if self.dismiss.is_some() {
            return;
        }
        // The same text Replace would paste.
        let text = gemini::fit(&self.selection, &result);
        match rewrite::set_text_visible(self.hwnd, &text) {
            Ok(()) => {
                let now = self.now_ms();
                self.state.copied(now);
                self.copied_started = Some(Instant::now());
            }
            Err(e) => post_balloon(self.tray, e),
        }
        self.kick();
    }

    fn begin_dismiss(&mut self, how: Dismiss) {
        if self.dismiss.is_none() {
            self.dismiss = Some((Instant::now(), how));
            self.kick();
        }
    }

    fn layout(&self) -> CardLayout {
        if let Some(cached) = self.layout_cache.borrow().as_ref() {
            return cached.clone();
        }
        let l = layout::layout(self.state.tabs().len(), self.measure());
        self.layout_cache.replace(Some(l.clone()));
        l
    }

    fn measure(&self) -> Measured {
        let inner = layout::CARD_WIDTH - 2.0 * layout::PADDING;
        let text_h = match self.state.shown() {
            TabResult::Done(text) => text_size(&self.gfx, text, &self.gfx.result_format, inner).1,
            TabResult::Failed(message) => text_size(&self.gfx, message, &self.gfx.error_format, inner).1,
            TabResult::Loading => layout::RESULT_MIN,
        };
        let label_w = |s: &str| text_size(&self.gfx, s, &self.gfx.button_format, f32::MAX).0;
        Measured {
            result_text_h: text_h,
            copy_label_w: label_w("Copy").max(label_w("Copied")),
            replace_label_w: label_w("Replace"),
        }
    }

    /// Thumb x within the card: the slide's spring position, or the selected segment's.
    fn thumb_x(&self, l: &CardLayout) -> f32 {
        let to = l.segments[self.state.selected()].x;
        match self.thumb_started {
            Some(start) => {
                let t = start.elapsed().as_secs_f32() * 1000.0;
                if t >= ms::THUMB {
                    to
                } else {
                    self.thumb_from + (to - self.thumb_from) * style::spring(t, ms::THUMB)
                }
            }
            None => to,
        }
    }

    /// Draws one frame and presents it. Returns true while something still moves.
    fn render(&mut self) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32() * 1000.0;
        self.last_frame = now;
        self.ease_highlights(dt);

        let l = self.layout();
        let card = (l.card.w, l.card.h);
        let (placed_x, placed_y, edge) = layout::place(self.anchor, card, self.work, layout::ANCHOR_GAP);
        let (cx, cy) = self.pinned.unwrap_or((placed_x, placed_y));
        self.origin = (cx, cy);
        let m = layout::SHADOW_MARGIN;
        let size_px = (((card.0 + 2.0 * m) * self.scale).ceil() as i32, ((card.1 + 2.0 * m) * self.scale).ceil() as i32);
        if self.ensure_surface(size_px).is_err() {
            // Without a surface no frame can show, so a dismiss would never end: end it now.
            let how = match self.dismiss {
                Some((_, how)) => how,
                None => {
                    post_balloon(self.tray, "Could not draw the popup".into());
                    Dismiss::Close
                }
            };
            self.finish(how);
            return false;
        }

        // Appear and dismiss: opacity through the layered window, scale through the transform.
        let since_open = self.opened.elapsed().as_secs_f32() * 1000.0;
        let appear = if since_open >= ms::APPEAR { 1.0 } else { style::spring(since_open, ms::APPEAR) };
        let mut opacity = appear.min(1.0);
        let mut zoom = if self.reduce_motion { 1.0 } else { 0.94 + 0.06 * appear };
        let mut finished = None;
        if let Some((start, how)) = self.dismiss {
            let duration = if how == Dismiss::Replace { ms::REPLACE_FADE } else { ms::DISMISS };
            let t = start.elapsed().as_secs_f32() * 1000.0 / duration;
            let q = style::bezier(t.min(1.0), 0.4, 0.0, 1.0, 1.0);
            opacity *= 1.0 - q;
            if !self.reduce_motion {
                zoom *= 1.0 - 0.03 * q;
            }
            if t >= 1.0 {
                finished = Some(how);
            }
        }
        let origin_y = if edge == Edge::Top { 0.0 } else { card.1 };
        let origin_x = card.0 / 2.0;
        let s = self.scale;
        let transform = Matrix3x2 {
            M11: zoom * s,
            M12: 0.0,
            M21: 0.0,
            M22: zoom * s,
            M31: ((1.0 - zoom) * origin_x + m) * s,
            M32: ((1.0 - zoom) * origin_y + m) * s,
        };

        let moving = self.draw(&l, &transform);
        let window = POINT { x: ((cx - m) * s).round() as i32, y: ((cy - m) * s).round() as i32 };
        self.present(window, size_px, opacity);

        if let Some(how) = finished {
            self.finish(how);
            return false;
        }
        let appearing = since_open < ms::APPEAR;
        moving || appearing || self.dismiss.is_some()
    }

    fn ease_highlights(&mut self, dt: f32) {
        let ease = |amounts: &mut HashMap<Target, f32>, on: Option<Target>, tau: f32| {
            let k = 1.0 - (-dt / tau).exp();
            for target in all_targets(self.state.tabs().len()) {
                let goal = if on == Some(target) { 1.0 } else { 0.0 };
                let value = amounts.entry(target).or_insert(0.0);
                *value += (goal - *value) * k;
                if (goal - *value).abs() < 0.01 {
                    *value = goal;
                }
            }
        };
        let hovered = self.hover;
        let pressed = self.pressed.filter(|p| Some(*p) == self.hover);
        let (hover_tau, press_tau) = (ms::HOVER / 3.0, ms::PRESS / 3.0);
        let mut hover_amount = std::mem::take(&mut self.hover_amount);
        let mut press_amount = std::mem::take(&mut self.press_amount);
        ease(&mut hover_amount, hovered, hover_tau);
        ease(&mut press_amount, pressed, if pressed.is_some() { press_tau } else { ms::RELEASE / 3.0 });
        self.hover_amount = hover_amount;
        self.press_amount = press_amount;
    }

    fn highlights_settled(&self) -> bool {
        all_targets(self.state.tabs().len()).all(|t| {
            let h = self.hover_amount.get(&t).copied().unwrap_or(0.0);
            let p = self.press_amount.get(&t).copied().unwrap_or(0.0);
            (h == 0.0 || h == 1.0) && (p == 0.0 || p == 1.0)
        })
    }

    /// All drawing for one frame, in card coordinates. Returns true while an animation runs.
    fn draw(&self, l: &CardLayout, transform: &Matrix3x2) -> bool {
        let g = &self.gfx;
        let t = &self.tokens;
        let mut moving = !self.highlights_settled();
        unsafe {
            g.rt.BeginDraw();
            g.rt.Clear(Some(&color(Rgba(0.0, 0.0, 0.0, 0.0))));
            g.rt.SetTransform(transform);
            g.rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }

        for shadow in &t.card_shadows {
            self.fill_shadow(&l.card, style::CARD_RADIUS, shadow);
        }
        self.fill_path(&style::corner_path(0.0, 0.0, l.card.w, l.card.h, style::CARD_RADIUS), t.card_bg);
        let hairline = if self.high_contrast { t.border_width } else { 1.0 / self.scale };
        let half = hairline / 2.0;
        self.stroke_path(
            &style::corner_path(half, half, l.card.w - hairline, l.card.h - hairline, style::CARD_RADIUS - half),
            t.border_outer,
            hairline,
        );
        if let Some(inner) = t.stroke_inner_top {
            let inset = hairline + half;
            let path = style::corner_path(inset, inset, l.card.w - 2.0 * inset, l.card.h - 2.0 * inset, style::CARD_RADIUS - inset);
            if let Ok(brush) = self.vertical_gradient(0.0, l.card.h, inner, Rgba(inner.0, inner.1, inner.2, inner.3 * 0.3)) {
                if let Some(geometry) = self.geometry(&path, true) {
                    unsafe { g.rt.DrawGeometry(&geometry, &brush, hairline, None) };
                }
            }
        }

        moving |= self.draw_segments(l);
        self.draw_close(l);
        moving |= self.draw_result(l);
        moving |= self.draw_buttons(l);
        self.draw_focus_ring(l);

        unsafe {
            let _ = g.rt.EndDraw(None, None);
        }
        moving
    }

    fn draw_segments(&self, l: &CardLayout) -> bool {
        let t = &self.tokens;
        self.fill_round(&l.track, style::TRACK_RADIUS, t.fill_tertiary);
        let selected = self.state.selected();
        let thumb_x = self.thumb_x(l);
        let segment = l.segments[selected];
        let thumb = Rect::new(thumb_x + 2.0, segment.y + 2.0, segment.w - 4.0, segment.h - 4.0);

        // Hover on an unselected segment: a faint fill, one step up.
        for (i, s) in l.segments.iter().enumerate() {
            let amount = self.hover_amount.get(&Target::Segment(i)).copied().unwrap_or(0.0);
            if i != selected && amount > 0.0 {
                let inner = Rect::new(s.x + 2.0, s.y + 2.0, s.w - 4.0, s.h - 4.0);
                self.fill_round(&inner, style::THUMB_RADIUS, scale_alpha(t.fill_tertiary, amount));
            }
        }
        for shadow in &t.thumb_shadows {
            self.fill_shadow(&thumb, style::THUMB_RADIUS, shadow);
        }
        self.fill_round(&thumb, style::THUMB_RADIUS, t.thumb);

        // Hairline separators between two unselected segments, hidden next to the thumb.
        for i in 1..l.segments.len() {
            if i != selected && i != selected + 1 {
                let x = l.segments[i].x;
                let y = l.track.y + l.track.h / 2.0;
                self.line((x, y - 8.0), (x, y + 8.0), scale_alpha(t.label_tertiary, 0.6), 1.0 / self.scale);
            }
        }
        for (i, s) in l.segments.iter().enumerate() {
            let format = if i == selected { &self.gfx.segment_selected_format } else { &self.gfx.segment_format };
            let label = PopupState::label(&self.state.tabs()[i]);
            let color = if self.high_contrast && i == selected { t.on_tint } else { t.label };
            self.text_in(&label, format, s, color);
        }
        self.thumb_started.is_some_and(|start| start.elapsed().as_secs_f32() * 1000.0 < ms::THUMB)
    }

    fn draw_close(&self, l: &CardLayout) {
        let t = &self.tokens;
        let hover = self.hover_amount.get(&Target::Close).copied().unwrap_or(0.0);
        let press = self.press_amount.get(&Target::Close).copied().unwrap_or(0.0);
        let fill = lerp_color(t.fill_tertiary, t.fill_secondary, hover.max(press));
        let center = (l.close.x + l.close.w / 2.0, l.close.y + l.close.h / 2.0);
        self.fill_circle(center, l.close.w / 2.0, fill);
        self.icon(icons::CLOSE, (center.0 - 6.0, center.1 - 6.0), 12.0, t.label_secondary, 1.0);
    }

    /// Result text, error, or the loading placeholder. Returns true while animating.
    fn draw_result(&self, l: &CardLayout) -> bool {
        let g = &self.gfx;
        let r = l.result;
        unsafe { g.rt.PushAxisAlignedClip(&rect_f(&r), D2D1_ANTIALIAS_MODE_ALIASED) };
        let mut moving = false;

        let fade = self.previous_text.as_ref().map(|(before, at)| (before, at.elapsed().as_secs_f32() * 1000.0 / ms::CROSSFADE));
        let new_alpha = match fade {
            Some((before, t)) if t < 1.0 => {
                moving = true;
                let e = style::bezier(t, 0.42, 0.0, 0.58, 1.0);
                moving |= self.draw_tab_result(before, &r, 1.0 - e);
                e
            }
            _ => 1.0,
        };
        moving |= self.draw_tab_result(self.state.shown(), &r, new_alpha);

        // Edge fades hint that more text is above or below.
        let bg = self.tokens.card_bg;
        let clear = Rgba(bg.0, bg.1, bg.2, 0.0);
        if self.scroll > 0.0 {
            if let Ok(brush) = self.vertical_gradient(r.y, r.y + layout::SCROLL_FADE, bg, clear) {
                unsafe { g.rt.FillRectangle(&rect_f(&Rect::new(r.x, r.y, r.w, layout::SCROLL_FADE)), &brush) };
            }
        }
        if self.scroll < l.scroll_max {
            let top = r.y + r.h - layout::SCROLL_FADE;
            if let Ok(brush) = self.vertical_gradient(top, r.y + r.h, clear, bg) {
                unsafe { g.rt.FillRectangle(&rect_f(&Rect::new(r.x, top, r.w, layout::SCROLL_FADE)), &brush) };
            }
        }
        unsafe { g.rt.PopAxisAlignedClip() };
        moving
    }

    fn draw_tab_result(&self, shown: &TabResult, r: &Rect, alpha: f32) -> bool {
        let t = &self.tokens;
        match shown {
            TabResult::Done(text) => {
                self.text_at(text, &self.gfx.result_format, (r.x, r.y - self.scroll), r.w, scale_alpha(t.label, alpha));
                false
            }
            TabResult::Failed(message) => {
                self.text_at(message, &self.gfx.error_format, (r.x, r.y - self.scroll), r.w, scale_alpha(t.error, alpha));
                false
            }
            TabResult::Loading if self.reduce_motion => {
                self.text_at("Working…", &self.gfx.result_format, (r.x, r.y), r.w, scale_alpha(t.label_tertiary, alpha));
                false
            }
            TabResult::Loading => {
                self.draw_shimmer(r, alpha);
                true
            }
        }
    }

    /// Three placeholder bars with a light band sweeping across them.
    fn draw_shimmer(&self, r: &Rect, alpha: f32) {
        let t = &self.tokens;
        let bars = [(0.0, 1.0), (20.0, 0.92), (40.0, 0.6)];
        for (dy, width) in bars {
            let bar = Rect::new(r.x, r.y + 4.0 + dy, r.w * width, 12.0);
            self.fill_round(&bar, 6.0, scale_alpha(t.label_tertiary, alpha * 0.6));
        }
        let phase = (self.opened.elapsed().as_secs_f32() * 1000.0 % ms::SHIMMER) / ms::SHIMMER;
        let band_w = 120.0;
        let x = r.x - band_w + (r.w + band_w) * phase;
        let edge = Rgba(1.0, 1.0, 1.0, 0.0);
        let peak = Rgba(1.0, 1.0, 1.0, 0.15 * alpha);
        if let Ok(brush) = self.horizontal_gradient(x, x + band_w, edge, peak) {
            for (dy, width) in bars {
                let bar = Rect::new(r.x, r.y + 4.0 + dy, r.w * width, 12.0);
                self.fill_round_with(&bar, 6.0, &brush);
            }
        }
    }

    fn draw_buttons(&self, l: &CardLayout) -> bool {
        let t = &self.tokens;
        let enabled = self.state.can_act();
        let now = self.now_ms();

        // Copy: gray. Its icon morphs copy → check while "Copied" shows.
        let hover = self.hover_amount.get(&Target::Copy).copied().unwrap_or(0.0);
        let press = self.press_amount.get(&Target::Copy).copied().unwrap_or(0.0);
        let fill = if enabled { lerp_color(t.fill_tertiary, t.fill_secondary, 0.5 + 0.5 * hover.max(press)) } else { t.fill_tertiary };
        self.fill_round(&l.copy, style::BUTTON_RADIUS, fill);
        let label_color = if enabled { scale_alpha(t.label, 1.0 - 0.3 * press) } else { t.label_tertiary };
        let copied = self.state.is_copied(now);
        let (morph, moving) = self.copied_progress();
        let icon_at = (l.copy.x + layout::BUTTON_PADDING, l.copy.y + (l.copy.h - layout::ICON_SIZE) / 2.0);
        if morph < 1.0 {
            self.icon(icons::COPY, icon_at, layout::ICON_SIZE, scale_alpha(label_color, 1.0 - morph), 1.0 - 0.5 * morph);
        }
        if morph > 0.0 {
            self.icon(icons::CHECK, icon_at, layout::ICON_SIZE, scale_alpha(label_color, morph), 0.5 + 0.5 * morph);
        }
        let label_x = icon_at.0 + layout::ICON_SIZE + layout::ICON_GAP;
        let label_rect = Rect::new(label_x, l.copy.y, l.copy.x + l.copy.w - label_x, l.copy.h);
        self.text_left(if copied { "Copied" } else { "Copy" }, &label_rect, label_color);

        // Replace: filled with the tint.
        let hover = self.hover_amount.get(&Target::Replace).copied().unwrap_or(0.0);
        let press = self.press_amount.get(&Target::Replace).copied().unwrap_or(0.0);
        let (fill, label) = if enabled {
            let lit = lerp_color(t.tint, Rgba(1.0, 1.0, 1.0, t.tint.3), 0.08 * hover);
            (lerp_color(lit, Rgba(0.0, 0.0, 0.0, t.tint.3), 0.10 * press), t.on_tint)
        } else {
            (t.fill_tertiary, t.label_tertiary)
        };
        self.fill_round(&l.replace, style::BUTTON_RADIUS, fill);
        let icon_at = (l.replace.x + layout::BUTTON_PADDING, l.replace.y + (l.replace.h - layout::ICON_SIZE) / 2.0);
        self.icon(icons::REPLACE, icon_at, layout::ICON_SIZE, label, 1.0);
        let label_x = icon_at.0 + layout::ICON_SIZE + layout::ICON_GAP;
        self.text_left("Replace", &Rect::new(label_x, l.replace.y, l.replace.x + l.replace.w - label_x, l.replace.h), label);

        moving || copied
    }

    /// 0 = copy icon, 1 = check icon. Spring in, hold, ease out.
    fn copied_progress(&self) -> (f32, bool) {
        let Some(start) = self.copied_started else { return (0.0, false) };
        let t = start.elapsed().as_secs_f32() * 1000.0;
        let hold_end = ms::COPIED_IN + ms::COPIED_HOLD;
        if t < ms::COPIED_IN {
            (if self.reduce_motion { 1.0 } else { style::spring(t, ms::COPIED_IN).min(1.0) }, true)
        } else if t < hold_end {
            (1.0, true)
        } else if t < hold_end + ms::COPIED_OUT {
            (1.0 - style::bezier((t - hold_end) / ms::COPIED_OUT, 0.0, 0.0, 0.58, 1.0), true)
        } else {
            (0.0, false)
        }
    }

    fn draw_focus_ring(&self, l: &CardLayout) {
        if !self.focus_visible {
            return;
        }
        let Some(target) = self.focus else { return };
        let (rect, radius) = match target {
            Target::Segment(i) => (l.segments[i], style::THUMB_RADIUS),
            Target::Close => (l.close, l.close.w / 2.0),
            Target::Copy => (l.copy, style::BUTTON_RADIUS),
            Target::Replace => (l.replace, style::BUTTON_RADIUS),
        };
        let ring = Rect::new(rect.x - 3.0, rect.y - 3.0, rect.w + 6.0, rect.h + 6.0);
        let rounded = D2D1_ROUNDED_RECT { rect: rect_f(&ring), radiusX: radius + 3.0, radiusY: radius + 3.0 };
        unsafe {
            self.gfx.brush.SetColor(&color(self.tokens.tint));
            self.gfx.rt.DrawRoundedRectangle(&rounded, &self.gfx.brush, 2.0, None);
        }
    }

    // ---- drawing primitives ----

    fn geometry(&self, ops: &[PathOp], closed: bool) -> Option<ID2D1PathGeometry> {
        unsafe {
            let geometry = self.gfx.factory.CreatePathGeometry().ok()?;
            let sink = geometry.Open().ok()?;
            let mut open = false;
            for op in ops {
                match *op {
                    PathOp::Move(x, y) => {
                        if open {
                            sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
                        }
                        sink.BeginFigure(D2D_POINT_2F { x, y }, if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                        open = true;
                    }
                    PathOp::Line(x, y) => sink.AddLine(D2D_POINT_2F { x, y }),
                    PathOp::Cubic(x1, y1, x2, y2, x, y) => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: D2D_POINT_2F { x: x1, y: y1 },
                        point2: D2D_POINT_2F { x: x2, y: y2 },
                        point3: D2D_POINT_2F { x, y },
                    }),
                }
            }
            if open {
                sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            }
            sink.Close().ok()?;
            Some(geometry)
        }
    }

    fn fill_path(&self, ops: &[PathOp], c: Rgba) {
        if let Some(geometry) = self.geometry(ops, true) {
            unsafe {
                self.gfx.brush.SetColor(&color(c));
                self.gfx.rt.FillGeometry(&geometry, &self.gfx.brush, None::<&ID2D1Brush>);
            }
        }
    }

    fn stroke_path(&self, ops: &[PathOp], c: Rgba, width: f32) {
        if let Some(geometry) = self.geometry(ops, true) {
            unsafe {
                self.gfx.brush.SetColor(&color(c));
                self.gfx.rt.DrawGeometry(&geometry, &self.gfx.brush, width, None);
            }
        }
    }

    /// A soft shadow under `r`: nested continuous-corner layers, offset down by `dy`.
    fn fill_shadow(&self, r: &Rect, radius: f32, shadow: &Shadow) {
        for (outset, alpha) in style::shadow_layers(shadow.blur, shadow.alpha, 8) {
            let path = style::corner_path(r.x - outset, r.y - outset + shadow.dy, r.w + 2.0 * outset, r.h + 2.0 * outset, radius + outset);
            self.fill_path(&path, Rgba(0.0, 0.0, 0.0, alpha));
        }
    }

    fn fill_round(&self, r: &Rect, radius: f32, c: Rgba) {
        unsafe { self.gfx.brush.SetColor(&color(c)) };
        self.fill_round_with(r, radius, &self.gfx.brush);
    }

    fn fill_round_with<B: windows::core::Param<ID2D1Brush> + Copy>(&self, r: &Rect, radius: f32, brush: B) {
        let rounded = D2D1_ROUNDED_RECT { rect: rect_f(r), radiusX: radius, radiusY: radius };
        unsafe { self.gfx.rt.FillRoundedRectangle(&rounded, brush) };
    }

    fn fill_circle(&self, center: (f32, f32), radius: f32, c: Rgba) {
        let ellipse = D2D1_ELLIPSE { point: D2D_POINT_2F { x: center.0, y: center.1 }, radiusX: radius, radiusY: radius };
        unsafe {
            self.gfx.brush.SetColor(&color(c));
            self.gfx.rt.FillEllipse(&ellipse, &self.gfx.brush);
        }
    }

    fn line(&self, from: (f32, f32), to: (f32, f32), c: Rgba, width: f32) {
        unsafe {
            self.gfx.brush.SetColor(&color(c));
            self.gfx.rt.DrawLine(D2D_POINT_2F { x: from.0, y: from.1 }, D2D_POINT_2F { x: to.0, y: to.1 }, &self.gfx.brush, width, None);
        }
    }

    /// A Lucide icon at `at`, `size` DIP square, scaled around its centre by `zoom`.
    fn icon(&self, strokes: &[Stroke], at: (f32, f32), size: f32, c: Rgba, zoom: f32) {
        let k = size / icons::GRID * zoom;
        let offset = (size - size * zoom) / 2.0;
        let (ox, oy) = (at.0 + offset, at.1 + offset);
        let point = |x: f32, y: f32| (ox + x * k, oy + y * k);
        let width = 1.75 * zoom;
        unsafe { self.gfx.brush.SetColor(&color(c)) };
        for stroke in strokes {
            let ops: Vec<PathOp> = match stroke {
                Stroke::Poly(points) => points
                    .iter()
                    .enumerate()
                    .map(|(i, &(x, y))| {
                        let (px, py) = point(x, y);
                        if i == 0 { PathOp::Move(px, py) } else { PathOp::Line(px, py) }
                    })
                    .collect(),
                Stroke::Path(path) => path
                    .iter()
                    .map(|op| match *op {
                        PathOp::Move(x, y) => {
                            let (px, py) = point(x, y);
                            PathOp::Move(px, py)
                        }
                        PathOp::Line(x, y) => {
                            let (px, py) = point(x, y);
                            PathOp::Line(px, py)
                        }
                        PathOp::Cubic(x1, y1, x2, y2, x, y) => {
                            let (a, b) = point(x1, y1);
                            let (c1, d) = point(x2, y2);
                            let (e, f) = point(x, y);
                            PathOp::Cubic(a, b, c1, d, e, f)
                        }
                    })
                    .collect(),
                Stroke::RoundRect(x, y, w, h, r) => {
                    let (px, py) = point(*x, *y);
                    let rounded = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F { left: px, top: py, right: px + w * k, bottom: py + h * k },
                        radiusX: r * k,
                        radiusY: r * k,
                    };
                    unsafe { self.gfx.rt.DrawRoundedRectangle(&rounded, &self.gfx.brush, width, &self.gfx.round) };
                    continue;
                }
            };
            if let Some(geometry) = self.geometry(&ops, false) {
                unsafe { self.gfx.rt.DrawGeometry(&geometry, &self.gfx.brush, width, &self.gfx.round) };
            }
        }
    }

    fn text_layout(&self, text: &str, format: &IDWriteTextFormat, width: f32, height: f32) -> Option<IDWriteTextLayout> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe { self.gfx.dwrite.CreateTextLayout(&wide, format, width, height).ok() }
    }

    fn text_at(&self, text: &str, format: &IDWriteTextFormat, at: (f32, f32), width: f32, c: Rgba) {
        if let Some(layout) = self.text_layout(text, format, width, f32::MAX) {
            unsafe {
                self.gfx.brush.SetColor(&color(c));
                self.gfx.rt.DrawTextLayout(D2D_POINT_2F { x: at.0, y: at.1 }, &layout, &self.gfx.brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
        }
    }

    /// Centered in `r` both ways, trimmed with an ellipsis when too wide.
    fn text_in(&self, text: &str, format: &IDWriteTextFormat, r: &Rect, c: Rgba) {
        let inner = Rect::new(r.x + 6.0, r.y, r.w - 12.0, r.h);
        if let Some(layout) = self.text_layout(text, format, inner.w, inner.h) {
            unsafe {
                self.gfx.brush.SetColor(&color(c));
                self.gfx.rt.DrawTextLayout(D2D_POINT_2F { x: inner.x, y: inner.y }, &layout, &self.gfx.brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
        }
    }

    /// Left-aligned, vertically centered in `r`.
    fn text_left(&self, text: &str, r: &Rect, c: Rgba) {
        let (_, h) = text_size(&self.gfx, text, &self.gfx.button_format, f32::MAX);
        self.text_at(text, &self.gfx.button_format, (r.x, r.y + (r.h - h) / 2.0), r.w, c);
    }

    fn vertical_gradient(&self, y0: f32, y1: f32, from: Rgba, to: Rgba) -> windows::core::Result<windows::Win32::Graphics::Direct2D::ID2D1LinearGradientBrush> {
        self.gradient((0.0, y0), (0.0, y1), from, to)
    }

    fn horizontal_gradient(&self, x0: f32, x1: f32, edge: Rgba, peak: Rgba) -> windows::core::Result<windows::Win32::Graphics::Direct2D::ID2D1LinearGradientBrush> {
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: color(edge) },
            D2D1_GRADIENT_STOP { position: 0.5, color: color(peak) },
            D2D1_GRADIENT_STOP { position: 1.0, color: color(edge) },
        ];
        unsafe {
            let collection = self.gfx.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            self.gfx.rt.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { x: x0, y: 0.0 }, endPoint: D2D_POINT_2F { x: x1, y: 0.0 } },
                None,
                &collection,
            )
        }
    }

    fn gradient(&self, a: (f32, f32), b: (f32, f32), from: Rgba, to: Rgba) -> windows::core::Result<windows::Win32::Graphics::Direct2D::ID2D1LinearGradientBrush> {
        let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: color(from) }, D2D1_GRADIENT_STOP { position: 1.0, color: color(to) }];
        unsafe {
            let collection = self.gfx.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            self.gfx.rt.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { x: a.0, y: a.1 }, endPoint: D2D_POINT_2F { x: b.0, y: b.1 } },
                None,
                &collection,
            )
        }
    }

    // ---- window surface ----

    fn ensure_surface(&mut self, size: (i32, i32)) -> Result<(), ()> {
        if self.surface.as_ref().is_some_and(|s| s.size == size) {
            return Ok(());
        }
        self.drop_surface();
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size.0,
                    biHeight: -size.1,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return Err(());
            };
            let previous = SelectObject(dc, bitmap);
            let area = RECT { left: 0, top: 0, right: size.0, bottom: size.1 };
            if self.gfx.rt.BindDC(dc, &area).is_err() {
                SelectObject(dc, previous);
                let _ = DeleteObject(bitmap);
                let _ = DeleteDC(dc);
                return Err(());
            }
            self.surface = Some(Surface { dc, bitmap, previous, size });
        }
        Ok(())
    }

    fn drop_surface(&mut self) {
        if let Some(s) = self.surface.take() {
            unsafe {
                SelectObject(s.dc, s.previous);
                let _ = DeleteObject(s.bitmap);
                let _ = DeleteDC(s.dc);
            }
        }
    }

    fn present(&self, at: POINT, size: (i32, i32), opacity: f32) {
        let Some(surface) = &self.surface else { return };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let source = POINT { x: 0, y: 0 };
        let extent = SIZE { cx: size.0, cy: size.1 };
        unsafe {
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&at), Some(&extent), surface.dc, Some(&source), COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }

    /// The dismiss animation ended: close, or hand the text to Replace.
    fn finish(&mut self, how: Dismiss) {
        unsafe {
            // fixit still owns the foreground here, so Windows lets it hand focus back; a worker
            // asking after the popup is hidden may be refused.
            if how == Dismiss::Replace {
                let _ = SetForegroundWindow(self.target);
            }
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        match (how, self.state.shown().clone()) {
            (Dismiss::Replace, TabResult::Done(result)) => {
                let text = gemini::fit(&self.selection, &result);
                let (target, tray) = (self.target.0 as isize, self.tray.0 as isize);
                std::thread::spawn(move || {
                    let tray = HWND(tray as *mut _);
                    if let rewrite::Outcome::Failed(message) = rewrite::paste_into(HWND(target as *mut _), tray, &text) {
                        post_balloon(tray, message);
                    }
                    BUSY.store(false, Ordering::Release);
                });
            }
            _ => BUSY.store(false, Ordering::Release),
        }
        let hwnd = self.hwnd;
        // Destroying sends WM_DESTROY back to this window: queue it instead of nesting.
        unsafe {
            let _ = PostMessageW(hwnd, WM_APP_CLOSE, WPARAM(0), LPARAM(0));
        }
    }

    fn cleanup(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, FRAME_TIMER);
            if !self.foreground_hook.is_invalid() {
                let _ = UnhookWinEvent(self.foreground_hook);
            }
        }
        self.drop_surface();
    }

    fn hit(&self, x: f32, y: f32) -> Option<Target> {
        let l = self.layout();
        if let Some(i) = l.segments.iter().position(|s| s.contains(x, y)) {
            return Some(Target::Segment(i));
        }
        let (cx, cy) = (l.close.x + l.close.w / 2.0, l.close.y + l.close.h / 2.0);
        let half = layout::CLOSE_HIT / 2.0;
        if (x - cx).abs() <= half && (y - cy).abs() <= half {
            return Some(Target::Close);
        }
        if l.copy.contains(x, y) {
            return Some(Target::Copy);
        }
        l.replace.contains(x, y).then_some(Target::Replace)
    }

    /// Client pixels → card DIP (ignores the appear zoom, which lasts a third of a second).
    /// A pointing hand over anything that reacts to a click; disabled Copy/Replace keep the arrow.
    fn points_at_control(&self) -> bool {
        let mut cursor = POINT::default();
        let _ = unsafe { GetCursorPos(&mut cursor) };
        let x = cursor.x as f32 / self.scale - self.origin.0;
        let y = cursor.y as f32 / self.scale - self.origin.1;
        match self.hit(x, y) {
            Some(Target::Copy | Target::Replace) => self.state.can_act(),
            Some(_) => true,
            None => false,
        }
    }

    fn drag_to(&mut self) {
        let Some((start, card_at_start)) = self.drag else { return };
        let mut cursor = POINT::default();
        let _ = unsafe { GetCursorPos(&mut cursor) };
        let dx = (cursor.x - start.x) as f32 / self.scale;
        let dy = (cursor.y - start.y) as f32 / self.scale;
        self.pinned = Some((card_at_start.0 + dx, card_at_start.1 + dy));
        self.render();
    }

    fn to_card(&self, lparam: LPARAM) -> (f32, f32) {
        let x = (lparam.0 & 0xFFFF) as i16 as f32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
        (x / self.scale - layout::SHADOW_MARGIN, y / self.scale - layout::SHADOW_MARGIN)
    }

    fn on_key(&mut self, vk: u16) {
        if self.dismiss.is_some() {
            return;
        }
        let tabs = self.state.tabs().len();
        let order: Vec<Target> = all_targets(tabs).collect();
        let shift = unsafe { GetKeyState(VK_SHIFT) } < 0;
        let ctrl = unsafe { GetKeyState(VK_CONTROL) } < 0;
        match vk {
            VK_ESCAPE => self.begin_dismiss(Dismiss::Close),
            VK_SPACE => {
                if let Some(target) = self.focus.filter(|_| self.focus_visible) {
                    self.activate(target);
                }
            }
            VK_RETURN => match self.focus.filter(|_| self.focus_visible) {
                Some(target @ (Target::Close | Target::Copy)) => self.activate(target),
                _ => self.activate(Target::Replace),
            },
            VK_C if ctrl => self.copy(),
            VK_R if ctrl => self.activate(Target::Replace),
            VK_TAB => {
                self.focus_visible = true;
                let at = self.focus.and_then(|f| order.iter().position(|t| *t == f));
                let next = match (at, shift) {
                    (None, false) => 0,
                    (None, true) => order.len() - 1,
                    (Some(i), false) => (i + 1) % order.len(),
                    (Some(i), true) => (i + order.len() - 1) % order.len(),
                };
                self.focus = Some(order[next]);
            }
            VK_LEFT | VK_RIGHT => {
                self.focus_visible = true;
                let selected = self.state.selected();
                let next = if vk == VK_LEFT { selected.saturating_sub(1) } else { (selected + 1).min(tabs - 1) };
                self.focus = Some(Target::Segment(next));
                self.select(next);
            }
            _ => return,
        }
        self.kick();
    }
}

const WM_APP_CLOSE: u32 = WM_APP + 11;

fn all_targets(tabs: usize) -> impl Iterator<Item = Target> {
    (0..tabs).map(Target::Segment).chain([Target::Copy, Target::Replace, Target::Close])
}

fn create_gfx() -> windows::core::Result<Gfx> {
    unsafe {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let rt = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        })?;
        let brush = rt.CreateSolidColorBrush(&color(Rgba(0.0, 0.0, 0.0, 1.0)), None)?;
        let round = factory.CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                dashStyle: D2D1_DASH_STYLE_SOLID,
                dashOffset: 0.0,
            },
            None,
        )?;
        let family = font_family(&dwrite);
        let format = |weight: DWRITE_FONT_WEIGHT, size: f32| {
            dwrite.CreateTextFormat(PCWSTR(family.as_ptr()), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"))
        };
        let result_format = format(DWRITE_FONT_WEIGHT_REGULAR, 15.0)?;
        let error_format = format(DWRITE_FONT_WEIGHT_REGULAR, 13.0)?;
        let button_format = format(DWRITE_FONT_WEIGHT_SEMI_BOLD, 15.0)?;
        button_format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let segment_format = format(DWRITE_FONT_WEIGHT_REGULAR, 13.0)?;
        let segment_selected_format = format(DWRITE_FONT_WEIGHT_SEMI_BOLD, 13.0)?;
        for f in [&segment_format, &segment_selected_format] {
            f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let ellipsis = dwrite.CreateEllipsisTrimmingSign(f)?;
            f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &ellipsis)?;
        }
        Ok(Gfx { factory, dwrite, rt, brush, round, result_format, segment_format, segment_selected_format, button_format, error_format })
    }
}

/// Segoe UI Variable Text on Windows 11, else Segoe UI (Windows 10). NUL-terminated.
fn font_family(dwrite: &IDWriteFactory) -> Vec<u16> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let preferred = wide("Segoe UI Variable Text");
    unsafe {
        let mut collection: Option<IDWriteFontCollection> = None;
        if dwrite.GetSystemFontCollection(&mut collection, false).is_ok() {
            if let Some(collection) = collection {
                let (mut index, mut exists) = (0u32, BOOL(0));
                if collection.FindFamilyName(PCWSTR(preferred.as_ptr()), &mut index, &mut exists).is_ok() && exists.as_bool() {
                    return preferred;
                }
            }
        }
    }
    wide("Segoe UI")
}

/// Width and height of `text` laid out at `max_width`.
fn text_size(gfx: &Gfx, text: &str, format: &IDWriteTextFormat, max_width: f32) -> (f32, f32) {
    let wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let Ok(layout) = gfx.dwrite.CreateTextLayout(&wide, format, max_width, f32::MAX) else { return (0.0, 0.0) };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        if layout.GetMetrics(&mut metrics).is_err() {
            return (0.0, 0.0);
        }
        (metrics.widthIncludingTrailingWhitespace, metrics.height)
    }
}

fn create_window() -> Option<HWND> {
    unsafe {
        let module = GetModuleHandleW(None).ok()?;
        let class = w!("fixit-popup");
        // Without a class cursor Windows never sets one over the card, so the pointer keeps whatever
        // shape it had, often the busy cursor from starting curl.
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: module.into(),
            lpszClassName: class,
            hCursor: cursor,
            ..Default::default()
        });
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class,
            w!("fixit"),
            WINDOW_STYLE(WS_POPUP.0),
            0,
            0,
            1,
            1,
            None,
            None,
            module,
            None,
        )
        .ok()
    }
}

/// A popup opened from a keyboard hook is not allowed to take focus on its own; joining the
/// foreground thread's input state for a moment lets it.
fn take_focus(hwnd: HWND) {
    unsafe {
        let foreground = GetForegroundWindow();
        let theirs = GetWindowThreadProcessId(foreground, None);
        let ours = GetCurrentThreadId();
        let joined = theirs != 0 && theirs != ours && AttachThreadInput(ours, theirs, true).as_bool();
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(hwnd);
        if joined {
            let _ = AttachThreadInput(ours, theirs, false);
        }
    }
}

/// DPI scale and work area (physical px) of the monitor holding `anchor`.
fn monitor_of(anchor: &RECT) -> (f32, RECT) {
    unsafe {
        let monitor = MonitorFromRect(anchor, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        (dpi_x as f32 / 96.0, info.rcWork)
    }
}

fn light_theme() -> bool {
    let mut value = 1u32;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        );
    }
    value != 0
}

fn client_animation_on() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut BOOL as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    on.as_bool()
}

fn high_contrast_on() -> bool {
    let mut hc = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, Some(&mut hc as *mut HIGHCONTRASTW as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    hc.dwFlags.0 & HCF_HIGHCONTRASTON.0 != 0
}

fn system_colors() -> SysColors {
    let get = |index: i32| {
        let c = unsafe { GetSysColor(SYS_COLOR_INDEX(index)) };
        Rgba((c & 0xFF) as f32 / 255.0, ((c >> 8) & 0xFF) as f32 / 255.0, ((c >> 16) & 0xFF) as f32 / 255.0, 1.0)
    };
    SysColors { window: get(5), window_text: get(8), highlight: get(13), highlight_text: get(14), button_face: get(15), gray_text: get(17) }
}

fn color(c: Rgba) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.0, g: c.1, b: c.2, a: c.3 }
}

fn rect_f(r: &Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h }
}

fn scale_alpha(c: Rgba, k: f32) -> Rgba {
    Rgba(c.0, c.1, c.2, c.3 * k)
}

fn lerp_color(a: Rgba, b: Rgba, t: f32) -> Rgba {
    Rgba(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t, a.3 + (b.3 - a.3) * t)
}

/// Runs `f` with the popup taken out of its slot, so messages Windows sends back to this window
/// while `f` runs find the slot empty instead of a borrowed cell.
fn with_popup(f: impl FnOnce(&mut Popup)) {
    let Some(mut popup) = POPUP.with_borrow_mut(Option::take) else { return };
    TAKEN.set(true);
    f(&mut popup);
    TAKEN.set(false);
    let hwnd = popup.hwnd;
    POPUP.with_borrow_mut(|slot| *slot = Some(popup));
    for (msg, wparam, lparam) in DEFERRED.take() {
        let _ = unsafe { PostMessageW(hwnd, msg, wparam, lparam) };
    }
}

/// For messages that must not be lost: a handler that pumps messages (the clipboard wait does)
/// lets them arrive while the popup is out of its slot.
fn deferred(msg: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
    if TAKEN.get() {
        DEFERRED.with_borrow_mut(|queue| queue.push((msg, wparam, lparam)));
    }
    TAKEN.get()
}

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _event: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    let popup = POPUP_HWND.load(Ordering::Acquire);
    if popup != 0 && hwnd.0 as isize != popup {
        let _ = unsafe { PostMessageW(HWND(popup as *mut _), WM_APP_DISMISS, WPARAM(0), LPARAM(0)) };
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if wparam.0 == FRAME_TIMER => with_popup(|p| {
            if !p.render() {
                p.timer_on = false;
                let _ = unsafe { KillTimer(p.hwnd, FRAME_TIMER) };
            }
        }),
        WM_APP_REPLY => {
            if !deferred(msg, wparam, lparam) {
                let reply = unsafe { Box::from_raw(lparam.0 as *mut Reply) };
                with_popup(|p| {
                    let before = p.state.shown().clone();
                    p.state.on_response(reply.generation, &reply.style, reply.result);
                    p.text_changed(before);
                    p.kick();
                });
            }
        }
        WM_APP_DISMISS => {
            if !deferred(msg, wparam, lparam) {
                with_popup(|p| p.begin_dismiss(Dismiss::Close));
            }
        }
        // Alt+F4: close the way × does, so BUSY is released, instead of letting Windows destroy it.
        WM_CLOSE => {
            let _ = unsafe { PostMessageW(hwnd, WM_APP_DISMISS, WPARAM(0), LPARAM(0)) };
        }
        WM_SETCURSOR if lparam.0 as usize & 0xFFFF == HTCLIENT => {
            let mut hand = false;
            with_popup(|p| hand = p.drag.is_none() && p.points_at_control());
            let cursor = if hand { IDC_HAND } else { IDC_ARROW };
            unsafe { SetCursor(LoadCursorW(None, cursor).unwrap_or_default()) };
            return LRESULT(1);
        }
        WM_MOUSEMOVE => with_popup(|p| {
            if p.drag.is_some() {
                // Capture can be lost without a button-up (Alt+Tab): a move without the button ends the drag.
                const MK_LBUTTON: usize = 0x0001;
                if wparam.0 & MK_LBUTTON != 0 {
                    p.drag_to();
                    return;
                }
                p.drag = None;
            }
            if !p.tracking_leave {
                let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: p.hwnd, dwHoverTime: 0 };
                p.tracking_leave = unsafe { TrackMouseEvent(&mut track) }.is_ok();
            }
            let (x, y) = p.to_card(lparam);
            let hover = p.hit(x, y);
            if hover != p.hover {
                p.hover = hover;
                p.kick();
            }
        }),
        WM_MOUSELEAVE => with_popup(|p| {
            p.tracking_leave = false;
            p.hover = None;
            p.kick();
        }),
        WM_LBUTTONDOWN => with_popup(|p| {
            let (x, y) = p.to_card(lparam);
            p.pressed = p.hit(x, y);
            p.focus_visible = false;
            // Anywhere on the card that is not a control drags it.
            if p.pressed.is_none() && p.dismiss.is_none() && p.layout().card.contains(x, y) {
                let mut cursor = POINT::default();
                let _ = unsafe { GetCursorPos(&mut cursor) };
                p.drag = Some((cursor, p.origin));
            }
            unsafe { SetCapture(p.hwnd) };
            p.kick();
        }),
        WM_LBUTTONUP => with_popup(|p| {
            let _ = unsafe { ReleaseCapture() };
            p.drag = None;
            let (x, y) = p.to_card(lparam);
            let released = p.hit(x, y);
            if let Some(target) = p.pressed.take().filter(|t| Some(*t) == released) {
                p.focus = Some(target);
                p.activate(target);
            }
            p.kick();
        }),
        WM_MOUSEWHEEL => with_popup(|p| {
            let notches = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0;
            let max = p.layout().scroll_max;
            p.scroll = (p.scroll - notches * layout::SCROLL_STEP).clamp(0.0, max);
            p.kick();
        }),
        WM_KEYDOWN => with_popup(|p| p.on_key(wparam.0 as u16)),
        WM_ACTIVATE if wparam.0 & 0xFFFF == 0 => {
            let _ = unsafe { PostMessageW(hwnd, WM_APP_DISMISS, WPARAM(0), LPARAM(0)) };
        }
        WM_APP_CLOSE => {
            if !deferred(msg, wparam, lparam) {
                if let Some(mut popup) = POPUP.with_borrow_mut(Option::take) {
                    popup.cleanup();
                }
                POPUP_HWND.store(0, Ordering::Release);
                let _ = unsafe { DestroyWindow(hwnd) };
            }
        }
        // Destroyed some other way (sign-out, say): still release BUSY so fixit keeps working.
        WM_DESTROY => {
            if !TAKEN.get() {
                if let Some(mut popup) = POPUP.with_borrow_mut(Option::take) {
                    popup.cleanup();
                    POPUP_HWND.store(0, Ordering::Release);
                    BUSY.store(false, Ordering::Release);
                }
            }
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
    LRESULT(0)
}
