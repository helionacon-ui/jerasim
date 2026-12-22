//! The «Automatización» page: draws and runs a ladder diagram (diagrama de contactos) or a
//! GRAFCET. The user toggles the inputs and watches the contacts, coils and steps light up.

use crate::Env;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use jerasim_engine::Project;
use jerasim_engine::ladder::{Grafcet, Ladder, Mode, Out, Rung, Sim, Step, Trans};
use jerasim_engine::logic::{self, Expr};

/// What is selected in the GRAFCET editor.
#[derive(Default, Clone, Copy, PartialEq)]
enum GSel {
    #[default]
    None,
    Step(u32),
    Trans(usize),
}

/// A drag in progress on the ladder contact canvas.
#[derive(Clone, Copy, PartialEq)]
enum LadDrag {
    /// A fresh contact dragged from the palette (nc = normally closed).
    New(bool),
    /// An existing contact being moved: (rung, column, branch).
    Move(usize, usize, usize),
}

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
    /// GRAFCET editor: what is selected, and the step a new transition starts from.
    gsel: GSel,
    glink: Option<u32>,
    /// Ladder editor: the selected rung (its output is being edited) and the contact being staged.
    sel_rung: Option<usize>,
    stage: String,
    stage_nc: bool,
    /// Ladder contact canvas: the drag in progress, the selected contact, and whose name `stage`
    /// currently holds (so the rename field reloads when the selection changes).
    lad_drag: Option<LadDrag>,
    lad_sel: Option<(usize, usize, usize)>,
    stage_src: Option<(usize, usize, usize)>,
}

/// A contact: the signal name and whether it is normally-closed.
type Lit = (String, bool);

/// Parses a condition into series columns of parallel contacts. None for anything that is not a
/// plain series-of-parallels of single contacts (an «advanced» expression, kept as text).
fn cond_cols(cond: &str) -> Option<Vec<Vec<Lit>>> {
    if cond.trim().is_empty() {
        return Some(Vec::new());
    }
    let e = logic::parse(cond).ok()?;
    fn lit_of(e: &Expr) -> Option<Lit> {
        match e {
            Expr::Var(n) => Some((n.clone(), false)),
            Expr::Not(b) => match b.as_ref() {
                Expr::Var(n) => Some((n.clone(), true)),
                _ => None,
            },
            _ => None,
        }
    }
    fn ors(e: &Expr, out: &mut Vec<Lit>) -> bool {
        match e {
            Expr::Or(a, b) => ors(a, out) && ors(b, out),
            _ => match lit_of(e) {
                Some(l) => {
                    out.push(l);
                    true
                }
                None => false,
            },
        }
    }
    fn ands(e: &Expr, cols: &mut Vec<Vec<Lit>>) -> bool {
        match e {
            Expr::And(a, b) => ands(a, cols) && ands(b, cols),
            _ => {
                let mut c = Vec::new();
                if ors(e, &mut c) {
                    cols.push(c);
                    true
                } else {
                    false
                }
            }
        }
    }
    let mut cols = Vec::new();
    ands(&e, &mut cols).then_some(cols)
}

/// Writes series columns of parallel contacts back as a condition.
fn cols_cond(cols: &[Vec<Lit>]) -> String {
    let lit = |(n, nc): &Lit| if *nc { format!("!{n}") } else { n.clone() };
    cols.iter()
        .filter(|c| !c.is_empty())
        .map(|c| if c.len() == 1 { lit(&c[0]) } else { format!("({})", c.iter().map(lit).collect::<Vec<_>>().join("+")) })
        .collect::<Vec<_>>()
        .join("·")
}

impl LadderUi {
    pub fn reset(&mut self) {
        self.sim = None;
        self.running = false;
        self.last = None;
    }

    /// Desktop preview only: open the editor (JERASIM_EDIT).
    pub fn open_editor(&mut self) {
        self.editor = true;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        if self.speed == 0.0 {
            self.speed = 1.0;
        }
        if self.inputs_for != project.ladder.inputs {
            self.inputs_txt = project.ladder.inputs.join(" ");
            self.inputs_for = project.ladder.inputs.clone();
        }

        self.top_bar(ui, project, env);
        // The editing panels go here (top-level panels), not nested inside the central panel.
        if self.editor {
            match project.ladder.mode {
                Mode::Contacts => self.contacts_bar(ui, project, env),
                Mode::Grafcet => self.grafcet_toolbar(ui, project, env),
            }
        }
        self.input_bar(ui, project, env);

        // Rebuild the running state when the program changes (an edit, a new file, or a mode switch
        // that called reset()). This MUST run after the bars: top_bar's mode button calls reset()
        // (sim = None), and draw_contacts unwraps sim, so a stale None here froze the web tab.
        if self.sim.is_none() || self.built != project.ladder {
            self.sim = Some(Sim::new(&project.ladder));
            self.built = project.ladder.clone();
        }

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
            match project.ladder.mode {
                // Both canvases draw straight into the panel (no ScrollArea): a painter inside a
                // scroll area can loop relayout on the web and freeze the tab.
                Mode::Contacts if self.editor => self.contacts_canvas(ui, project, env),
                Mode::Contacts => self.draw_contacts(ui, project, env),
                Mode::Grafcet => self.grafcet_editor(ui, project, env),
            }
        });
    }

    fn top_bar(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        egui::Panel::top("lad_bar").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (m, name) in [(Mode::Contacts, "Ladder"), (Mode::Grafcet, "GRAFCET")] {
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
        // Never unwrap: if the sim is momentarily absent, skip this frame instead of panicking
        // (a panic freezes the whole web tab).
        let Some(sim) = self.sim.as_ref() else { return };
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
        let Some(sim) = self.sim.as_ref() else { return 0.0 };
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

    /// Interactive GRAFCET editor: tap the canvas to add steps, drag them, join two with a
    /// transition, and edit the selection. It also shows the live run (active steps light up).
    fn grafcet_editor(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &Env) {
        let pal = env.pal;
        let box_w = 46.0;
        let editing = self.editor;

        // Snapshot the run state (by step id, so it stays valid while steps are edited).
        let active: std::collections::HashMap<u32, bool> = {
            let sim = self.sim.as_ref();
            let g = &project.ladder.grafcet;
            g.steps.iter().enumerate().map(|(i, s)| (s.id, sim.map(|m| m.active(i)).unwrap_or(false))).collect()
        };
        let act = |id: u32| active.get(&id).copied().unwrap_or(false);
        let fireable: Vec<bool> = {
            let sim = self.sim.as_ref();
            let g = &project.ladder.grafcet;
            let get = |name: &str| -> bool {
                if let Some(id) = name.strip_prefix('X').and_then(|r| r.parse::<u32>().ok()) {
                    act(id)
                } else {
                    sim.map(|m| m.value(name)).unwrap_or(false)
                }
            };
            g.trans
                .iter()
                .map(|t| {
                    let up_ok = !t.up.is_empty() && t.up.iter().all(|u| act(*u));
                    let recept = t.cond.trim().is_empty() || logic::parse(&t.cond).map(|e| e.eval(&get)).unwrap_or(false);
                    up_ok && recept
                })
                .collect()
        };

        let g = &mut project.ladder.grafcet;
        let avail = ui.available_size();
        let (resp, p) = ui.allocate_painter(Vec2::new(avail.x.max(400.0), avail.y.max(260.0)), Sense::click_and_drag());
        let rect = resp.rect;
        let scr = |pos: [f32; 2]| Pos2::new(rect.left() + pos[0], rect.top() + pos[1]);

        if g.steps.is_empty() {
            let msg = if editing {
                "Pulsa «+ Etapa» o haz doble clic en el lienzo para crear la primera etapa (márcala «inicial»)."
            } else {
                "Aún no hay etapas. Pulsa «Editar» y «+ Etapa», o abre un ejemplo desde «Ejemplos»."
            };
            p.text(rect.center(), Align2::CENTER_CENTER, msg, FontId::proportional(14.0), pal.dim);
            return;
        }

        // Interaction: drag to move, click to select or to finish a transition.
        let mut clicked_item = false;
        if editing {
            let ids: Vec<u32> = g.steps.iter().map(|s| s.id).collect();
            for id in ids {
                let i = g.steps.iter().position(|s| s.id == id).unwrap();
                let r = Rect::from_center_size(scr(g.steps[i].pos), Vec2::splat(box_w));
                let ri = ui.interact(r, ui.scope_id().with(("gstep", id)), Sense::click_and_drag());
                if ri.dragged() {
                    let d = ri.drag_delta();
                    g.steps[i].pos[0] = (g.steps[i].pos[0] + d.x).max(6.0);
                    g.steps[i].pos[1] = (g.steps[i].pos[1] + d.y).max(6.0);
                    clicked_item = true;
                }
                if ri.clicked() {
                    clicked_item = true;
                    match self.glink.take() {
                        Some(from) if from != id => {
                            g.trans.push(Trans { up: vec![from], down: vec![id], cond: String::new(), delay: 0 });
                            self.gsel = GSel::Trans(g.trans.len() - 1);
                        }
                        _ => self.gsel = GSel::Step(id),
                    }
                }
            }
            // Transition bars (select).
            for j in 0..g.trans.len() {
                if let Some((_, _, bar, _, _)) = trans_geom(&g.trans[j], g, rect, box_w) {
                    let r = Rect::from_center_size(bar, Vec2::new(44.0, 24.0));
                    if ui.interact(r, ui.scope_id().with(("gtr", j)), Sense::click()).clicked() {
                        self.gsel = GSel::Trans(j);
                        clicked_item = true;
                    }
                }
            }
            // Double-click on an empty spot adds a step there (as well as the «+ Etapa» button).
            if resp.double_clicked() && !clicked_item && g.steps.len() < 10 {
                if let Some(p) = resp.interact_pointer_pos() {
                    let id = (0..10).find(|k| !g.steps.iter().any(|s| s.id == *k)).unwrap_or(0);
                    let pos = [(p.x - rect.left()).max(6.0), (p.y - rect.top()).max(6.0)];
                    let initial = g.steps.is_empty();
                    g.steps.push(Step { id, initial, actions: Vec::new(), pos });
                    self.gsel = GSel::Step(id);
                }
            } else if resp.clicked() && !clicked_item {
                self.gsel = GSel::None;
                self.glink = None;
            }
        }

        // Draw transitions.
        for (j, t) in g.trans.iter().enumerate() {
            let Some((up_pt, dn_pt, bar, backward, rx)) = trans_geom(t, g, rect, box_w) else { continue };
            let sel = self.gsel == GSel::Trans(j);
            let col = if sel {
                pal.accent
            } else if fireable.get(j).copied().unwrap_or(false) {
                pal.wire_on
            } else {
                pal.part
            };
            let s = Stroke::new(if sel { 3.0 } else { 2.0 }, col);
            if backward {
                // A loop: route it on the right so it does not cross the chain.
                p.line_segment([up_pt, Pos2::new(rx, up_pt.y)], s);
                p.line_segment([Pos2::new(rx, up_pt.y), Pos2::new(rx, dn_pt.y)], s);
                p.line_segment([Pos2::new(rx, dn_pt.y), dn_pt], s);
                p.line_segment([Pos2::new(bar.x - 9.0, bar.y), Pos2::new(bar.x + 9.0, bar.y)], Stroke::new(s.width + 1.0, col));
            } else {
                for u in &t.up {
                    if let Some(st) = g.steps.iter().find(|x| x.id == *u) {
                        let q = scr(st.pos);
                        p.line_segment([Pos2::new(q.x, q.y + box_w / 2.0), bar], s);
                    }
                }
                for d in &t.down {
                    if let Some(st) = g.steps.iter().find(|x| x.id == *d) {
                        let q = scr(st.pos);
                        p.line_segment([bar, Pos2::new(q.x, q.y - box_w / 2.0)], s);
                    }
                }
                p.line_segment([Pos2::new(bar.x - 13.0, bar.y), Pos2::new(bar.x + 13.0, bar.y)], Stroke::new(s.width + 1.0, col));
            }
            p.text(Pos2::new(bar.x + 16.0, bar.y), Align2::LEFT_CENTER, recept_text(t), FontId::proportional(13.0), pal.text);
        }

        // Draw steps.
        for st in &g.steps {
            let c = scr(st.pos);
            let r = Rect::from_center_size(c, Vec2::splat(box_w));
            let on = act(st.id);
            let sel = self.gsel == GSel::Step(st.id);
            p.rect_filled(r, 3.0, if on { pal.wire_on.gamma_multiply(0.30) } else { pal.panel });
            let outline = if sel {
                pal.accent
            } else if on {
                pal.wire_on
            } else {
                pal.part
            };
            p.rect_stroke(r, 3.0, Stroke::new(if sel { 3.0 } else { 2.0 }, outline), egui::StrokeKind::Middle);
            if st.initial {
                p.rect_stroke(r.expand(4.0), 4.0, Stroke::new(1.5, outline), egui::StrokeKind::Middle);
            }
            p.text(c, Align2::CENTER_CENTER, format!("{}", st.id), FontId::proportional(18.0), pal.text);
            if !st.actions.is_empty() {
                let ax = c.x + box_w / 2.0 + 10.0;
                let aw = 30.0 + 16.0 * st.actions.len() as f32;
                let ar = Rect::from_min_size(Pos2::new(ax, c.y - 14.0), Vec2::new(aw, 28.0));
                p.line_segment([Pos2::new(c.x + box_w / 2.0, c.y), Pos2::new(ax, c.y)], Stroke::new(2.0, pal.part));
                p.rect_stroke(ar, 3.0, Stroke::new(1.5, if on { pal.wire_on } else { pal.part }), egui::StrokeKind::Middle);
                p.text(ar.center(), Align2::CENTER_CENTER, st.actions.join(" "), FontId::proportional(13.0), if on { pal.wire_on } else { pal.text });
            }
        }

        // The pending transition hint.
        if let Some(from) = self.glink {
            p.text(
                Pos2::new(rect.left() + 10.0, rect.bottom() - 14.0),
                Align2::LEFT_CENTER,
                format!("Enlazando desde la etapa {from}: toca la etapa de destino."),
                FontId::proportional(13.0),
                pal.accent,
            );
        }
    }

    /// The GRAFCET editor's toolbar: add, connect, delete and edit the selection.
    fn grafcet_toolbar(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &Env) {
        let pal = env.pal;
        egui::Panel::bottom("gc_tools").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 6))).show(ui, |ui| {
            let g = &mut project.ladder.grafcet;
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(g.steps.len() < 10, egui::Button::new("+ Etapa")).clicked() {
                    let id = (0..10).find(|k| !g.steps.iter().any(|s| s.id == *k)).unwrap_or(0);
                    let k = g.steps.len();
                    let pos = [110.0 + 40.0 * (k % 4) as f32, 50.0 + 72.0 * (k % 6) as f32];
                    g.steps.push(Step { id, initial: g.steps.is_empty(), actions: Vec::new(), pos });
                    self.gsel = GSel::Step(id);
                }
                let linking = self.glink.is_some();
                let can_link = matches!(self.gsel, GSel::Step(_));
                if ui.add_enabled(can_link || linking, egui::Button::new(if linking { "Cancelar enlace" } else { "Transición…" })).clicked() {
                    self.glink = if linking {
                        None
                    } else if let GSel::Step(id) = self.gsel {
                        Some(id)
                    } else {
                        None
                    };
                }
                if ui.add_enabled(self.gsel != GSel::None, egui::Button::new("Borrar")).clicked() {
                    match self.gsel {
                        GSel::Step(id) => {
                            g.steps.retain(|s| s.id != id);
                            g.trans.retain(|t| !t.up.contains(&id) && !t.down.contains(&id));
                        }
                        GSel::Trans(j) if j < g.trans.len() => {
                            g.trans.remove(j);
                        }
                        _ => {}
                    }
                    self.gsel = GSel::None;
                    self.glink = None;
                }
                ui.separator();
                ui.label("Entradas:");
                if ui.add(egui::TextEdit::singleline(&mut self.inputs_txt).desired_width(150.0)).changed() {
                    let v: Vec<String> = self.inputs_txt.split_whitespace().map(|s| s.to_string()).collect();
                    project.ladder.inputs = v.clone();
                    self.inputs_for = v;
                }
            });
            // Properties of the selection.
            let g = &mut project.ladder.grafcet;
            match self.gsel {
                GSel::Step(id) => {
                    if let Some(s) = g.steps.iter_mut().find(|s| s.id == id) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("Etapa {id}:"));
                            ui.checkbox(&mut s.initial, "inicial");
                            ui.label("acciones");
                            let mut acts = s.actions.join(" ");
                            if ui.add(egui::TextEdit::singleline(&mut acts).hint_text("M A+").desired_width(150.0)).changed() {
                                s.actions = acts.split_whitespace().map(|x| x.to_string()).collect();
                            }
                        });
                    }
                }
                GSel::Trans(j) if j < g.trans.len() => {
                    let t = &mut g.trans[j];
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Receptividad:");
                        ui.add(egui::TextEdit::singleline(&mut t.cond).hint_text("m · X1").desired_width(150.0));
                        ui.label("t");
                        let mut secs = t.delay as f32 / 1000.0;
                        if ui.add(egui::DragValue::new(&mut secs).speed(0.1).range(0.0..=600.0).suffix(" s")).changed() {
                            t.delay = (secs * 1000.0) as u32;
                        }
                    });
                }
                _ => {
                    ui.label(
                        egui::RichText::new("Doble clic en el lienzo crea una etapa. Toca una etapa para seleccionarla, arrástrala para moverla; «Transición…» y luego otra etapa las une.")
                            .color(pal.dim)
                            .small(),
                    );
                }
            }
        });
    }

    // ---- The simple editor ----

    /// The drag-and-drop contact editor: a palette at the top (NA / NC / a trash zone), and the
    /// rungs below as a grid. Drag a palette contact onto a rung to add it; drag a placed contact
    /// to move it (or onto the trash to remove it); tap one to select it for renaming.
    fn contacts_canvas(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &Env) {
        let pal = env.pal;
        let (cw, ch, px, py) = (CELL_W, 44.0_f32, CELL_W + 22.0, 44.0_f32 + 14.0);
        let pal_h = 56.0_f32;

        let avail = ui.available_size();
        let (resp, p) = ui.allocate_painter(Vec2::new(avail.x.max(460.0), avail.y.max(320.0)), Sense::click_and_drag());
        let rect = resp.rect;
        let top0 = rect.top() + pal_h;
        let x0 = rect.left() + 46.0;
        let rail_l = rect.left() + 34.0;

        // --- palette ---
        let na_c = Pos2::new(rect.left() + 64.0, rect.top() + 26.0);
        let nc_c = Pos2::new(rect.left() + 150.0, rect.top() + 26.0);
        let trash = Rect::from_center_size(Pos2::new(rect.right() - 86.0, rect.top() + 26.0), Vec2::new(150.0, 40.0));
        p.text(Pos2::new(rect.left() + 8.0, rect.top() + 8.0), Align2::LEFT_TOP, "Arrastra:", FontId::proportional(12.0), pal.dim);
        contact_glyph(&p, na_c, "NA", false, pal.part, pal.text, false);
        contact_glyph(&p, nc_c, "NC", true, pal.part, pal.text, false);
        p.rect_stroke(trash, 4.0, Stroke::new(1.5, pal.dim), egui::StrokeKind::Middle);
        p.text(trash.center(), Align2::CENTER_CENTER, "Soltar aquí: borrar", FontId::proportional(12.0), pal.dim);
        p.line_segment([Pos2::new(rect.left() + 6.0, top0 - 4.0), Pos2::new(rect.right() - 6.0, top0 - 4.0)], Stroke::new(1.0, pal.dim));

        // --- layout the rungs (owned, so we can mutate the model afterwards) ---
        struct Cell {
            r: Rect,
            rung: usize,
            col: usize,
            branch: usize,
        }
        let mut cells: Vec<Cell> = Vec::new();
        let mut outs: Vec<(usize, Rect)> = Vec::new();
        let lane_h = |rows: usize| rows as f32 * py + 20.0;

        if project.ladder.rungs.is_empty() {
            p.text(
                Pos2::new(rect.center().x, top0 + 40.0),
                Align2::CENTER_CENTER,
                "Pulsa «+ Peldaño» abajo y luego arrastra un contacto aquí.",
                FontId::proportional(14.0),
                pal.dim,
            );
        }

        let mut y = top0 + 6.0;
        let mut y_end = y;
        for (i, rung) in project.ladder.rungs.iter().enumerate() {
            let cols = cond_cols(&rung.cond);
            let rows = cols.as_ref().map(|c| c.iter().map(|x| x.len()).max().unwrap_or(1).max(1)).unwrap_or(1);
            let ncols = cols.as_ref().map(|c| c.len()).unwrap_or(0);
            let h = lane_h(rows);
            let mid = y + 18.0 + ch / 2.0;
            // rails + main line
            p.text(Pos2::new(rect.left() + 6.0, y + 4.0), Align2::LEFT_TOP, format!("{}", i + 1), FontId::proportional(12.0), pal.dim);
            let out_x = x0 + ncols as f32 * px + 20.0;
            let right_rail = out_x + 90.0;
            p.line_segment([Pos2::new(rail_l, y + 4.0), Pos2::new(rail_l, y + h - 4.0)], Stroke::new(2.0, pal.part));
            p.line_segment([Pos2::new(right_rail, y + 4.0), Pos2::new(right_rail, y + h - 4.0)], Stroke::new(2.0, pal.part));
            p.line_segment([Pos2::new(rail_l, mid), Pos2::new(x0, mid)], Stroke::new(2.0, pal.wire));
            match &cols {
                Some(cols) => {
                    for (ci, col) in cols.iter().enumerate() {
                        let cx = x0 + ci as f32 * px + cw / 2.0;
                        let x_in = cx - px / 2.0 + 4.0;
                        let x_out = cx + px / 2.0 - 4.0;
                        if col.len() > 1 {
                            let y_top = y + 18.0 + ch / 2.0;
                            let y_bot = y + 18.0 + (col.len() - 1) as f32 * py + ch / 2.0;
                            p.line_segment([Pos2::new(x_in, y_top), Pos2::new(x_in, y_bot)], Stroke::new(2.0, pal.wire));
                            p.line_segment([Pos2::new(x_out, y_top), Pos2::new(x_out, y_bot)], Stroke::new(2.0, pal.wire));
                        }
                        for (bi, (name, nc)) in col.iter().enumerate() {
                            let cy = y + 18.0 + bi as f32 * py + ch / 2.0;
                            p.line_segment([Pos2::new(x_in, cy), Pos2::new(cx - 9.0, cy)], Stroke::new(2.0, pal.wire));
                            p.line_segment([Pos2::new(cx + 9.0, cy), Pos2::new(x_out, cy)], Stroke::new(2.0, pal.wire));
                            let sel = self.lad_sel == Some((i, ci, bi));
                            contact_glyph(&p, Pos2::new(cx, cy), name, *nc, pal.part, pal.text, sel);
                            cells.push(Cell { r: Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(cw, ch)), rung: i, col: ci, branch: bi });
                        }
                        // wire on to the next column (or to the output)
                        p.line_segment([Pos2::new(x_out, mid), Pos2::new(x_in + px, mid)], Stroke::new(2.0, pal.wire));
                    }
                }
                None => {
                    let r = Rect::from_center_size(Pos2::new(x0 + 60.0, mid), Vec2::new(120.0, 26.0));
                    p.rect_stroke(r, 3.0, Stroke::new(1.5, pal.dim), egui::StrokeKind::Middle);
                    p.text(r.center(), Align2::CENTER_CENTER, &rung.cond, FontId::proportional(11.0), pal.dim);
                }
            }
            // output coil/timer/counter
            p.line_segment(
                [Pos2::new(x0 + ncols as f32 * px - (px - cw) / 2.0 - 4.0 + (px - cw), mid), Pos2::new(out_x - 22.0, mid)],
                Stroke::new(2.0, pal.wire),
            );
            let reach = self.draw_coil(&p, Pos2::new(out_x, mid), &rung.out, false, env);
            p.line_segment([Pos2::new(out_x + reach, mid), Pos2::new(right_rail, mid)], Stroke::new(2.0, pal.wire));
            let obox = Rect::from_center_size(Pos2::new(out_x, mid), Vec2::new(70.0, ch));
            if self.sel_rung == Some(i) {
                p.rect_stroke(obox.expand(2.0), 4.0, Stroke::new(2.0, pal.accent), egui::StrokeKind::Middle);
            }
            outs.push((i, obox));
            y += h + 6.0;
            y_end = y;
        }
        let _ = y_end;

        // --- interaction ---
        let ptr = resp.interact_pointer_pos().or_else(|| resp.hover_pos());
        if resp.drag_started()
            && let Some(pp) = ptr
        {
            self.lad_drag = if (na_c - pp).length() < 26.0 {
                Some(LadDrag::New(false))
            } else if (nc_c - pp).length() < 26.0 {
                Some(LadDrag::New(true))
            } else {
                cells.iter().find(|c| c.r.contains(pp)).map(|c| LadDrag::Move(c.rung, c.col, c.branch))
            };
        }
        // ghost under the pointer while dragging
        if resp.dragged()
            && let (Some(drag), Some(pp)) = (self.lad_drag, ptr)
        {
            let (nc, name) = match drag {
                LadDrag::New(nc) => (nc, "".to_string()),
                LadDrag::Move(r, c, b) => cond_cols(&project.ladder.rungs[r].cond)
                    .and_then(|cols| cols.get(c).and_then(|col| col.get(b)).cloned())
                    .map(|(n, nc)| (nc, n))
                    .unwrap_or((false, String::new())),
            };
            contact_glyph(&p, pp, &name, nc, pal.accent, pal.accent, false);
        }
        if resp.drag_stopped()
            && let (Some(drag), Some(pp)) = (self.lad_drag.take(), ptr)
        {
            self.apply_drop(&mut project.ladder, drag, pp, trash, top0, x0, px, cw, py);
        }
        if resp.clicked()
            && let Some(pp) = ptr
        {
            if let Some(c) = cells.iter().find(|c| c.r.contains(pp)) {
                self.lad_sel = Some((c.rung, c.col, c.branch));
                self.sel_rung = None;
            } else if let Some((i, _)) = outs.iter().find(|(_, r)| r.contains(pp)) {
                self.sel_rung = Some(*i);
                self.lad_sel = None;
            } else {
                self.lad_sel = None;
                self.sel_rung = None;
            }
        }
    }

    /// Applies a finished drag: a new contact, a move, or a delete (dropped on the trash or off the
    /// grid). Geometry constants match `contacts_canvas` so the drop lands where the user sees it.
    #[allow(clippy::too_many_arguments)]
    fn apply_drop(&mut self, l: &mut Ladder, drag: LadDrag, pp: Pos2, trash: Rect, top0: f32, x0: f32, px: f32, cw: f32, py: f32) {
        // A contact being moved is first lifted out of its place.
        let carried: Option<Lit> = match drag {
            LadDrag::New(nc) => Some((if self.stage.trim().is_empty() { "x".to_string() } else { self.stage.trim().to_string() }, nc)),
            LadDrag::Move(r, c, b) => {
                let mut cols = cond_cols(&l.rungs[r].cond).unwrap_or_default();
                let lit = (c < cols.len() && b < cols[c].len()).then(|| cols[c].remove(b));
                if let Some(col) = cols.get(c)
                    && col.is_empty()
                {
                    cols.remove(c);
                }
                l.rungs[r].cond = cols_cond(&cols);
                lit
            }
        };
        let Some(lit) = carried else { return };
        // Dropped on the trash or above the grid: it is simply gone (for a move) or never placed.
        if trash.contains(pp) || pp.y < top0 {
            self.lad_sel = None;
            return;
        }
        // Find the target rung and whether the drop is on a column (parallel) or between (series).
        let lane_h = |rows: usize| rows as f32 * py + 20.0;
        let mut y = top0 + 6.0;
        for i in 0..l.rungs.len() {
            let cols0 = cond_cols(&l.rungs[i].cond);
            let rows = cols0.as_ref().map(|c| c.iter().map(|x| x.len()).max().unwrap_or(1).max(1)).unwrap_or(1);
            let h = lane_h(rows);
            if pp.y >= y && pp.y < y + h {
                let Some(mut cols) = cols0 else { return };
                let ncols = cols.len();
                let rel = pp.x - x0;
                let band = (rel / px).floor() as isize;
                let placed = if ncols == 0 {
                    cols.push(vec![lit]);
                    (0usize, 0usize)
                } else if band >= 0 && (band as usize) < ncols && pp.x <= x0 + band as f32 * px + cw {
                    // On a column -> parallel branch
                    let col = band as usize;
                    let branch = (((pp.y - (y + 18.0)) / py).floor().max(0.0) as usize).min(cols[col].len());
                    cols[col].insert(branch, lit);
                    (col, branch)
                } else {
                    // Between columns -> new series column
                    let at = if band < 0 { 0 } else { ((rel + px / 2.0) / px).floor().max(0.0) as usize }.min(ncols);
                    cols.insert(at, vec![lit]);
                    (at, 0)
                };
                l.rungs[i].cond = cols_cond(&cols);
                self.lad_sel = Some((i, placed.0, placed.1));
                self.sel_rung = None;
                return;
            }
            y += h + 6.0;
        }
        // Below the last rung: drop ignored (for a move, the lift already removed it).
        self.lad_sel = None;
    }

    /// The bottom bar for the contact editor: inputs, add a rung, and the properties of whatever is
    /// selected (a contact to rename, or a rung's output).
    fn contacts_bar(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &Env) {
        let pal = env.pal;
        egui::Panel::bottom("lad_edit").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::same(8))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Entradas:");
                if ui.add(egui::TextEdit::singleline(&mut self.inputs_txt).desired_width(160.0)).changed() {
                    let v: Vec<String> = self.inputs_txt.split_whitespace().map(|s| s.to_string()).collect();
                    project.ladder.inputs = v.clone();
                    self.inputs_for = v;
                }
                ui.separator();
                if ui.button("+ Peldaño").clicked() {
                    project.ladder.rungs.push(Rung { cond: String::new(), out: Out::Coil(String::new()) });
                    self.lad_sel = None;
                    self.sel_rung = Some(project.ladder.rungs.len() - 1);
                }
                if ui.button("Borrar peldaño").on_hover_text("Borra el peldaño seleccionado").clicked()
                    && let Some(i) = self.sel_rung
                    && i < project.ladder.rungs.len()
                {
                    project.ladder.rungs.remove(i);
                    self.sel_rung = None;
                    self.lad_sel = None;
                }
            });
            ui.separator();
            // Properties of the current selection.
            if let Some((r, c, b)) = self.lad_sel {
                let valid = cond_cols(&project.ladder.rungs.get(r).map(|x| x.cond.clone()).unwrap_or_default())
                    .map(|cols| c < cols.len() && b < cols[c].len())
                    .unwrap_or(false);
                if valid {
                    if self.stage_src != Some((r, c, b)) {
                        let cols = cond_cols(&project.ladder.rungs[r].cond).unwrap();
                        self.stage = cols[c][b].0.clone();
                        self.stage_nc = cols[c][b].1;
                        self.stage_src = Some((r, c, b));
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Contacto (peldaño {}):", r + 1));
                        let mut changed = ui.add(egui::TextEdit::singleline(&mut self.stage).hint_text("señal").desired_width(70.0)).changed();
                        changed |= ui.selectable_value(&mut self.stage_nc, false, "NA").on_hover_text("Abierto").clicked();
                        changed |= ui.selectable_value(&mut self.stage_nc, true, "NC").on_hover_text("Cerrado").clicked();
                        if changed {
                            let name = self.stage.trim();
                            let mut cols = cond_cols(&project.ladder.rungs[r].cond).unwrap();
                            cols[c][b] = (if name.is_empty() { "x".into() } else { name.to_string() }, self.stage_nc);
                            project.ladder.rungs[r].cond = cols_cond(&cols);
                        }
                        if ui.button("Borrar contacto").clicked() {
                            let mut cols = cond_cols(&project.ladder.rungs[r].cond).unwrap();
                            cols[c].remove(b);
                            if cols[c].is_empty() {
                                cols.remove(c);
                            }
                            project.ladder.rungs[r].cond = cols_cond(&cols);
                            self.lad_sel = None;
                            self.stage_src = None;
                        }
                    });
                } else {
                    self.lad_sel = None;
                }
            } else if let Some(i) = self.sel_rung.filter(|i| *i < project.ladder.rungs.len()) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Salida del peldaño {}:", i + 1));
                    kind_combo(ui, i, &mut project.ladder.rungs[i].out);
                });
            } else {
                ui.colored_label(
                    pal.dim,
                    "Arrastra «NA» o «NC» a un peldaño para añadir un contacto. Toca un contacto para renombrarlo o cambiarlo; arrástralo a «borrar». Toca la bobina de la derecha para elegir la salida.",
                );
            }
        });
    }
}

/// Draws a contact symbol centred at `c`: two bars, plus a slash for a normally-closed one, with
/// the signal name above. `sel` rings it when selected.
fn contact_glyph(p: &egui::Painter, c: Pos2, name: &str, nc: bool, line: Color32, text: Color32, sel: bool) {
    if sel {
        p.rect_stroke(Rect::from_center_size(c, Vec2::new(40.0, 30.0)), 4.0, Stroke::new(2.0, text), egui::StrokeKind::Middle);
    }
    let s = Stroke::new(2.2, line);
    p.line_segment([Pos2::new(c.x - 9.0, c.y - 11.0), Pos2::new(c.x - 9.0, c.y + 11.0)], s);
    p.line_segment([Pos2::new(c.x + 9.0, c.y - 11.0), Pos2::new(c.x + 9.0, c.y + 11.0)], s);
    if nc {
        p.line_segment([Pos2::new(c.x - 11.0, c.y + 11.0), Pos2::new(c.x + 11.0, c.y - 11.0)], s);
    }
    if !name.is_empty() {
        p.text(Pos2::new(c.x, c.y - 18.0), Align2::CENTER_CENTER, name, FontId::proportional(13.0), text);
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

/// Screen geometry of a transition: representative upstream point (bottom of the lowest up step),
/// downstream point (top of the highest down step), the bar centre, whether it runs upward (a
/// loop, routed on the right), and that right-side x. None if a step is missing.
fn trans_geom(t: &Trans, g: &Grafcet, rect: Rect, box_w: f32) -> Option<(Pos2, Pos2, Pos2, bool, f32)> {
    let scr = |pos: [f32; 2]| Pos2::new(rect.left() + pos[0], rect.top() + pos[1]);
    let ups: Vec<Pos2> = t.up.iter().filter_map(|u| g.steps.iter().find(|s| s.id == *u)).map(|s| scr(s.pos)).collect();
    let downs: Vec<Pos2> = t.down.iter().filter_map(|d| g.steps.iter().find(|s| s.id == *d)).map(|s| scr(s.pos)).collect();
    if ups.is_empty() || downs.is_empty() {
        return None;
    }
    let up_x = ups.iter().map(|q| q.x).sum::<f32>() / ups.len() as f32;
    let dn_x = downs.iter().map(|q| q.x).sum::<f32>() / downs.len() as f32;
    let up_pt = Pos2::new(up_x, ups.iter().map(|q| q.y).fold(f32::MIN, f32::max) + box_w / 2.0);
    let dn_pt = Pos2::new(dn_x, downs.iter().map(|q| q.y).fold(f32::MAX, f32::min) - box_w / 2.0);
    let backward = dn_pt.y <= up_pt.y;
    let (bar, rx) = if backward {
        // Clear of the step boxes and their action boxes to the right.
        let rx = up_x.max(dn_x) + 128.0;
        (Pos2::new(rx, (up_pt.y + dn_pt.y) / 2.0), rx)
    } else {
        (Pos2::new((up_x + dn_x) / 2.0, (up_pt.y + dn_pt.y) / 2.0), 0.0)
    };
    Some((up_pt, dn_pt, bar, backward, rx))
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
