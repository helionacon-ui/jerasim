//! A sheet that can be dragged around and zoomed with two fingers or the wheel.

use egui::{Pos2, Rect, Vec2};

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub pan: Vec2,
    pub zoom: f32,
}

impl Default for View {
    fn default() -> Self {
        View { pan: Vec2::new(40.0, 40.0), zoom: 1.0 }
    }
}

impl View {
    pub fn screen(&self, origin: Pos2, p: [f32; 2]) -> Pos2 {
        origin + self.pan + Vec2::new(p[0], p[1]) * self.zoom
    }
    pub fn sheet(&self, origin: Pos2, p: Pos2) -> [f32; 2] {
        let v = (p - origin - self.pan) / self.zoom;
        [v.x, v.y]
    }
    /// Zoom (pinch, or the wheel with the pointer over the sheet) about the pointer.
    pub fn handle_zoom(&mut self, ui: &egui::Ui, rect: Rect) {
        let Some(pointer) = ui.input(|i| i.pointer.latest_pos()).filter(|p| rect.contains(*p)) else { return };
        let (pinch, scroll, touch_pan) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.multi_touch().map(|m| m.translation_delta)));
        let wheel = if ui.input(|i| i.any_touches()) { 1.0 } else { (scroll.y * 0.002).exp() };
        let factor = pinch * wheel;
        if (factor - 1.0).abs() > 1e-4 {
            let new = (self.zoom * factor).clamp(0.3, 3.0);
            let anchor = pointer - rect.min - self.pan;
            self.pan += anchor - anchor * (new / self.zoom);
            self.zoom = new;
        }
        if let Some(d) = touch_pan {
            self.pan += d;
        }
    }
    /// Moves and zooms so that the box `content` (sheet units) fits in `rect`.
    pub fn fit(&mut self, rect: Rect, content: Rect) {
        let z = ((rect.width() - 60.0) / content.width().max(1.0)).min((rect.height() - 60.0) / content.height().max(1.0)).clamp(0.3, 1.4);
        self.zoom = z;
        self.pan = (rect.size() - content.size() * z) / 2.0 - content.min.to_vec2() * z;
    }
    /// The middle of what is seen, in sheet units, snapped to the grid.
    pub fn centre(&self, rect: Rect) -> [f32; 2] {
        let c = self.sheet(rect.min, rect.center());
        [(c[0] / 10.0).round() * 10.0, (c[1] / 10.0).round() * 10.0]
    }
}

/// The dotted or lined background of a sheet.
pub fn grid(painter: &egui::Painter, rect: Rect, view: &View, color: egui::Color32, dots: bool) {
    let step = 20.0 * view.zoom;
    if step < 8.0 {
        return;
    }
    let start = rect.min + Vec2::new(view.pan.x.rem_euclid(step), view.pan.y.rem_euclid(step));
    let mut x = start.x;
    while x < rect.max.x {
        if dots {
            let mut y = start.y;
            while y < rect.max.y {
                painter.circle_filled(Pos2::new(x, y), 1.0, color);
                y += step;
            }
        } else {
            painter.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)], egui::Stroke::new(0.5, color));
        }
        x += step;
    }
    if !dots {
        let mut y = start.y;
        while y < rect.max.y {
            painter.line_segment([Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)], egui::Stroke::new(0.5, color));
            y += step;
        }
    }
}
