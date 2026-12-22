//! The «Automatización» page: draws and runs a ladder diagram (diagrama de contactos) or a
//! GRAFCET. The user toggles the inputs and watches the contacts, coils and steps light up.

use crate::Env;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use jerasim_engine::Project;
use jerasim_engine::ladder::{Grafcet, Ladder, Mode, Out, Rung, Sim, Step, Trans};
use jerasim_engine::logic::{self, Expr};

#[derive(Default)]
pub struct LadderUi {
    sim: Option<Sim>,
    /// The program the running state was built from (to rebuild when it is edited).
    built: Ladder,
    running: bool,
    /// Scans per second multiplier for the timers.
    speed: f32,
    last: Option<f64>,
    step_once: bool,
    editor: bool,
    inputs_txt: String,
    inputs_for: Vec<String>,
}

impl LadderUi {
    pub fn reset(&mut self) {
        self.sim = None;
        self.running = false;
        self.last = None;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        if self.speed == 0.0 {
            self.speed = 1.0;
        }
        // Rebuild the running state when the program changes (an edit, or a new file).
        if self.sim.is_none() || self.built != project.ladder {
            self.sim = Some(Sim::new(&project.ladder));
            self.built = project.ladder.clone();
        }
        if self.inputs_for != project.ladder.inputs {
            self.inputs_txt = project.ladder.inputs.join(" ");
            self.inputs_for = project.ladder.inputs.clone();
        }

        self.top_bar(ui, project, env);
        if self.editor {
            self.edit_panel(ui, project, env);
        }
        self.input_bar(ui, project, env);

        // Advance the simulation.
        let now = ui.input(|i| i.time);
        let dt = match (self.running, self.last) {
            (true, Some(prev)) => (((now - prev) * self.speed as f64 * 1000.0) as u32).min(250),
            _ => 0,
        };
        self.last = Some(now);
        let step = std::mem::take(&mut self.step_once);
        if let Some(sim) = &mut self.sim {
            // Contacts update every frame (combinational); GRAFCET only when running or stepped.
            if project.ladder.mode == Mode::Contacts || self.running || step {
                sim.scan(&project.ladder, dt);
            }
        }
        if self.running {
            ui.ctx().request_repaint();
        }

        let problems = project.ladder.check();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.canvas).inner_margin(egui::Margin::same(8))).show(ui, |ui| {
            if !problems.is_empty() {
                for p in &problems {
                    ui.colored_label(pal.error, p);
                }
                ui.add_space(6.0);
            }
            egui::ScrollArea::both().show(ui, |ui| match project.ladder.mode {
                Mode::Contacts => self.draw_contacts(ui, project, env),
                Mode::Grafcet => self.draw_grafcet(ui, project, env),
            });
        });
    }

    fn top_bar(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        egui::Panel::top("lad_bar").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (m, name) in [(Mode::Contacts, "Escalera"), (Mode::Grafcet, "GRAFCET")] {
                    if ui.selectable_label(project.ladder.mode == m, name).clicked() {
                        project.ladder.mode = m;
                        self.reset();
                    }
                }
                ui.separator();
                let play = if self.running { "Pausa" } else { "Marcha" };
                if ui.button(play).clicked() {
                    self.running = !self.running;
                    self.last = None;
                }
                if ui.button("Paso").clicked() {
                    self.step_once = true;
                }
                if ui.button("Reiniciar").clicked() {
                    self.reset();
                }
                ui.separator();
                ui.label("Velocidad");
                ui.add(egui::Slider::new(&mut self.speed, 0.25..=4.0).suffix("×").logarithmic(true));
                ui.separator();
                ui.toggle_value(&mut self.editor, "Editar");
            });
        });
    }

    /// The row of input switches (sensors and push-buttons).
    fn input_bar(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        let Some(sim) = &mut self.sim else { return };
        egui::Panel::top("lad_inputs").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 6))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Entradas:");
                if project.ladder.inputs.is_empty() {
                    ui.label(egui::RichText::new("(ninguna; añádelas en «Editar»)").color(pal.dim));
                }
                for name in &project.ladder.inputs {
                    let on = sim.value(name);
                    let text = egui::RichText::new(name).strong().color(if on { pal.wire_on } else { pal.text });
                    if ui.add(egui::Button::new(text).fill(if on { pal.wire_on.gamma_multiply(0.22) } else { pal.panel })).clicked() {
                        sim.toggle(name);
                    }
                }
            });
        });
    }

    // ---- Ladder (diagrama de contactos) ----

    fn draw_contacts(&mut self, ui: &mut egui::Ui, project: &Project, env: &Env) {
        let pal = env.pal;
        let sim = self.sim.as_ref().unwrap();
        let get = |name: &str| sim.value(name);
        if project.ladder.rungs.is_empty() {
            let (resp, p) = ui.allocate_painter(Vec2::new(680.0, 120.0), Sense::hover());
            p.text(
                resp.rect.center(),
                egui::Align2::CENTER_CENTER,
                "Aún no hay peldaños. Pulsa «Editar» y «+ Peldaño», o abre un ejemplo desde «Ejemplos».",
                FontId::proportional(14.0),
                pal.dim,
            );
            return;
        }
        // Each rung's contact network and the height its row needs (so parallels are not squeezed).
        let nets: Vec<(Net, f32, f32)> = project
            .ladder
            .rungs
            .iter()
            .map(|r| {
                let net = match logic::parse(&r.cond) {
                    Ok(e) => build(&e, &get),
                    Err(_) => Net::Box { label: r.cond.clone(), closed: false },
                };
                let (nw, nh) = size(&net);
                (net, nw, nh)
            })
            .collect();
        let row_h = |nh: f32| (nh + 34.0).max(70.0);
        let total: f32 = nets.iter().map(|(_, _, nh)| row_h(*nh)).sum::<f32>() + 12.0;
        // The width comes from the content (widest rung + room for the coil and rails), never
        // from the viewport: sizing a scroll area by its own available width can loop on the web.
        let widest = nets.iter().map(|(_, nw, _)| *nw).fold(0.0_f32, f32::max);
        let width = (widest + 330.0).max(680.0);
        let (resp, p) = ui.allocate_painter(Vec2::new(width, total), Sense::hover());
        let rect = resp.rect;
        let left = rect.left() + 20.0;
        let right = rect.right() - 150.0;
        let right_rail = right + 130.0;
        let coil_x = right + 56.0;
        let rail = Stroke::new(2.0, pal.part);
        p.line_segment([Pos2::new(left, rect.top() + 6.0), Pos2::new(left, rect.top() + total - 6.0)], rail);
        p.line_segment([Pos2::new(right_rail, rect.top() + 6.0), Pos2::new(right_rail, rect.top() + total - 6.0)], rail);

        let mut y = rect.top() + 6.0;
        for (i, (net, nw, nh)) in nets.iter().enumerate() {
            let h = row_h(*nh);
            let cy = y + h / 2.0;
            // The contacts at their natural size, packed against the left rail.
            let bw = nw.min(right - left - 10.0);
            let band = Rect::from_min_size(Pos2::new(left, cy - nh / 2.0), Vec2::new(bw, *nh));
            let hot = draw_net(&p, net, band, true, env);
            // Wire from the contacts to the coil, and from the coil on to the right rail.
            wire(&p, Pos2::new(band.right(), cy), Pos2::new(coil_x - 22.0, cy), hot, env);
            let reach = self.draw_coil(&p, Pos2::new(coil_x, cy), &project.ladder.rungs[i].out, hot, env);
            wire(&p, Pos2::new(coil_x + reach, cy), Pos2::new(right_rail, cy), hot, env);
            p.text(Pos2::new(rect.left() + 2.0, y + 6.0), Align2::LEFT_TOP, format!("{}", i + 1), FontId::proportional(11.0), pal.dim);
            y += h;
        }
    }

    /// Draws the coil/timer/counter centred at `c`; returns how far right of `c` it reaches, so
    /// the caller can run the wire on to the right rail.
    fn draw_coil(&self, p: &egui::Painter, c: Pos2, out: &Out, hot: bool, env: &Env) -> f32 {
        let pal = env.pal;
        let sim = self.sim.as_ref().unwrap();
        let col = if hot { pal.wire_on } else { pal.part };
        let name = out.signal();
        let lit = sim.value(name);
        let label_col = if lit { pal.wire_on } else { pal.text };
        match out {
            Out::Coil(_) | Out::Set(_) | Out::Reset(_) => {
                let r = 12.0;
                let g = 7.0;
                let s = Stroke::new(2.2, col);
                // A short wire through the coil.
                wire(p, Pos2::new(c.x - g - 6.0, c.y), Pos2::new(c.x + g + 6.0, c.y), hot, env);
                // The two parentheses ( ).
                p.add(egui::epaint::QuadraticBezierShape::from_points_stroke(
                    [Pos2::new(c.x - g, c.y - r), Pos2::new(c.x - g - 7.0, c.y), Pos2::new(c.x - g, c.y + r)],
                    false,
                    Color32::TRANSPARENT,
                    s,
                ));
                p.add(egui::epaint::QuadraticBezierShape::from_points_stroke(
                    [Pos2::new(c.x + g, c.y - r), Pos2::new(c.x + g + 7.0, c.y), Pos2::new(c.x + g, c.y + r)],
                    false,
                    Color32::TRANSPARENT,
                    s,
                ));
                let tag = match out {
                    Out::Set(_) => "S",
                    Out::Reset(_) => "R",
                    _ => "",
                };
                if !tag.is_empty() {
                    p.text(Pos2::new(c.x, c.y), Align2::CENTER_CENTER, tag, FontId::proportional(11.0), col);
                }
                p.text(Pos2::new(c.x, c.y - r - 7.0), Align2::CENTER_CENTER, name, FontId::proportional(13.0), label_col);
                g + 8.0
            }
            Out::TimerOn { name, ms } | Out::TimerOff { name, ms } => {
                let w = 102.0;
                let r = Rect::from_center_size(Pos2::new(c.x, c.y), Vec2::new(w, 30.0));
                let el = sim.timer(name);
                let frac = (el as f32 / (*ms).max(1) as f32).clamp(0.0, 1.0);
                p.rect_filled(Rect::from_min_size(r.min, Vec2::new(w * frac, 30.0)), 4.0, pal.wire_on.gamma_multiply(0.25));
                p.rect_stroke(r, 4.0, Stroke::new(2.0, col), egui::StrokeKind::Middle);
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    format!("{} {:.1}/{:.1}s", out.tag(), el as f32 / 1000.0, *ms as f32 / 1000.0),
                    FontId::proportional(10.5),
                    pal.text,
                );
                p.text(Pos2::new(c.x, c.y - 25.0), Align2::CENTER_CENTER, name, FontId::proportional(13.0), label_col);
                w / 2.0
            }
            Out::Counter { name, preset, .. } => {
                let w = 84.0;
                let r = Rect::from_center_size(Pos2::new(c.x, c.y), Vec2::new(w, 30.0));
                p.rect_stroke(r, 4.0, Stroke::new(2.0, col), egui::StrokeKind::Middle);
                p.text(r.center(), Align2::CENTER_CENTER, format!("CTU {}/{}", sim.count(name), preset), FontId::proportional(11.0), pal.text);
                p.text(Pos2::new(c.x, c.y - 25.0), Align2::CENTER_CENTER, name, FontId::proportional(13.0), label_col);
                w / 2.0
            }
        }
    }

    // ---- GRAFCET ----

    fn draw_grafcet(&mut self, ui: &mut egui::Ui, project: &Project, env: &Env) {
        let pal = env.pal;
        let sim = self.sim.as_ref().unwrap();
        let g = &project.ladder.grafcet;
        if g.steps.is_empty() {
            let (resp, p) = ui.allocate_painter(egui::Vec2::new(560.0, 120.0), egui::Sense::hover());
            p.text(
                resp.rect.center(),
                egui::Align2::CENTER_CENTER,
                "Aún no hay etapas. Pulsa «Editar» y «+ Etapa», o abre un ejemplo desde «Ejemplos».",
                FontId::proportional(14.0),
                pal.dim,
            );
            return;
        }
        let n = g.steps.len().max(1);
        let box_w = 46.0;
        let gap = 116.0;
        // A fixed canvas width (content-derived), never the viewport's, to avoid a scroll-area loop.
        let width = 560.0;
        let col_x = width * 0.32;
        let height = 80.0 + gap * n as f32;
        let (resp, p) = ui.allocate_painter(Vec2::new(width, height), Sense::hover());
        let rect = resp.rect;
        let y_of = |i: usize| rect.top() + 60.0 + gap * i as f32;
        let x = rect.left() + col_x;
        let idx = |id: u32| g.steps.iter().position(|s| s.id == id);

        // Links first (under the boxes).
        let get = |name: &str| -> bool {
            if let Some(id) = name.strip_prefix('X').and_then(|r| r.parse::<u32>().ok()) {
                idx(id).map(|i| sim.active(i)).unwrap_or(false)
            } else {
                sim.value(name)
            }
        };
        for t in &g.trans {
            let ups: Vec<usize> = t.up.iter().filter_map(|u| idx(*u)).collect();
            let downs: Vec<usize> = t.down.iter().filter_map(|d| idx(*d)).collect();
            if ups.is_empty() || downs.is_empty() {
                continue;
            }
            let enabled = t.up.iter().all(|u| idx(*u).map(|i| sim.active(i)).unwrap_or(false));
            let recept_ok = t.cond.trim().is_empty() || logic::parse(&t.cond).map(|e| e.eval(&get)).unwrap_or(false);
            let col = if enabled && recept_ok { pal.wire_on } else { pal.part };
            let top = ups.iter().map(|&i| y_of(i)).fold(f32::MIN, f32::max) + box_w / 2.0;
            let bot = downs.iter().map(|&i| y_of(i)).fold(f32::MAX, f32::min) - box_w / 2.0;
            let loops_back = downs.iter().any(|&d| ups.iter().any(|&u| d <= u));
            if loops_back {
                // A return path on the right: from the bottom of the lowest upstream step up to
                // the top of the highest downstream step, with the transition bar on the way.
                let rx = x + 112.0;
                let start_y = y_of(*ups.iter().max().unwrap()) + box_w / 2.0;
                let end_y = y_of(*downs.iter().min().unwrap()) - box_w / 2.0;
                let s = Stroke::new(2.0, col);
                p.line_segment([Pos2::new(x, start_y), Pos2::new(rx, start_y)], s);
                p.line_segment([Pos2::new(rx, start_y), Pos2::new(rx, end_y)], s);
                p.line_segment([Pos2::new(rx, end_y), Pos2::new(x, end_y)], s);
                let mid = (start_y + end_y) / 2.0;
                p.line_segment([Pos2::new(rx - 9.0, mid), Pos2::new(rx + 9.0, mid)], Stroke::new(3.0, col));
                p.text(Pos2::new(rx + 13.0, mid), Align2::LEFT_CENTER, recept_text(t), FontId::proportional(13.0), pal.text);
                continue;
            }
            let mid = (top + bot) / 2.0;
            for &u in &ups {
                p.line_segment([Pos2::new(x, y_of(u) + box_w / 2.0), Pos2::new(x, mid)], Stroke::new(2.0, col));
            }
            for &d in &downs {
                p.line_segment([Pos2::new(x, mid), Pos2::new(x, y_of(d) - box_w / 2.0)], Stroke::new(2.0, col));
            }
            // The transition bar.
            p.line_segment([Pos2::new(x - 14.0, mid), Pos2::new(x + 14.0, mid)], Stroke::new(3.0, col));
            p.text(Pos2::new(x + 22.0, mid), Align2::LEFT_CENTER, recept_text(t), FontId::proportional(13.0), pal.text);
        }

        // Steps.
        for (i, st) in g.steps.iter().enumerate() {
            let c = Pos2::new(x, y_of(i));
            let r = Rect::from_center_size(c, Vec2::splat(box_w));
            let on = sim.active(i);
            p.rect_filled(r, 3.0, if on { pal.wire_on.gamma_multiply(0.30) } else { pal.panel });
            p.rect_stroke(r, 3.0, Stroke::new(2.0, if on { pal.wire_on } else { pal.part }), egui::StrokeKind::Middle);
            if st.initial {
                p.rect_stroke(r.expand(4.0), 4.0, Stroke::new(1.5, if on { pal.wire_on } else { pal.part }), egui::StrokeKind::Middle);
            }
            p.text(c, Align2::CENTER_CENTER, format!("{}", st.id), FontId::proportional(18.0), pal.text);
            // Actions box to the right.
            if !st.actions.is_empty() {
                let ax = x + box_w / 2.0 + 10.0;
                let aw = 34.0 + 16.0 * st.actions.len() as f32;
                let ar = Rect::from_min_size(Pos2::new(ax, c.y - 14.0), Vec2::new(aw, 28.0));
                p.line_segment([Pos2::new(x + box_w / 2.0, c.y), Pos2::new(ax, c.y)], Stroke::new(2.0, pal.part));
                p.rect_stroke(ar, 3.0, Stroke::new(1.5, if on { pal.wire_on } else { pal.part }), egui::StrokeKind::Middle);
                p.text(ar.center(), Align2::CENTER_CENTER, st.actions.join(" "), FontId::proportional(13.0), if on { pal.wire_on } else { pal.text });
            }
        }
    }

    // ---- The simple editor ----

    fn edit_panel(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &Env) {
        let pal = env.pal;
        egui::Panel::bottom("lad_edit").resizable(true).frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::same(8))).show(
            ui,
            |ui| {
                ui.horizontal(|ui| {
                    ui.label("Entradas:");
                    if ui.add(egui::TextEdit::singleline(&mut self.inputs_txt).desired_width(180.0)).changed() {
                        let v: Vec<String> = self.inputs_txt.split_whitespace().map(|s| s.to_string()).collect();
                        project.ladder.inputs = v.clone();
                        self.inputs_for = v;
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| match project.ladder.mode {
                    Mode::Contacts => edit_contacts(ui, &mut project.ladder, pal),
                    Mode::Grafcet => edit_grafcet(ui, &mut project.ladder, pal),
                });
            },
        );
    }
}

// ---- Contact-network layout ----

enum Net {
    Leaf { label: String, nc: bool, closed: bool },
    Ser(Vec<Net>),
    Par(Vec<Net>),
    Box { label: String, closed: bool },
}

fn build(e: &Expr, get: &dyn Fn(&str) -> bool) -> Net {
    match e {
        Expr::Var(n) => Net::Leaf { label: n.clone(), nc: false, closed: get(n) },
        Expr::Not(inner) => match inner.as_ref() {
            Expr::Var(n) => Net::Leaf { label: n.clone(), nc: true, closed: !get(n) },
            other => Net::Box { label: format!("!({})", text(other)), closed: !other.eval(get) },
        },
        Expr::And(..) => Net::Ser(flat(e, true).iter().map(|c| build(c, get)).collect()),
        Expr::Or(..) => Net::Par(flat(e, false).iter().map(|c| build(c, get)).collect()),
        Expr::Const(b) => Net::Box { label: if *b { "1".into() } else { "0".into() }, closed: *b },
        Expr::Xor(a, b) => Net::Box { label: format!("{}⊕{}", text(a), text(b)), closed: a.eval(get) ^ b.eval(get) },
    }
}

/// Flattens a chain of And (or Or) into its operands.
fn flat(e: &Expr, and: bool) -> Vec<&Expr> {
    match (e, and) {
        (Expr::And(a, b), true) => {
            let mut v = flat(a, true);
            v.extend(flat(b, true));
            v
        }
        (Expr::Or(a, b), false) => {
            let mut v = flat(a, false);
            v.extend(flat(b, false));
            v
        }
        _ => vec![e],
    }
}

fn text(e: &Expr) -> String {
    match e {
        Expr::Const(b) => (if *b { "1" } else { "0" }).into(),
        Expr::Var(n) => n.clone(),
        Expr::Not(a) => format!("!{}", text(a)),
        Expr::And(a, b) => format!("{}·{}", text(a), text(b)),
        Expr::Or(a, b) => format!("({}+{})", text(a), text(b)),
        Expr::Xor(a, b) => format!("{}⊕{}", text(a), text(b)),
    }
}

const CELL_W: f32 = 82.0;
const CELL_H: f32 = 40.0;

fn size(net: &Net) -> (f32, f32) {
    match net {
        Net::Leaf { .. } | Net::Box { .. } => (CELL_W, CELL_H),
        Net::Ser(cs) => cs.iter().map(size).fold((0.0, 0.0), |(w, h), (cw, ch)| (w + cw, h.max(ch))),
        Net::Par(cs) => cs.iter().map(size).fold((0.0, 0.0), |(w, h), (cw, ch)| (w.max(cw), h + ch)),
    }
}

/// Draws a contact network inside `rect`; returns whether its right end is energized.
fn draw_net(p: &egui::Painter, net: &Net, rect: Rect, powered_left: bool, env: &Env) -> bool {
    let pal = env.pal;
    match net {
        Net::Leaf { label, nc, closed } => {
            let y = rect.center().y;
            let cx = rect.center().x;
            let right = powered_left && *closed;
            wire(p, Pos2::new(rect.left(), y), Pos2::new(cx - 9.0, y), powered_left, env);
            wire(p, Pos2::new(cx + 9.0, y), Pos2::new(rect.right(), y), right, env);
            let col = pal.part;
            p.line_segment([Pos2::new(cx - 9.0, y - 11.0), Pos2::new(cx - 9.0, y + 11.0)], Stroke::new(2.0, col));
            p.line_segment([Pos2::new(cx + 9.0, y - 11.0), Pos2::new(cx + 9.0, y + 11.0)], Stroke::new(2.0, col));
            if *nc {
                p.line_segment([Pos2::new(cx - 11.0, y + 11.0), Pos2::new(cx + 11.0, y - 11.0)], Stroke::new(2.0, col));
            }
            let lit = powered_left && *closed;
            p.text(Pos2::new(cx, y - 18.0), Align2::CENTER_CENTER, label, FontId::proportional(13.0), if lit { pal.wire_on } else { pal.text });
            right
        }
        Net::Box { label, closed } => {
            let y = rect.center().y;
            let r = Rect::from_center_size(rect.center(), Vec2::new(CELL_W - 12.0, 24.0));
            wire(p, Pos2::new(rect.left(), y), Pos2::new(r.left(), y), powered_left, env);
            let right = powered_left && *closed;
            wire(p, Pos2::new(r.right(), y), Pos2::new(rect.right(), y), right, env);
            p.rect_stroke(r, 3.0, Stroke::new(1.5, pal.part), egui::StrokeKind::Middle);
            p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(11.0), pal.text);
            right
        }
        Net::Ser(cs) => {
            let total: f32 = cs.iter().map(|c| size(c).0).sum();
            let scale = if total > 0.0 { rect.width() / total } else { 1.0 };
            let mut x = rect.left();
            let mut powered = powered_left;
            for c in cs {
                let w = size(c).0 * scale;
                let sub = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, rect.height()));
                powered = draw_net(p, c, sub, powered, env);
                x += w;
            }
            powered
        }
        Net::Par(cs) => {
            let total: f32 = cs.iter().map(|c| size(c).1).sum();
            let scale = if total > 0.0 { rect.height() / total } else { 1.0 };
            let mut y = rect.top();
            let inner_l = rect.left() + 10.0;
            let inner_r = rect.right() - 10.0;
            let mut any = false;
            let mut centres: Vec<f32> = Vec::new();
            let mut rights: Vec<bool> = Vec::new();
            for c in cs {
                let h = size(c).1 * scale;
                let sub = Rect::from_min_size(Pos2::new(inner_l, y), Vec2::new(inner_r - inner_l, h));
                let r = draw_net(p, c, sub, powered_left, env);
                any |= r;
                centres.push(sub.center().y);
                rights.push(r);
                y += h;
            }
            // Left and right vertical buses joining the branches.
            if let (Some(&first), Some(&last)) = (centres.first(), centres.last()) {
                wire(p, Pos2::new(rect.left(), rect.center().y), Pos2::new(inner_l, rect.center().y), powered_left, env);
                p.line_segment(
                    [Pos2::new(inner_l, first), Pos2::new(inner_l, last)],
                    Stroke::new(2.0, if powered_left { pal.wire_on } else { pal.wire }),
                );
                p.line_segment([Pos2::new(inner_r, first), Pos2::new(inner_r, last)], Stroke::new(2.0, if any { pal.wire_on } else { pal.wire }));
                wire(p, Pos2::new(inner_r, rect.center().y), Pos2::new(rect.right(), rect.center().y), any, env);
            }
            any
        }
    }
}

fn wire(p: &egui::Painter, a: Pos2, b: Pos2, on: bool, env: &Env) {
    p.line_segment([a, b], Stroke::new(if on { 2.6 } else { 2.0 }, if on { env.pal.wire_on } else { env.pal.wire }));
}

fn recept_text(t: &Trans) -> String {
    let mut s = t.cond.trim().to_string();
    if t.delay > 0 {
        let d = format!("t/{:.1}s", t.delay as f32 / 1000.0);
        if s.is_empty() {
            s = d;
        } else {
            s = format!("{s}·{d}");
        }
    }
    if s.is_empty() { "=1".into() } else { s }
}

fn edit_contacts(ui: &mut egui::Ui, l: &mut Ladder, pal: &crate::theme::Palette) {
    let mut remove = None;
    for (i, r) in l.rungs.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!("{}", i + 1));
            ui.add(egui::TextEdit::singleline(&mut r.cond).hint_text("(m+K1)·!p").desired_width(180.0));
            ui.label("→");
            kind_combo(ui, i, &mut r.out);
            if ui.small_button("✕").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        l.rungs.remove(i);
    }
    if ui.button("+ Peldaño").clicked() {
        l.rungs.push(Rung { cond: String::new(), out: Out::Coil(String::new()) });
    }
    ui.colored_label(pal.dim, "Contacto NA: S1 · Contacto NC: !S1 · Serie: · o yuxtapuesto · Paralelo: +");
}

fn kind_combo(ui: &mut egui::Ui, i: usize, out: &mut Out) {
    let label = match out {
        Out::Coil(_) => "Bobina",
        Out::Set(_) => "Set",
        Out::Reset(_) => "Reset",
        Out::TimerOn { .. } => "TON",
        Out::TimerOff { .. } => "TOF",
        Out::Counter { .. } => "CTU",
    };
    let name = out.signal().to_string();
    egui::ComboBox::from_id_salt(("out", i)).selected_text(label).width(84.0).show_ui(ui, |ui| {
        if ui.selectable_label(matches!(out, Out::Coil(_)), "Bobina").clicked() {
            *out = Out::Coil(name.clone());
        }
        if ui.selectable_label(matches!(out, Out::Set(_)), "Set").clicked() {
            *out = Out::Set(name.clone());
        }
        if ui.selectable_label(matches!(out, Out::Reset(_)), "Reset").clicked() {
            *out = Out::Reset(name.clone());
        }
        if ui.selectable_label(matches!(out, Out::TimerOn { .. }), "TON").clicked() {
            *out = Out::TimerOn { name: name.clone(), ms: 3000 };
        }
        if ui.selectable_label(matches!(out, Out::TimerOff { .. }), "TOF").clicked() {
            *out = Out::TimerOff { name: name.clone(), ms: 3000 };
        }
        if ui.selectable_label(matches!(out, Out::Counter { .. }), "CTU").clicked() {
            *out = Out::Counter { name: name.clone(), preset: 5, reset: String::new() };
        }
    });
    // The signal name and the extra numbers.
    match out {
        Out::Coil(s) | Out::Set(s) | Out::Reset(s) => {
            ui.add(egui::TextEdit::singleline(s).hint_text("K1").desired_width(52.0));
        }
        Out::TimerOn { name, ms } | Out::TimerOff { name, ms } => {
            ui.add(egui::TextEdit::singleline(name).hint_text("T1").desired_width(46.0));
            let mut secs = *ms as f32 / 1000.0;
            if ui.add(egui::DragValue::new(&mut secs).speed(0.1).range(0.1..=600.0).suffix(" s")).changed() {
                *ms = (secs * 1000.0) as u32;
            }
        }
        Out::Counter { name, preset, reset } => {
            ui.add(egui::TextEdit::singleline(name).hint_text("C1").desired_width(46.0));
            ui.add(egui::DragValue::new(preset).range(1..=9999));
            ui.label("reset");
            ui.add(egui::TextEdit::singleline(reset).hint_text("r").desired_width(40.0));
        }
    }
}

fn edit_grafcet(ui: &mut egui::Ui, l: &mut Ladder, pal: &crate::theme::Palette) {
    let g: &mut Grafcet = &mut l.grafcet;
    ui.label(egui::RichText::new("Etapas").strong());
    let mut rm_step = None;
    for (i, s) in g.steps.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label("Nº");
            ui.add(egui::DragValue::new(&mut s.id).range(0..=9));
            ui.checkbox(&mut s.initial, "inicial");
            ui.label("acciones");
            let mut acts = s.actions.join(" ");
            if ui.add(egui::TextEdit::singleline(&mut acts).hint_text("M A+").desired_width(120.0)).changed() {
                s.actions = acts.split_whitespace().map(|x| x.to_string()).collect();
            }
            if ui.small_button("✕").clicked() {
                rm_step = Some(i);
            }
        });
    }
    if let Some(i) = rm_step {
        g.steps.remove(i);
    }
    if ui.button("+ Etapa").clicked() {
        let id = (0..).find(|k| !g.steps.iter().any(|s| s.id == *k)).unwrap_or(0);
        let y = 60.0 + 116.0 * g.steps.len() as f32;
        g.steps.push(Step { id, initial: g.steps.is_empty(), actions: Vec::new(), pos: [160.0, y] });
    }
    ui.separator();
    ui.label(egui::RichText::new("Transiciones").strong());
    let mut rm_tr = None;
    for (i, t) in g.trans.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label("de");
            ids_edit(ui, ("up", i), &mut t.up);
            ui.label("a");
            ids_edit(ui, ("dn", i), &mut t.down);
            ui.label("si");
            ui.add(egui::TextEdit::singleline(&mut t.cond).hint_text("m").desired_width(90.0));
            let mut secs = t.delay as f32 / 1000.0;
            ui.label("t");
            if ui.add(egui::DragValue::new(&mut secs).speed(0.1).range(0.0..=600.0).suffix(" s")).changed() {
                t.delay = (secs * 1000.0) as u32;
            }
            if ui.small_button("✕").clicked() {
                rm_tr = Some(i);
            }
        });
    }
    if let Some(i) = rm_tr {
        g.trans.remove(i);
    }
    if ui.button("+ Transición").clicked() {
        g.trans.push(Trans { up: Vec::new(), down: Vec::new(), cond: String::new(), delay: 0 });
    }
    ui.colored_label(pal.dim, "Receptividad: entradas y Xn (etapa n activa). «t» añade la temporización desde que la etapa se activa.");
}

fn ids_edit(ui: &mut egui::Ui, id: (&str, usize), ids: &mut Vec<u32>) {
    let mut txt = ids.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",");
    if ui.add(egui::TextEdit::singleline(&mut txt).id_salt(id).desired_width(50.0)).changed() {
        *ids = txt.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).collect();
    }
}
