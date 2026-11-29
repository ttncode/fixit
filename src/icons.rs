//! Icons from Lucide (https://lucide.dev) as strokes on their 24-unit grid: copy and arrow-left-right
//! under ISC, check and x (from Feather) under MIT. The notices are in README.md, Credits.

use crate::style::PathOp;

pub const GRID: f32 = 24.0;

pub enum Stroke {
    /// An open polyline.
    Poly(&'static [(f32, f32)]),
    /// An open path.
    Path(&'static [PathOp]),
    /// x, y, w, h, corner radius.
    RoundRect(f32, f32, f32, f32, f32),
}

pub const CLOSE: &[Stroke] = &[Stroke::Poly(&[(18.0, 6.0), (6.0, 18.0)]), Stroke::Poly(&[(6.0, 6.0), (18.0, 18.0)])];

pub const CHECK: &[Stroke] = &[Stroke::Poly(&[(20.0, 6.0), (9.0, 17.0), (4.0, 12.0)])];

pub const COPY: &[Stroke] = &[
    Stroke::RoundRect(8.0, 8.0, 14.0, 14.0, 2.0),
    Stroke::Path(&[
        PathOp::Move(4.0, 16.0),
        PathOp::Cubic(2.9, 16.0, 2.0, 15.1, 2.0, 14.0),
        PathOp::Line(2.0, 4.0),
        PathOp::Cubic(2.0, 2.9, 2.9, 2.0, 4.0, 2.0),
        PathOp::Line(14.0, 2.0),
        PathOp::Cubic(15.1, 2.0, 16.0, 2.9, 16.0, 4.0),
    ]),
];

/// Lucide "arrow-left-right", used for Replace.
pub const REPLACE: &[Stroke] = &[
    Stroke::Poly(&[(8.0, 3.0), (4.0, 7.0), (8.0, 11.0)]),
    Stroke::Poly(&[(4.0, 7.0), (20.0, 7.0)]),
    Stroke::Poly(&[(16.0, 21.0), (20.0, 17.0), (16.0, 13.0)]),
    Stroke::Poly(&[(20.0, 17.0), (4.0, 17.0)]),
];
