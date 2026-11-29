//! The popup's look and motion, from the iOS 17/18 research in the work's spec. Pure: no drawing here.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba(pub f32, pub f32, pub f32, pub f32);

/// `#RRGGBB`, opaque.
pub const fn hex(rgb: u32) -> Rgba {
    Rgba(((rgb >> 16) & 0xFF) as f32 / 255.0, ((rgb >> 8) & 0xFF) as f32 / 255.0, (rgb & 0xFF) as f32 / 255.0, 1.0)
}

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Rgba {
    Rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

/// Windows High Contrast palette (`GetSysColor`), read by the caller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SysColors {
    pub window: Rgba,
    pub window_text: Rgba,
    pub highlight: Rgba,
    pub highlight_text: Rgba,
    pub button_face: Rgba,
    pub gray_text: Rgba,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Theme {
    Dark,
    Light,
    HighContrast(SysColors),
}

/// One drop-shadow layer: vertical offset, blur extent and peak alpha, in DIP.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub dy: f32,
    pub blur: f32,
    pub alpha: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    pub card_bg: Rgba,
    pub label: Rgba,
    pub label_secondary: Rgba,
    pub label_tertiary: Rgba,
    pub fill_secondary: Rgba,
    pub fill_tertiary: Rgba,
    pub thumb: Rgba,
    pub tint: Rgba,
    /// Text on a tint fill (Replace label).
    pub on_tint: Rgba,
    pub error: Rgba,
    pub border_outer: Rgba,
    /// DIP; 1 physical pixel in the normal themes is drawn by the caller as `1 / dpi_scale`.
    pub border_width: f32,
    pub stroke_inner_top: Option<Rgba>,
    pub card_shadows: Vec<Shadow>,
    pub thumb_shadows: Vec<Shadow>,
}

pub fn tokens(theme: Theme) -> Tokens {
    match theme {
        Theme::Dark => Tokens {
            card_bg: hex(0x1C1C1E),
            label: hex(0xFFFFFF),
            label_secondary: rgba(235, 235, 245, 0.60),
            label_tertiary: rgba(235, 235, 245, 0.30),
            fill_secondary: rgba(120, 120, 128, 0.32),
            fill_tertiary: rgba(118, 118, 128, 0.24),
            thumb: hex(0x636366),
            tint: hex(0x0091FF),
            on_tint: hex(0xFFFFFF),
            error: hex(0xFF4245),
            border_outer: rgba(255, 255, 255, 0.12),
            border_width: 1.0,
            stroke_inner_top: Some(rgba(255, 255, 255, 0.10)),
            card_shadows: vec![Shadow { dy: 1.0, blur: 3.0, alpha: 0.30 }, Shadow { dy: 8.0, blur: 24.0, alpha: 0.45 }],
            thumb_shadows: Vec::new(),
        },
        Theme::Light => Tokens {
            card_bg: hex(0xFFFFFF),
            label: hex(0x000000),
            label_secondary: rgba(60, 60, 67, 0.60),
            label_tertiary: rgba(60, 60, 67, 0.30),
            fill_secondary: rgba(120, 120, 128, 0.16),
            fill_tertiary: rgba(118, 118, 128, 0.12),
            thumb: hex(0xFFFFFF),
            tint: hex(0x0088FF),
            on_tint: hex(0xFFFFFF),
            error: hex(0xFF383C),
            border_outer: rgba(0, 0, 0, 0.08),
            border_width: 1.0,
            stroke_inner_top: Some(rgba(255, 255, 255, 0.50)),
            card_shadows: vec![Shadow { dy: 1.0, blur: 3.0, alpha: 0.08 }, Shadow { dy: 8.0, blur: 24.0, alpha: 0.12 }],
            thumb_shadows: vec![Shadow { dy: 3.0, blur: 8.0, alpha: 0.12 }, Shadow { dy: 3.0, blur: 1.0, alpha: 0.04 }],
        },
        Theme::HighContrast(sys) => Tokens {
            card_bg: sys.window,
            label: sys.window_text,
            label_secondary: sys.window_text,
            label_tertiary: sys.gray_text,
            fill_secondary: sys.button_face,
            fill_tertiary: sys.button_face,
            thumb: sys.highlight,
            tint: sys.highlight,
            on_tint: sys.highlight_text,
            error: sys.window_text,
            border_outer: sys.window_text,
            border_width: 2.0,
            stroke_inner_top: None,
            card_shadows: Vec::new(),
            thumb_shadows: Vec::new(),
        },
    }
}

pub const CARD_RADIUS: f32 = 13.0;
pub const TRACK_RADIUS: f32 = 9.0;
pub const THUMB_RADIUS: f32 = 7.0;
pub const BUTTON_RADIUS: f32 = 8.0;

/// Milliseconds, from the spec's motion table.
pub mod ms {
    pub const APPEAR: f32 = 350.0;
    pub const DISMISS: f32 = 180.0;
    pub const THUMB: f32 = 300.0;
    pub const PRESS: f32 = 80.0;
    pub const RELEASE: f32 = 250.0;
    pub const HOVER: f32 = 120.0;
    pub const CROSSFADE: f32 = 220.0;
    pub const SHIMMER: f32 = 1300.0;
    pub const COPIED_IN: f32 = 300.0;
    pub const COPIED_HOLD: f32 = 1800.0;
    pub const COPIED_OUT: f32 = 250.0;
    pub const REPLACE_FADE: f32 = 150.0;
}

/// Critically damped spring progress at `t` for duration `d`: x(t) = 1 − (1 + ωt)·e^(−ωt), ω = 2π/d.
pub fn spring(t: f32, d: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    let wt = std::f32::consts::TAU / d * t;
    1.0 - (1.0 + wt) * (-wt).exp()
}

/// CSS-style cubic-bezier(x1, y1, x2, y2) easing at progress `t` in 0..=1.
pub fn bezier(t: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let at = |u: f32, a: f32, b: f32| 3.0 * a * u * (1.0 - u) * (1.0 - u) + 3.0 * b * u * u * (1.0 - u) + u * u * u;
    // x(u) is monotonic for x1, x2 in 0..=1, so bisection finds the u whose x is t.
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..30 {
        let mid = (lo + hi) / 2.0;
        if at(mid, x1, x2) < t { lo = mid } else { hi = mid }
    }
    at((lo + hi) / 2.0, y1, y2)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathOp {
    Move(f32, f32),
    Line(f32, f32),
    /// Control point 1, control point 2, end point.
    Cubic(f32, f32, f32, f32, f32, f32),
}

/// A rounded rectangle with iOS-style continuous corners, clockwise from the top edge.
pub fn corner_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<PathOp> {
    let k = (1.528 * r).min(w / 2.0).min(h / 2.0);
    let c = 0.16 * r;
    let (right, bottom) = (x + w, y + h);
    vec![
        PathOp::Move(x + k, y),
        PathOp::Line(right - k, y),
        PathOp::Cubic(right - c, y, right, y + c, right, y + k),
        PathOp::Line(right, bottom - k),
        PathOp::Cubic(right, bottom - c, right - c, bottom, right - k, bottom),
        PathOp::Line(x + k, bottom),
        PathOp::Cubic(x + c, bottom, x, bottom - c, x, bottom - k),
        PathOp::Line(x, y + k),
        PathOp::Cubic(x, y + c, x + c, y, x + k, y),
    ]
}

/// `steps` nested layers approximating a Gaussian shadow: (outset in DIP, alpha) each.
/// Drawn stacked, they composite to `alpha` at the card edge and fade to nothing at `blur`.
pub fn shadow_layers(blur: f32, alpha: f32, steps: usize) -> Vec<(f32, f32)> {
    // Gaussian weights over the outsets (σ = blur / 2), normalised to sum to 1. Giving layer i the
    // alpha 1 − (1 − alpha)^wᵢ makes the stack composite to exactly `alpha` where all layers overlap.
    let sigma = blur / 2.0;
    let outsets: Vec<f32> = (1..=steps).map(|i| blur * i as f32 / steps as f32).collect();
    let weights: Vec<f32> = outsets.iter().map(|o| (-(o * o) / (2.0 * sigma * sigma)).exp()).collect();
    let total: f32 = weights.iter().sum();
    outsets.into_iter().zip(weights).map(|(o, w)| (o, 1.0 - (1.0 - alpha).powf(w / total))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.005
    }

    #[test]
    fn dark_and_light_tokens_match_spec() {
        let dark = tokens(Theme::Dark);
        assert_eq!(dark.card_bg, hex(0x1C1C1E));
        assert_eq!(dark.tint, hex(0x0091FF));
        assert_eq!(dark.label_secondary, rgba(235, 235, 245, 0.60));
        assert_eq!(dark.border_outer, rgba(255, 255, 255, 0.12));
        assert!(dark.thumb_shadows.is_empty());
        let light = tokens(Theme::Light);
        assert_eq!(light.card_bg, hex(0xFFFFFF));
        assert_eq!(light.tint, hex(0x0088FF));
        assert_eq!(light.fill_tertiary, rgba(118, 118, 128, 0.12));
        assert_eq!(light.card_shadows, vec![Shadow { dy: 1.0, blur: 3.0, alpha: 0.08 }, Shadow { dy: 8.0, blur: 24.0, alpha: 0.12 }]);
        assert_eq!(light.thumb_shadows.len(), 2);
    }

    #[test]
    fn high_contrast_uses_system_colors() {
        let sys = SysColors {
            window: hex(0x000000),
            window_text: hex(0xFFFFFF),
            highlight: hex(0x1AEBFF),
            highlight_text: hex(0x000000),
            button_face: hex(0x202020),
            gray_text: hex(0x3FF23F),
        };
        let t = tokens(Theme::HighContrast(sys));
        assert_eq!(t.card_bg, sys.window);
        assert_eq!(t.label, sys.window_text);
        assert_eq!(t.tint, sys.highlight);
        assert_eq!(t.border_outer, sys.window_text);
        assert_eq!(t.border_width, 2.0);
        assert!(t.card_shadows.is_empty() && t.thumb_shadows.is_empty() && t.stroke_inner_top.is_none());
    }

    #[test]
    fn spring_endpoints() {
        assert_eq!(spring(0.0, 350.0), 0.0);
        assert!(spring(350.0, 350.0) >= 0.98);
        assert!(spring(700.0, 350.0) >= 0.999);
        let mut last = 0.0;
        for i in 1..=100 {
            let x = spring(i as f32 * 7.0, 350.0);
            assert!(x >= last && x <= 1.0, "not monotonic at {i}");
            last = x;
        }
    }

    #[test]
    fn bezier_endpoints() {
        for (x1, y1, x2, y2) in [(0.4, 0.0, 1.0, 1.0), (0.0, 0.0, 0.58, 1.0), (0.42, 0.0, 0.58, 1.0)] {
            assert!(close(bezier(0.0, x1, y1, x2, y2), 0.0));
            assert!(close(bezier(1.0, x1, y1, x2, y2), 1.0));
        }
        // ease-in starts slow: below the straight line at the midpoint.
        assert!(bezier(0.5, 0.4, 0.0, 1.0, 1.0) < 0.5);
    }

    #[test]
    fn corner_path_tangent_points() {
        let (x, y, w, h, r) = (10.0, 20.0, 200.0, 100.0, 13.0);
        let k = 1.528 * r;
        let ops = corner_path(x, y, w, h, r);
        assert_eq!(ops[0], PathOp::Move(x + k, y));
        assert_eq!(ops[1], PathOp::Line(x + w - k, y));
        let PathOp::Cubic(c1x, c1y, c2x, c2y, ex, ey) = ops[2] else { panic!("no top-right corner") };
        assert!(close(c1x, x + w - 0.16 * r) && close(c1y, y));
        assert!(close(c2x, x + w) && close(c2y, y + 0.16 * r));
        assert!(close(ex, x + w) && close(ey, y + k));
        let PathOp::Cubic(.., lx, ly) = ops[ops.len() - 1] else { panic!("no top-left corner") };
        assert!(close(lx, x + k) && close(ly, y), "path closes where it began");
    }

    #[test]
    fn corner_path_small_rect_clamps() {
        let ops = corner_path(0.0, 0.0, 20.0, 20.0, 13.0);
        assert_eq!(ops[0], PathOp::Move(10.0, 0.0));
    }

    #[test]
    fn shadow_layers_composite_to_alpha() {
        for (blur, alpha) in [(24.0, 0.12), (3.0, 0.08), (24.0, 0.45)] {
            let layers = shadow_layers(blur, alpha, 8);
            assert_eq!(layers.len(), 8);
            let composite = 1.0 - layers.iter().map(|(_, a)| 1.0 - a).product::<f32>();
            assert!((composite - alpha).abs() < 0.01, "{composite} vs {alpha}");
            assert!(close(layers[7].0, blur));
            assert!(layers.windows(2).all(|p| p[0].0 < p[1].0), "outsets increase");
        }
    }
}
