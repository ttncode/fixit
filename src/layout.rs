//! Where the popup goes and where everything sits inside it, in DIP. Pure: text is measured by the caller.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

/// The card edge nearest the anchor: the appear animation scales from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
}

pub const CARD_WIDTH: f32 = 420.0;
pub const PADDING: f32 = 16.0;
pub const GAP: f32 = 12.0;
pub const SEGMENT_HEIGHT: f32 = 32.0;
pub const CLOSE_SIZE: f32 = 30.0;
pub const CLOSE_HIT: f32 = 44.0;
pub const RESULT_MIN: f32 = 64.0;
pub const RESULT_MAX: f32 = 280.0;
pub const BUTTON_HEIGHT: f32 = 34.0;
pub const BUTTON_PADDING: f32 = 14.0;
pub const ICON_SIZE: f32 = 16.0;
pub const ICON_GAP: f32 = 6.0;
pub const ANCHOR_GAP: f32 = 8.0;
/// Room around the card for its shadow.
/// Covers the widest shadow: 8 DIP down plus 24 DIP of blur.
pub const SHADOW_MARGIN: f32 = 32.0;
pub const SCROLL_STEP: f32 = 40.0;
pub const SCROLL_FADE: f32 = 12.0;

/// Top-left of the card and the edge facing the anchor. Below the anchor if it fits, else above,
/// then clamped into the work area of the anchor's monitor.
pub fn place(anchor: Rect, card: (f32, f32), work: Rect, gap: f32) -> (f32, f32, Edge) {
    let (w, h) = card;
    let x = anchor.x.min(work.x + work.w - w).max(work.x);
    let below = anchor.y + anchor.h + gap;
    if below + h <= work.y + work.h {
        return (x, below, Edge::Top);
    }
    let above = anchor.y - gap - h;
    if above >= work.y {
        return (x, above, Edge::Bottom);
    }
    (x, below.min(work.y + work.h - h).max(work.y), Edge::Top)
}

/// Sizes the caller measured with DirectWrite, in DIP.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measured {
    pub result_text_h: f32,
    /// The wider of "Copy" and "Copied".
    pub copy_label_w: f32,
    pub replace_label_w: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardLayout {
    pub card: Rect,
    pub track: Rect,
    pub segments: Vec<Rect>,
    pub close: Rect,
    pub result: Rect,
    pub copy: Rect,
    pub replace: Rect,
    /// How far the result text can scroll; 0 when it fits.
    pub scroll_max: f32,
}

/// Every rect, relative to the card's top-left corner.
pub fn layout(tabs: usize, m: Measured) -> CardLayout {
    let inner = CARD_WIDTH - 2.0 * PADDING;

    let close = Rect::new(CARD_WIDTH - PADDING - CLOSE_SIZE, PADDING + (SEGMENT_HEIGHT - CLOSE_SIZE) / 2.0, CLOSE_SIZE, CLOSE_SIZE);
    let track = Rect::new(PADDING, PADDING, inner - CLOSE_SIZE - GAP, SEGMENT_HEIGHT);
    let segment_w = track.w / tabs.max(1) as f32;
    let segments = (0..tabs).map(|i| Rect::new(track.x + i as f32 * segment_w, track.y, segment_w, SEGMENT_HEIGHT)).collect();

    let result_y = track.y + SEGMENT_HEIGHT + GAP;
    let result_h = m.result_text_h.clamp(RESULT_MIN, RESULT_MAX);
    let result = Rect::new(PADDING, result_y, inner, result_h);

    let buttons_y = result_y + result_h + GAP;
    let button_w = |label_w: f32| BUTTON_PADDING * 2.0 + ICON_SIZE + ICON_GAP + label_w;
    let copy = Rect::new(PADDING, buttons_y, button_w(m.copy_label_w), BUTTON_HEIGHT);
    let replace_w = button_w(m.replace_label_w);
    let replace = Rect::new(CARD_WIDTH - PADDING - replace_w, buttons_y, replace_w, BUTTON_HEIGHT);

    CardLayout {
        card: Rect::new(0.0, 0.0, CARD_WIDTH, buttons_y + BUTTON_HEIGHT + PADDING),
        track,
        segments,
        close,
        result,
        copy,
        replace,
        scroll_max: (m.result_text_h - RESULT_MAX).max(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect::new(0.0, 0.0, 1920.0, 1040.0);
    const CARD: (f32, f32) = (420.0, 200.0);

    fn measured(text_h: f32) -> Measured {
        Measured { result_text_h: text_h, copy_label_w: 50.0, replace_label_w: 60.0 }
    }

    #[test]
    fn places_below_anchor() {
        let anchor = Rect::new(300.0, 400.0, 2.0, 20.0);
        assert_eq!(place(anchor, CARD, WORK, 8.0), (300.0, 428.0, Edge::Top));
    }

    #[test]
    fn flips_above_near_bottom() {
        let anchor = Rect::new(300.0, 950.0, 2.0, 20.0);
        assert_eq!(place(anchor, CARD, WORK, 8.0), (300.0, 742.0, Edge::Bottom));
    }

    #[test]
    fn clamps_right_edge() {
        let anchor = Rect::new(1800.0, 400.0, 2.0, 20.0);
        assert_eq!(place(anchor, CARD, WORK, 8.0).0, 1500.0);
    }

    #[test]
    fn clamps_left_edge() {
        let work = Rect::new(1920.0, 0.0, 1280.0, 1000.0);
        let anchor = Rect::new(1900.0, 400.0, 2.0, 20.0);
        assert_eq!(place(anchor, CARD, work, 8.0).0, 1920.0);
    }

    #[test]
    fn uses_second_monitor_work_area() {
        let work = Rect::new(-1280.0, 200.0, 1280.0, 800.0);
        let anchor = Rect::new(-500.0, 900.0, 2.0, 20.0);
        let (x, y, edge) = place(anchor, CARD, work, 8.0);
        assert_eq!((x, y, edge), (-500.0, 692.0, Edge::Bottom));
    }

    #[test]
    fn tall_anchor_with_no_room_clamps_inside() {
        let work = Rect::new(0.0, 0.0, 800.0, 300.0);
        let anchor = Rect::new(10.0, 100.0, 2.0, 120.0);
        let (_, y, _) = place(anchor, CARD, work, 8.0);
        assert!(y >= 0.0 && y + CARD.1 <= 300.0);
    }

    #[test]
    fn short_text_min_height_64() {
        let l = layout(4, measured(20.0));
        assert_eq!(l.result.h, RESULT_MIN);
        assert_eq!(l.scroll_max, 0.0);
        assert_eq!(l.card.h, PADDING + SEGMENT_HEIGHT + GAP + RESULT_MIN + GAP + BUTTON_HEIGHT + PADDING);
    }

    #[test]
    fn long_text_caps_at_280_with_scroll() {
        let l = layout(4, measured(500.0));
        assert_eq!(l.result.h, RESULT_MAX);
        assert_eq!(l.scroll_max, 220.0);
    }

    #[test]
    fn segments_equal_width_fill_row() {
        let l = layout(4, measured(100.0));
        assert_eq!(l.segments.len(), 4);
        let w = l.segments[0].w;
        assert!(l.segments.iter().all(|s| (s.w - w).abs() < 0.01 && s.h == SEGMENT_HEIGHT));
        assert_eq!(l.segments[0].x, l.track.x);
        let last = l.segments[3];
        assert!((last.x + last.w - (l.track.x + l.track.w)).abs() < 0.01);
        assert!(l.track.x + l.track.w + GAP <= l.close.x);
        assert_eq!(l.close.x + l.close.w, CARD_WIDTH - PADDING);
    }

    #[test]
    fn buttons_sized_by_content_at_the_edges() {
        let l = layout(4, measured(100.0));
        assert_eq!(l.copy.x, PADDING);
        assert_eq!(l.copy.w, BUTTON_PADDING * 2.0 + ICON_SIZE + ICON_GAP + 50.0);
        assert_eq!(l.replace.x + l.replace.w, CARD_WIDTH - PADDING);
        assert_eq!(l.replace.w, BUTTON_PADDING * 2.0 + ICON_SIZE + ICON_GAP + 60.0);
        assert_eq!(l.copy.y, l.result.y + l.result.h + GAP);
    }
}
