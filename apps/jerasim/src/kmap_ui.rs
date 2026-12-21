//! The Karnaugh page: a map to fill in by touch (or from an expression), its groups drawn in
//! colours, the minimal function and the groups one by one.

use crate::Env;
use crate::theme::{Palette, SERIES};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use jerasim_engine::KmapDoc;
use jerasim_engine::logic::{self, Implicant, KLayout, Val};

#[derive(Default)]
pub struct KmapUi {
    /// The circuit of the function, when «Montar circuito» asks for it: the app takes it.
    pub built: Option<jerasim_engine::circuit::Circuit>,
    expr: String,
    error: Option<String>,
    /// Group the 0s and give a product of sums.
    zeros: bool,
    names: String,
    names_for: Vec<String>,
}

/// Draws the map (or maps, from five variables on) with its groups. Returns the minterm touched.
pub fn draw_map(ui: &mut egui::Ui, pal: &Palette, vars: &[String], cells: &[Val], groups: &[Implicant], cell: f32) -> Option<u32> {
    let n = vars.len();
    let l = KLayout::new(n);
    let mut clicked = None;
    let (left, top) = (44.0, 30.0);
    let title = if l.map_vars > 0 { 22.0 } else { 0.0 };
    let size = Vec2::new(left + l.cols() as f32 * cell + 6.0, title + top + l.rows() as f32 * cell + 6.0);
    ui.horizontal_wrapped(|ui| {
        for map in 0..l.maps() {
            let (resp, painter) = ui.allocate_painter(size, Sense::click());
            let o = resp.rect.min + Vec2::new(left, title + top);
            let font = FontId::proportional(13.0);
            if l.map_vars > 0 {
                let names = vars[..l.map_vars].join("");
                painter.text(
                    resp.rect.min + Vec2::new(left, 2.0),
                    Align2::LEFT_TOP,
                    format!("{names} = {}", logic::bits_text(map as u32, l.map_vars)),
                    FontId::proportional(14.0),
                    pal.accent,
                );
            }
            // The corner: row variables \ column variables.
            let rows_name = vars[l.map_vars..l.map_vars + l.row_vars].join("");
            let cols_name = vars[l.map_vars + l.row_vars..].join("");
            painter.line_segment([o - Vec2::new(left - 6.0, top - 4.0), o], Stroke::new(1.0, pal.dim));
            painter.text(o - Vec2::new(left - 2.0, 3.0), Align2::LEFT_BOTTOM, rows_name, font.clone(), pal.text);
            painter.text(o - Vec2::new(3.0, top - 2.0), Align2::RIGHT_TOP, cols_name, font.clone(), pal.text);
            for c in 0..l.cols() {
                let x = o.x + (c as f32 + 0.5) * cell;
                painter.text(
                    Pos2::new(x, o.y - 4.0),
                    Align2::CENTER_BOTTOM,
                    logic::bits_text(logic::gray(c) as u32, l.col_vars),
                    font.clone(),
                    pal.dim,
                );
            }
            for r in 0..l.rows() {
                let y = o.y + (r as f32 + 0.5) * cell;
                if l.row_vars > 0 {
                    painter.text(
                        Pos2::new(o.x - 5.0, y),
                        Align2::RIGHT_CENTER,
                        logic::bits_text(logic::gray(r) as u32, l.row_vars),
                        font.clone(),
                        pal.dim,
                    );
                }
            }
            let cell_rect = |r: usize, c: usize| Rect::from_min_size(o + Vec2::new(c as f32 * cell, r as f32 * cell), Vec2::splat(cell));
            for r in 0..l.rows() {
                for c in 0..l.cols() {
                    let m = l.minterm(map, r, c);
                    let rect = cell_rect(r, c);
                    painter.rect_filled(rect, 0.0, Color32::WHITE);
                    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, pal.dim), egui::StrokeKind::Middle);
                    let v = cells.get(m as usize).copied().unwrap_or_default();
                    let color = match v {
                        Val::One => pal.text,
                        Val::Zero => pal.dim.gamma_multiply(0.6),
                        Val::X => pal.accent,
                    };
                    painter.text(rect.center(), Align2::CENTER_CENTER, v.symbol(), FontId::proportional(cell * 0.42), color);
                    painter.text(rect.right_bottom() - Vec2::new(3.0, 2.0), Align2::RIGHT_BOTTOM, m.to_string(), FontId::proportional(9.5), pal.dim);
                }
            }
            // Each group: a tint and its outline on the sides where it ends (a group that wraps
            // around the edge shows as two halves, open towards the edge).
            for (gi, g) in groups.iter().enumerate() {
                let color = SERIES[gi % SERIES.len()];
                let inside = |r: i32, c: i32| {
                    r >= 0 && c >= 0 && (r as usize) < l.rows() && (c as usize) < l.cols() && g.covers(l.minterm(map, r as usize, c as usize))
                };
                let inset = 3.0 + (gi % 3) as f32 * 3.0;
                let wraps_rows = l.rows() > 2 && (0..l.cols() as i32).any(|c| inside(0, c) && inside(l.rows() as i32 - 1, c) && !inside(1, c));
                let wraps_cols = l.cols() > 2 && (0..l.rows() as i32).any(|r| inside(r, 0) && inside(r, l.cols() as i32 - 1) && !inside(r, 1));
                for r in 0..l.rows() as i32 {
                    for c in 0..l.cols() as i32 {
                        if !inside(r, c) {
                            continue;
                        }
                        let rect = cell_rect(r as usize, c as usize);
                        painter.rect_filled(rect.shrink(1.0), 0.0, color.gamma_multiply(0.13));
                        let stroke = Stroke::new(2.2, color);
                        let (x0, x1, y0, y1) = (rect.min.x + inset, rect.max.x - inset, rect.min.y + inset, rect.max.y - inset);
                        // A side is closed when the group ends there; at the edge of the map it
                        // stays open if the group goes on at the other edge.
                        let up = !inside(r - 1, c) && !(r == 0 && wraps_rows);
                        let down = !inside(r + 1, c) && !(r == l.rows() as i32 - 1 && wraps_rows);
                        let lft = !inside(r, c - 1) && !(c == 0 && wraps_cols);
                        let rgt = !inside(r, c + 1) && !(c == l.cols() as i32 - 1 && wraps_cols);
                        let (xa, xb) =
                            (if inside(r, c - 1) || !lft { rect.min.x } else { x0 }, if inside(r, c + 1) || !rgt { rect.max.x } else { x1 });
                        let (ya, yb) =
                            (if inside(r - 1, c) || !up { rect.min.y } else { y0 }, if inside(r + 1, c) || !down { rect.max.y } else { y1 });
                        if up {
                            painter.line_segment([Pos2::new(xa, y0), Pos2::new(xb, y0)], stroke);
                        }
                        if down {
                            painter.line_segment([Pos2::new(xa, y1), Pos2::new(xb, y1)], stroke);
                        }
                        if lft {
                            painter.line_segment([Pos2::new(x0, ya), Pos2::new(x0, yb)], stroke);
                        }
                        if rgt {
                            painter.line_segment([Pos2::new(x1, ya), Pos2::new(x1, yb)], stroke);
                        }
                    }
                }
            }
            if resp.clicked()
                && let Some(p) = resp.interact_pointer_pos()
            {
                let (c, r) = (((p.x - o.x) / cell).floor(), ((p.y - o.y) / cell).floor());
                if c >= 0.0 && r >= 0.0 && (c as usize) < l.cols() && (r as usize) < l.rows() {
                    clicked = Some(l.minterm(map, r as usize, c as usize));
                }
            }
        }
    });
    clicked
}

/// The groups one by one: colour, size, cells and the term each gives.
pub fn steps(ui: &mut egui::Ui, pal: &Palette, vars: &[String], groups: &[Implicant], zeros: bool) {
    let n = vars.len();
    for (gi, g) in groups.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            let (r, p) = ui.allocate_painter(Vec2::splat(16.0), Sense::hover());
            p.rect_filled(r.rect.shrink(2.0), 3.0, SERIES[gi % SERIES.len()]);
            let cells = g.cells(n).iter().map(|m| format!("m{m}")).collect::<Vec<_>>().join(", ");
            let term = if zeros { logic::pos_text(std::slice::from_ref(g), vars) } else { logic::product_text(g, vars) };
            let kept = n as u32 - g.mask.count_ones();
            ui.label(format!("{}. Grupo de {} ({cells}): quedan {kept} variable(s):", gi + 1, g.size()));
            ui.label(RichText::new(term).strong().color(pal.accent));
        });
    }
}

impl KmapUi {
    pub fn show(&mut self, ui: &mut egui::Ui, doc: &mut KmapDoc, env: &mut Env) {
        doc.fix();
        if self.names_for != doc.vars {
            self.names = doc.vars.join(" ");
            self.names_for = doc.vars.clone();
        }
        let pal = env.pal;
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Variables:");
                let n = doc.vars.len();
                if ui.add_enabled(n > 2, egui::Button::new("−")).clicked() {
                    *doc = KmapDoc::new(n - 1);
                }
                ui.label(RichText::new(n.to_string()).strong());
                if ui.add_enabled(n < 6, egui::Button::new("+")).clicked() {
                    *doc = KmapDoc::new(n + 1);
                }
                ui.label("Nombres:");
                if ui.add(egui::TextEdit::singleline(&mut self.names).desired_width(110.0)).changed() {
                    let names: Vec<String> = self.names.split([' ', ',']).filter(|s| !s.is_empty()).map(str::to_string).collect();
                    let mut unique = names.clone();
                    unique.sort();
                    unique.dedup();
                    if names.len() == doc.vars.len() && unique.len() == names.len() {
                        doc.vars = names.clone();
                        self.names_for = names;
                    }
                }
                ui.separator();
                if ui.selectable_label(!self.zeros, "Agrupar unos (suma de productos)").clicked() {
                    self.zeros = false;
                }
                if ui.selectable_label(self.zeros, "Agrupar ceros (producto de sumas)").clicked() {
                    self.zeros = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("F =");
                let w = (ui.available_width() - 250.0).clamp(140.0, 420.0);
                let edit = ui.add(egui::TextEdit::singleline(&mut self.expr).desired_width(w).hint_text("A'B + C(A ^ D)"));
                let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Rellenar el mapa").clicked() || enter {
                    self.error = None;
                    match logic::parse(&self.expr) {
                        Ok(e) => {
                            let vars = e.vars();
                            if vars.len() > 6 {
                                self.error = Some("el mapa admite hasta 6 variables".into());
                            } else {
                                // Keep the map's variables when the expression uses only those.
                                let use_vars = if vars.iter().all(|v| doc.vars.contains(v)) { doc.vars.clone() } else { vars };
                                if use_vars.len() < 2 {
                                    self.error = Some("hacen falta al menos 2 variables".into());
                                } else {
                                    doc.cells = e.table(&use_vars);
                                    doc.vars = use_vars;
                                }
                            }
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
                if ui.button("Todo 0").clicked() {
                    doc.cells.fill(Val::Zero);
                }
                if ui.button("Todo 1").clicked() {
                    doc.cells.fill(Val::One);
                }
            });
            if let Some(e) = &self.error {
                ui.colored_label(pal.error, e);
            }
            ui.label(RichText::new("Toca una casilla para cambiarla: 0, 1, X (indiferente).").color(pal.dim).small());

            let n = doc.vars.len();
            let (ones, zeros, dc) = logic::split(&doc.cells);
            let groups = logic::minimize(n, if self.zeros { &zeros } else { &ones }, &dc);
            let text = if self.zeros { logic::pos_text(&groups, &doc.vars) } else { logic::sop_text(&groups, &doc.vars) };
            let cell = if env.touch { 56.0 } else { 50.0 };
            ui.add_space(4.0);
            // In an exercise the groups and the expression are hidden until «Ver solución».
            let shown: &[Implicant] = if env.hide_solution { &[] } else { &groups };
            if let Some(m) = draw_map(ui, pal, &doc.vars, &doc.cells, shown, cell)
                && let Some(c) = doc.cells.get_mut(m as usize)
            {
                *c = c.next();
            }
            ui.add_space(6.0);
            if env.hide_solution {
                ui.label(
                    RichText::new("Ejercicio: agrupa tú y escribe el número de grupos en la ventana del ejercicio. «Ver solución» muestra aquí la expresión y los grupos.")
                        .color(pal.dim),
                );
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("F =").size(20.0));
                ui.label(RichText::new(&text).size(20.0).strong().color(pal.accent));
                if ui.button("Copiar").clicked() {
                    ui.ctx().copy_text(format!("F = {text}"));
                    *env.say = Some(("Función copiada".into(), false));
                }
                if ui.button("Montar circuito").on_hover_text("El circuito de esta función mínima, con sus puertas, en la pestaña Circuito").clicked() {
                    self.built = Some(logic::two_level(&doc.vars, &groups, self.zeros));
                }
            });
            let list = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
            let mut canon = format!("F = Σm({})", list(&ones));
            if !dc.is_empty() {
                canon.push_str(&format!(" + d({})", list(&dc)));
            }
            ui.label(RichText::new(canon).color(pal.dim));
            ui.add_space(4.0);
            ui.label(RichText::new("Paso a paso").strong());
            if groups.is_empty() {
                ui.label(if self.zeros { "No hay ceros: la función vale siempre 1." } else { "No hay unos: la función vale siempre 0." });
            } else {
                steps(ui, pal, &doc.vars, &groups, self.zeros);
                ui.label(
                    RichText::new(if self.zeros {
                        "Cada grupo de ceros da una suma con las variables que no cambian (0: variable, 1: variable negada); la función es el producto de todas."
                    } else {
                        "Cada grupo da un producto con las variables que no cambian dentro de él (1: variable, 0: variable negada); la función es la suma de todos."
                    })
                    .color(pal.dim)
                    .small(),
                );
            }
            ui.add_space(6.0);
            egui::CollapsingHeader::new("Tabla de verdad").show(ui, |ui| {
                egui::Grid::new("tv").striped(true).show(ui, |ui| {
                    ui.label("m");
                    for v in &doc.vars {
                        ui.label(RichText::new(v).strong());
                    }
                    ui.label(RichText::new("F").strong());
                    ui.end_row();
                    for m in 0..doc.cells.len() {
                        ui.label(RichText::new(m.to_string()).color(pal.dim));
                        for ch in logic::bits_text(m as u32, n).chars() {
                            ui.label(ch.to_string());
                        }
                        if ui.button(doc.cells[m].symbol()).clicked() {
                            doc.cells[m] = doc.cells[m].next();
                        }
                        ui.end_row();
                    }
                });
            });
        });
    }
}
