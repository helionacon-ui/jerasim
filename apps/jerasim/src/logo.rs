//! The app's mark, the one of the «Apuntes» guides: a microchip seen in 3D with the rune Jera
//! on it, white on the control-engineering blue. Same geometry as packaging/icon/make_icon.py.

use egui::{Color32, Pos2, Rect, Stroke, Vec2};

pub const BLUE: Color32 = Color32::from_rgb(0x1f, 0x4f, 0xd1);

fn mix(t: f32) -> Color32 {
    let c = |a: u8| (a as f32 + (255.0 - a as f32) * t) as u8;
    Color32::from_rgb(c(0x1f), c(0x4f), c(0xd1))
}

/// The two halves of the rune as quads, in the units of the drawing (the chip is 242 wide).
fn rune() -> Vec<[Pos2; 4]> {
    let iso = |p: Vec2| Pos2::new(0.866 * (p.x - p.y) * 0.265, 0.5 * (p.x + p.y) * 0.265 + 11.0);
    let w = 30.0;
    let mut quads = Vec::new();
    for sign in [1.0, -1.0] {
        let [p0, p1, p2] = [Vec2::new(18.0, 191.0) * sign, Vec2::new(122.0, 64.0) * sign, Vec2::new(47.0, -65.0) * sign];
        let normal = |a: Vec2, b: Vec2| (b - a).normalized().rot90();
        let (n1, n2) = (normal(p0, p1), normal(p1, p2));
        let m = (n1 + n2) * (w / (1.0 + n1.dot(n2)));
        quads.push([iso(p0 + n1 * w), iso(p1 + m), iso(p1 - m), iso(p0 - n1 * w)]);
        quads.push([iso(p1 + m), iso(p2 + n2 * w), iso(p2 - n2 * w), iso(p1 - m)]);
    }
    quads
}

/// Paints the mark in `rect`: a blue square (rounded by `rounding`) with the chip in the middle.
pub fn paint(painter: &egui::Painter, rect: Rect, rounding: f32) {
    painter.rect_filled(rect, rounding, BLUE);
    let k = rect.width() / 290.0;
    let at = |x: f32, y: f32| rect.center() + Vec2::new(x, y - 22.0) * k;
    let line = |w: f32| Stroke::new((w * k).max(0.8), Color32::WHITE);
    let small = rect.width() < 40.0;
    if !small {
        for i in 0..5 {
            let (x, y) = (109.1 - 24.25 * i as f32, 31.0 + 14.0 * i as f32);
            for s in [-1.0, 1.0] {
                painter.line_segment([at(s * x, y), at(s * (x + 13.9), y + 8.0)], line(4.0));
            }
        }
    }
    let poly = |pts: &[(f32, f32)], fill: Color32, w: f32| {
        painter.add(egui::Shape::convex_polygon(pts.iter().map(|p| at(p.0, p.1)).collect(), fill, line(w)));
    };
    poly(&[(-121.2, 14.0), (0.0, 84.0), (0.0, 100.0), (-121.2, 30.0)], mix(0.25), 3.0);
    poly(&[(121.2, 14.0), (0.0, 84.0), (0.0, 100.0), (121.2, 30.0)], mix(0.45), 3.0);
    poly(&[(0.0, -56.0), (121.2, 14.0), (0.0, 84.0), (-121.2, 14.0)], BLUE, 3.0);
    poly(&[(0.0, -44.0), (95.3, 11.0), (0.0, 66.0), (-95.3, 11.0)], Color32::BLACK, 1.5);
    for q in rune() {
        painter.add(egui::Shape::convex_polygon(q.iter().map(|p| at(p.x, p.y)).collect(), Color32::WHITE, Stroke::NONE));
    }
}
