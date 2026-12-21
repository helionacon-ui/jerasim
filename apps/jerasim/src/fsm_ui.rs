//! The state-machine page: the diagram to draw by touch, its table, a run over an input
//! sequence and the design (codes, flip-flop equations with their maps, the circuit).

use crate::Env;
use crate::kmap_ui;
use crate::view::{self, View};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use jerasim_engine::fsm::{Encoding, FlipFlop, Fsm, Kind, Transition};
use jerasim_engine::logic::{self, Val};
use jerasim_engine::{KmapDoc, Project, Tool};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Sub {
    #[default]
    Diagram,
    Table,
    Run,
    Design,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Sel {
    #[default]
    None,
    State(usize),
    /// Every transition from one state to another.
    Pair(usize, usize),
}

pub struct FsmUi {
    sub: Sub,
    view: View,
    sel: Sel,
    /// A new transition is being drawn from this state: the next state touched is its end.
    linking: Option<usize>,
    seq: String,
    encoding: Encoding,
    flip_flop: FlipFlop,
    inputs_txt: String,
    outputs_txt: String,
    names_for: (Vec<String>, Vec<String>),
    pub fit: bool,
}

impl Default for FsmUi {
    fn default() -> Self {
        FsmUi {
            sub: Sub::Diagram,
            view: View::default(),
            sel: Sel::None,
            linking: None,
            seq: "1 0 1 0 1 1 0 1".into(),
            encoding: Encoding::Binary,
            flip_flop: FlipFlop::D,
            inputs_txt: String::new(),
            outputs_txt: String::new(),
            names_for: (Vec::new(), Vec::new()),
            fit: true,
        }
    }
}

/// `s` cut or filled with `fill` to `n` characters.
fn sized(s: &str, n: usize, fill: char) -> String {
    let mut v: Vec<char> = s.chars().take(n).collect();
    v.resize(n, fill);
    v.into_iter().collect()
}

/// Only the characters a pattern may have.
fn pattern(s: &str, n: usize, allow_dash: bool) -> String {
    s.chars().map(|c| if c == 'x' || c == 'X' { '-' } else { c }).filter(|c| matches!(c, '0' | '1') || (allow_dash && *c == '-')).take(n).collect()
}

fn names(text: &str) -> Vec<String> {
    text.split([' ', ',']).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

fn arrow(painter: &egui::Painter, tip: Pos2, dir: Vec2, color: Color32, size: f32) {
    let d = dir.normalized();
    let n = Vec2::new(-d.y, d.x);
    painter.add(egui::Shape::convex_polygon(vec![tip, tip - d * size + n * size * 0.45, tip - d * size - n * size * 0.45], color, Stroke::NONE));
}

impl FsmUi {
    /// Opens one of the inner pages by name (the desktop preview uses it).
    pub fn open_sub(&mut self, name: &str) {
        self.sub = match name {
            "tabla" => Sub::Table,
            "simular" => Sub::Run,
            "diseño" | "circuito" => Sub::Design,
            _ => Sub::Diagram,
        };
    }

    /// Replaces the project's circuit with the one of the design chosen. False if it can't be made.
    pub fn generate(&self, project: &mut Project) -> bool {
        match project.fsm.synthesize(self.encoding, self.flip_flop) {
            Ok(s) => {
                project.circuit = s.to_circuit(&project.fsm);
                true
            }
            Err(_) => false,
        }
    }

    pub fn reset(&mut self) {
        self.sel = Sel::None;
        self.linking = None;
        self.fit = true;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        let fsm = &mut project.fsm;
        if self.names_for != (fsm.inputs.clone(), fsm.outputs.clone()) {
            self.inputs_txt = fsm.inputs.join(" ");
            self.outputs_txt = fsm.outputs.join(" ");
            self.names_for = (fsm.inputs.clone(), fsm.outputs.clone());
        }
        egui::Panel::top("fsm_bar").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (s, name) in [(Sub::Diagram, "Diagrama"), (Sub::Table, "Tabla"), (Sub::Run, "Simular"), (Sub::Design, "Diseño")] {
                    if ui.selectable_label(self.sub == s, name).clicked() {
                        self.sub = s;
                    }
                }
                ui.separator();
                for (k, name) in [(Kind::Moore, "Moore"), (Kind::Mealy, "Mealy")] {
                    if ui.selectable_label(fsm.kind == k, name).clicked() && fsm.kind != k {
                        *fsm = if k == Kind::Mealy { fsm.to_mealy() } else { fsm.to_moore() };
                        self.reset();
                        *env.say = Some((
                            if k == Kind::Mealy {
                                "Convertida a Mealy: cada transición da la salida del estado al que llega".into()
                            } else {
                                "Convertida a Moore: un estado por cada salida con la que se llega".into()
                            },
                            false,
                        ));
                    }
                }
                ui.separator();
                ui.label("Entradas:");
                if ui.add(egui::TextEdit::singleline(&mut self.inputs_txt).desired_width(70.0)).changed() {
                    let v = names(&self.inputs_txt);
                    let mut u = v.clone();
                    u.sort();
                    u.dedup();
                    if v.len() <= 4 && u.len() == v.len() {
                        for t in &mut fsm.transitions {
                            t.input = sized(&t.input, v.len(), '-');
                        }
                        fsm.inputs = v;
                        self.names_for.0 = fsm.inputs.clone();
                    }
                }
                ui.label("Salidas:");
                if ui.add(egui::TextEdit::singleline(&mut self.outputs_txt).desired_width(70.0)).changed() {
                    let v = names(&self.outputs_txt);
                    let mut u = v.clone();
                    u.sort();
                    u.dedup();
                    if !v.is_empty() && v.len() <= 6 && u.len() == v.len() {
                        for t in &mut fsm.transitions {
                            if fsm.kind == Kind::Mealy {
                                t.output = sized(&t.output, v.len(), '0');
                            }
                        }
                        for s in &mut fsm.states {
                            if fsm.kind == Kind::Moore {
                                s.output = sized(&s.output, v.len(), '0');
                            }
                        }
                        fsm.outputs = v;
                        self.names_for.1 = fsm.outputs.clone();
                    }
                }
            });
        });
        match self.sub {
            Sub::Diagram => self.diagram(ui, fsm, env),
            Sub::Table => Self::table(ui, fsm, env),
            Sub::Run => self.run(ui, fsm, env),
            Sub::Design => self.design(ui, project, env),
        }
    }

    fn diagram(&mut self, ui: &mut egui::Ui, fsm: &mut Fsm, env: &mut Env) {
        let pal = env.pal;
        // The strip for what is selected.
        egui::Panel::bottom("fsm_props").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 6))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("+ Estado").clicked() {
                    let mut pos = self.view.centre(ui.ctx().content_rect());
                    pos[0] += 30.0 * (fsm.states.len() % 5) as f32 - 60.0;
                    pos[1] += 30.0 * (fsm.states.len() % 4) as f32 - 120.0;
                    let i = fsm.add_state(pos);
                    self.sel = Sel::State(i);
                }
                if ui.button("Encajar").clicked() {
                    self.fit = true;
                }
                if ui.button("Reducir estados").clicked() {
                    let before = fsm.states.len();
                    let (smaller, _) = fsm.reduce();
                    if smaller.states.len() < before {
                        *env.say = Some((format!("De {before} estados a {}: se han unido los equivalentes", smaller.states.len()), false));
                        *fsm = smaller;
                        self.reset();
                    } else {
                        *env.say = Some(("No hay estados equivalentes: ya es mínima".into(), false));
                    }
                }
                ui.separator();
                if let Some(from) = self.linking {
                    ui.colored_label(
                        pal.accent,
                        format!(
                            "Toca el estado de destino de la transición desde {} (el mismo para un lazo)",
                            fsm.states.get(from).map(|s| s.name.as_str()).unwrap_or("")
                        ),
                    );
                    if ui.button("Cancelar").clicked() {
                        self.linking = None;
                    }
                    return;
                }
                match self.sel {
                    Sel::None => {
                        ui.label(RichText::new("Toca un estado para editarlo o arrástralo para moverlo.").color(pal.dim));
                    }
                    Sel::State(i) if i < fsm.states.len() => {
                        let moore = fsm.kind == Kind::Moore;
                        let outs = fsm.outputs.len();
                        ui.label("Nombre:");
                        ui.add(egui::TextEdit::singleline(&mut fsm.states[i].name).desired_width(60.0));
                        if moore {
                            ui.label(format!("Salida ({}):", fsm.outputs.join("")));
                            let mut o = fsm.states[i].output.clone();
                            if ui.add(egui::TextEdit::singleline(&mut o).desired_width(50.0)).changed() {
                                fsm.states[i].output = pattern(&o, outs, true);
                            }
                        }
                        if ui.button("Nueva transición desde aquí").clicked() {
                            self.linking = Some(i);
                        }
                        if ui.selectable_label(fsm.initial == i, "Inicial").clicked() {
                            fsm.initial = i;
                        }
                        if ui.button("Borrar").clicked() {
                            fsm.remove_state(i);
                            self.sel = Sel::None;
                        }
                    }
                    Sel::Pair(a, b) => {
                        let (k, outs, mealy) = (fsm.inputs.len(), fsm.outputs.len(), fsm.kind == Kind::Mealy);
                        let label = format!(
                            "De {} a {}:",
                            fsm.states.get(a).map(|s| s.name.as_str()).unwrap_or(""),
                            fsm.states.get(b).map(|s| s.name.as_str()).unwrap_or("")
                        );
                        ui.label(RichText::new(label).strong());
                        let mut remove = None;
                        for (ti, t) in fsm.transitions.iter_mut().enumerate().filter(|(_, t)| t.from == a && t.to == b) {
                            if k > 0 {
                                ui.label("entrada");
                                let mut s = t.input.clone();
                                if ui.add(egui::TextEdit::singleline(&mut s).desired_width(16.0 + 10.0 * k as f32)).changed() {
                                    t.input = pattern(&s, k, true);
                                }
                            }
                            if mealy {
                                ui.label("/ salida");
                                let mut s = t.output.clone();
                                if ui.add(egui::TextEdit::singleline(&mut s).desired_width(16.0 + 10.0 * outs as f32)).changed() {
                                    t.output = pattern(&s, outs, true);
                                }
                            }
                            if ui.button("✖").on_hover_text("Borrar esta transición").clicked() {
                                remove = Some(ti);
                            }
                            ui.separator();
                        }
                        if let Some(ti) = remove {
                            fsm.transitions.remove(ti);
                        }
                        if !fsm.transitions.iter().any(|t| t.from == a && t.to == b) {
                            self.sel = Sel::None;
                        }
                        if k > 0 {
                            ui.label(RichText::new("«-» vale para 0 y 1").color(pal.dim).small());
                        }
                    }
                    _ => self.sel = Sel::None,
                }
            });
        });

        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.canvas)).show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            let bg = ui.interact(rect, ui.scope_id().with("fsm_bg"), Sense::click_and_drag());
            if self.fit && !fsm.states.is_empty() {
                let mut content = Rect::NOTHING;
                for s in &fsm.states {
                    content.extend_with(Pos2::new(s.pos[0], s.pos[1]));
                }
                self.view.fit(rect, content.expand(70.0));
            }
            self.fit = false;
            self.view.handle_zoom(ui, rect);
            if bg.dragged() {
                self.view.pan += bg.drag_delta();
            }
            if bg.clicked() {
                self.sel = Sel::None;
            }
            let painter = ui.painter_at(rect);
            view::grid(&painter, rect, &self.view, pal.grid, env.skin == crate::theme::Skin::Banco);
            let z = self.view.zoom;
            let r = 32.0 * z;
            let view = self.view;
            let at = |p: [f32; 2]| view.screen(rect.min, p);
            let font = FontId::proportional(14.0 * z.max(0.7));

            // Transitions, one arrow for each pair of states.
            let mut pairs: Vec<(usize, usize)> = Vec::new();
            for t in &fsm.transitions {
                if !pairs.contains(&(t.from, t.to)) && t.from < fsm.states.len() && t.to < fsm.states.len() {
                    pairs.push((t.from, t.to));
                }
            }
            let mut picked_pair = None;
            for &(a, b) in &pairs {
                let texts: Vec<String> = fsm
                    .transitions
                    .iter()
                    .filter(|t| t.from == a && t.to == b)
                    .map(|t| {
                        let i = if fsm.inputs.is_empty() { "·".to_string() } else { t.input.clone() };
                        if fsm.kind == Kind::Mealy { format!("{i}/{}", t.output) } else { i }
                    })
                    .collect();
                let text = texts.join(", ");
                let selected = self.sel == Sel::Pair(a, b);
                let color = if selected { pal.accent } else { pal.part };
                let stroke = Stroke::new(if selected { 2.4 } else { 1.6 }, color);
                let label_at = if a == b {
                    let c = at(fsm.states[a].pos) - Vec2::new(0.0, r + 13.0 * z);
                    painter.circle_stroke(c, 17.0 * z, stroke);
                    arrow(&painter, at(fsm.states[a].pos) + Vec2::new(11.0 * z, -r * 0.94), Vec2::new(-0.35, 1.0), color, 10.0 * z);
                    c - Vec2::new(0.0, 17.0 * z + 11.0)
                } else {
                    let (p, q) = (at(fsm.states[a].pos), at(fsm.states[b].pos));
                    let d = (q - p).normalized();
                    let nrm = Vec2::new(-d.y, d.x);
                    let bend = if pairs.contains(&(b, a)) { 26.0 * z } else { 0.0 };
                    let mid = p + (q - p) / 2.0 + nrm * bend * 1.6;
                    let start = p + (mid - p).normalized() * r;
                    let end = q + (mid - q).normalized() * r;
                    painter.add(egui::epaint::QuadraticBezierShape::from_points_stroke([start, mid, end], false, Color32::TRANSPARENT, stroke));
                    arrow(&painter, end, end - mid, color, 10.0 * z);
                    p + (q - p) * 0.36 + nrm * (bend * 0.7 + 12.0)
                };
                let galley = painter.layout_no_wrap(text, font.clone(), color);
                let lr = Rect::from_center_size(label_at, galley.size() + Vec2::new(10.0, 6.0));
                painter.rect_filled(lr, 4.0, pal.canvas.gamma_multiply(0.92));
                painter.galley(lr.center() - galley.size() / 2.0, galley, color);
                let hit = ui.interact(lr.expand(6.0), ui.scope_id().with(("fsm_tr", a, b)), Sense::click());
                if hit.clicked() {
                    picked_pair = Some((a, b));
                }
            }
            if let Some((a, b)) = picked_pair {
                self.sel = Sel::Pair(a, b);
                self.linking = None;
            }

            // States.
            let mut link_to = None;
            for i in 0..fsm.states.len() {
                let c = at(fsm.states[i].pos);
                let resp = ui.interact(Rect::from_center_size(c, Vec2::splat(2.0 * r)), ui.scope_id().with(("fsm_st", i)), Sense::click_and_drag());
                if resp.dragged() {
                    let d = resp.drag_delta() / z;
                    fsm.states[i].pos[0] += d.x;
                    fsm.states[i].pos[1] += d.y;
                }
                if resp.clicked() {
                    if self.linking.is_some() {
                        link_to = Some(i);
                    } else {
                        self.sel = Sel::State(i);
                    }
                }
                let selected = self.sel == Sel::State(i) || self.linking == Some(i);
                painter.circle_filled(c, r, pal.part_fill);
                painter.circle_stroke(c, r, Stroke::new(if selected { 3.0 } else { 1.8 }, if selected { pal.accent } else { pal.part }));
                let s = &fsm.states[i];
                if fsm.kind == Kind::Moore {
                    painter.text(c - Vec2::new(0.0, 8.0 * z), Align2::CENTER_CENTER, &s.name, font.clone(), pal.text);
                    painter.line_segment([c - Vec2::new(r * 0.8, 0.0), c + Vec2::new(r * 0.8, 0.0)], Stroke::new(1.0, pal.dim));
                    painter.text(c + Vec2::new(0.0, 10.0 * z), Align2::CENTER_CENTER, &s.output, font.clone(), pal.accent);
                } else {
                    painter.text(c, Align2::CENTER_CENTER, &s.name, font.clone(), pal.text);
                }
                if fsm.initial == i {
                    let tip = c - Vec2::new(r, 0.0);
                    painter.line_segment([tip - Vec2::new(26.0 * z, 0.0), tip], Stroke::new(1.8, pal.text));
                    arrow(&painter, tip, Vec2::new(1.0, 0.0), pal.text, 10.0 * z);
                }
            }
            if let (Some(from), Some(to)) = (self.linking, link_to) {
                let k = fsm.inputs.len();
                // The first combination of inputs this state has no transition for yet.
                let free = (0..fsm.combos()).find(|&i| fsm.next(from, i).is_none()).unwrap_or(0);
                let output = if fsm.kind == Kind::Mealy { "0".repeat(fsm.outputs.len()) } else { String::new() };
                fsm.transitions.push(Transition { from, to, input: logic::bits_text(free, k), output });
                self.linking = None;
                self.sel = Sel::Pair(from, to);
            }
            if fsm.states.is_empty() {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "Pulsa «+ Estado» para empezar, o abre un ejemplo.",
                    FontId::proportional(16.0),
                    pal.dim,
                );
            }
        });
    }

    fn table(ui: &mut egui::Ui, fsm: &Fsm, env: &mut Env) {
        let pal = env.pal;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.panel).inner_margin(10)).show(ui, |ui| {
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                let k = fsm.inputs.len();
                ui.label(RichText::new("Tabla de estados").strong());
                ui.label(
                    RichText::new(if fsm.kind == Kind::Mealy {
                        "Cada casilla: estado siguiente / salida."
                    } else {
                        "Cada casilla: estado siguiente. La salida depende solo del estado."
                    })
                    .color(pal.dim)
                    .small(),
                );
                egui::Grid::new("fsm_table").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
                    ui.label(RichText::new("Estado").strong());
                    for i in 0..fsm.combos() {
                        let head = if k == 0 { "siguiente".to_string() } else { format!("{} = {}", fsm.inputs.join(""), logic::bits_text(i, k)) };
                        ui.label(RichText::new(head).strong());
                    }
                    if fsm.kind == Kind::Moore {
                        ui.label(RichText::new(format!("Salida {}", fsm.outputs.join(""))).strong());
                    }
                    ui.end_row();
                    for (s, row) in fsm.table().iter().enumerate() {
                        let mark = if fsm.initial == s { "> " } else { "" };
                        ui.label(format!("{mark}{}", fsm.states[s].name));
                        for cell in row {
                            match cell {
                                Some((to, out)) if fsm.kind == Kind::Mealy => ui.label(format!("{} / {out}", fsm.states[*to].name)),
                                Some((to, _)) => ui.label(&fsm.states[*to].name),
                                None => ui.colored_label(pal.error, "—"),
                            };
                        }
                        if fsm.kind == Kind::Moore {
                            ui.colored_label(pal.accent, &fsm.states[s].output);
                        }
                        ui.end_row();
                    }
                });
                ui.add_space(10.0);
                let problems = fsm.check();
                if problems.is_empty() {
                    ui.colored_label(pal.ok, "✔ La máquina está completa: una transición para cada entrada en cada estado.");
                } else {
                    for p in problems {
                        ui.colored_label(pal.error, format!("• {p}"));
                    }
                }
            });
        });
    }

    /// The typed sequence as input values: `1 0 1`, `101`, or `10 01 11` with two inputs.
    fn sequence(&self, k: usize) -> Result<Vec<u32>, String> {
        if k == 0 {
            return Ok(vec![0; self.seq.split_whitespace().count().max(self.seq.trim().len()).max(8)]);
        }
        let digits: String = self.seq.chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
        if let Some(bad) = digits.chars().find(|c| !matches!(c, '0' | '1')) {
            return Err(format!("solo ceros y unos (sobra «{bad}»)"));
        }
        if !digits.len().is_multiple_of(k) {
            return Err(format!("con {k} entradas, cada paso son {k} dígitos"));
        }
        let chars: Vec<char> = digits.chars().collect();
        Ok(chars.chunks(k).map(|c| c.iter().fold(0, |acc, d| acc << 1 | (*d == '1') as u32)).collect())
    }

    fn run(&mut self, ui: &mut egui::Ui, fsm: &Fsm, env: &mut Env) {
        let pal = env.pal;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.panel).inner_margin(10)).show(ui, |ui| {
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                let k = fsm.inputs.len();
                ui.label(RichText::new("Secuencia de entrada (un valor por flanco de reloj, de izquierda a derecha)").strong());
                ui.add(egui::TextEdit::singleline(&mut self.seq).desired_width(320.0).font(egui::TextStyle::Monospace));
                if fsm.states.is_empty() {
                    ui.label("No hay estados todavía.");
                    return;
                }
                match self.sequence(k) {
                    Err(e) => {
                        ui.colored_label(pal.error, e);
                    }
                    Ok(seq) => {
                        let steps = fsm.run(&seq);
                        ui.add_space(6.0);
                        egui::Grid::new("fsm_run").striped(true).spacing([18.0, 5.0]).show(ui, |ui| {
                            for h in ["Flanco", "Estado", &fsm.inputs.join(""), &fsm.outputs.join(""), "Siguiente"] {
                                ui.label(RichText::new(h).strong());
                            }
                            ui.end_row();
                            for (t, s) in steps.iter().enumerate() {
                                ui.label(RichText::new((t + 1).to_string()).color(pal.dim));
                                ui.label(&fsm.states[s.state].name);
                                ui.monospace(logic::bits_text(s.input, k));
                                ui.label(RichText::new(&s.output).monospace().strong().color(pal.accent));
                                ui.label(&fsm.states[s.next].name);
                                ui.end_row();
                            }
                        });
                        if steps.len() < seq.len() {
                            let at = steps.last().map(|s| s.next).unwrap_or(fsm.initial);
                            ui.colored_label(
                                pal.error,
                                format!(
                                    "Se detiene en {}: falta la transición para la entrada {}.",
                                    fsm.states[at].name,
                                    logic::bits_text(seq[steps.len()], k)
                                ),
                            );
                        }
                        ui.add_space(6.0);
                        let outs: Vec<String> = steps.iter().map(|s| s.output.clone()).collect();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("{}:", fsm.outputs.join("")));
                            ui.label(RichText::new(outs.join(" ")).monospace().strong().color(pal.accent));
                        });
                        ui.label(
                            RichText::new(if fsm.kind == Kind::Moore {
                                "Moore: la salida de cada fila es la del estado en el que está la máquina antes del flanco."
                            } else {
                                "Mealy: la salida de cada fila es la de la transición, con la entrada de esa fila."
                            })
                            .color(pal.dim)
                            .small(),
                        );
                    }
                }
            });
        });
    }

    fn design(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        let mut to_kmap: Option<KmapDoc> = None;
        let mut make_circuit = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.panel).inner_margin(10)).show(ui, |ui| {
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                let fsm = &project.fsm;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Códigos:");
                    for (e, name) in [(Encoding::Binary, "Binario"), (Encoding::Gray, "Gray"), (Encoding::OneHot, "Uno por estado")] {
                        if ui.selectable_label(self.encoding == e, name).clicked() {
                            self.encoding = e;
                        }
                    }
                    ui.separator();
                    ui.label("Biestables:");
                    for (f, name) in [(FlipFlop::D, "D"), (FlipFlop::Jk, "JK"), (FlipFlop::T, "T")] {
                        if ui.selectable_label(self.flip_flop == f, name).clicked() {
                            self.flip_flop = f;
                        }
                    }
                });
                let s = match fsm.synthesize(self.encoding, self.flip_flop) {
                    Ok(s) => s,
                    Err(e) => {
                        ui.colored_label(pal.error, format!("No se puede diseñar: {e}."));
                        return;
                    }
                };
                if !fsm.check().is_empty() {
                    ui.colored_label(pal.error, "Hay transiciones sin definir (mira la pestaña Tabla): se toman como indiferentes.");
                }
                ui.add_space(6.0);
                ui.label(RichText::new("1. Códigos de los estados").strong());
                egui::Grid::new("codes").striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                    ui.label(RichText::new("Estado").strong());
                    ui.label(RichText::new(s.bits.join("")).strong());
                    ui.end_row();
                    for (i, st) in fsm.states.iter().enumerate() {
                        ui.label(&st.name);
                        ui.monospace(logic::bits_text(s.codes[i], s.bits.len()));
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
                ui.label(RichText::new("2. Ecuaciones (cada una con su mapa de Karnaugh)").strong());
                for eq in &s.equations {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{} =", eq.name)).size(18.0));
                        ui.label(RichText::new(&eq.text).size(18.0).strong().color(pal.accent));
                    });
                    let n = eq.vars.len();
                    if (2..=6).contains(&n) {
                        let mut cells = vec![Val::Zero; 1 << n];
                        for &m in &eq.ones {
                            cells[m as usize] = Val::One;
                        }
                        for &m in &eq.dc {
                            cells[m as usize] = Val::X;
                        }
                        egui::CollapsingHeader::new(format!("Mapa de {}", eq.name)).id_salt(&eq.name).default_open(n <= 4).show(ui, |ui| {
                            kmap_ui::draw_map(ui, pal, &eq.vars, &cells, &eq.groups, 40.0);
                            kmap_ui::steps(ui, pal, &eq.vars, &eq.groups, false);
                            if ui.button("Abrir en la página Karnaugh").clicked() {
                                to_kmap = Some(KmapDoc { vars: eq.vars.clone(), cells: cells.clone() });
                            }
                        });
                    }
                }
                ui.add_space(8.0);
                ui.label(RichText::new("3. Circuito").strong());
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Generar el circuito y simularlo").clicked() {
                        make_circuit = true;
                    }
                    ui.label(RichText::new("Sustituye el circuito de la página Circuito.").color(pal.dim).small());
                });
            });
        });
        if let Some(k) = to_kmap {
            project.kmap = k;
            *env.goto = Some(Tool::Kmap);
        }
        if make_circuit && self.generate(project) {
            *env.goto = Some(Tool::Circuit);
            *env.say = Some(("Circuito generado: usa «Paso» para dar flancos de reloj".into(), false));
        }
    }
}
