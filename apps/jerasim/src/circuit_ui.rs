//! The circuit page: parts placed and wired by touch, simulated live (switches react at once,
//! the clock steps or runs), with the timing diagram, the truth table and the memory editor.

use crate::Env;
use crate::route::{self, Job, Routed};
use crate::theme::{Palette, Skin};
use crate::view::{self, View};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use jerasim_engine::circuit::{Block, Circuit, Comp, Kind, Sim, Table, truth_table};
use jerasim_engine::logic::{self, Val};
use jerasim_engine::{KmapDoc, Project, Tool};
use std::hash::{Hash, Hasher};

/// Makes a bus part of a kind with the width given.
type MakeBus = fn(u8) -> Kind;

pub struct CircuitUi {
    /// What is typed to find a part by its name.
    search: String,
    /// What to do with one of the project's blocks: (which, 0 open on the sheet, 1 delete).
    block_act: Option<(usize, u8)>,
    view: View,
    sel: Vec<u32>,
    /// Touching parts adds them to the selection, and dragging the sheet draws a box around them.
    multi: bool,
    band: Option<(Pos2, Pos2)>,
    clip: Option<Circuit>,
    /// An output pin picked as the start of a wire.
    wire_from: Option<(u32, u8)>,
    sim: Option<Sim>,
    sim_key: u64,
    routed: Option<(u64, Routed)>,
    running: bool,
    /// Clock steps per second while running.
    speed: f32,
    last_step: f64,
    show_wave: bool,
    mem_edit: Option<u32>,
    table: Option<Result<Table, String>>,
    picker_open: bool,
    pub fit: bool,
}

impl Default for CircuitUi {
    fn default() -> Self {
        CircuitUi {
            search: String::new(),
            block_act: None,
            view: View::default(),
            sel: Vec::new(),
            multi: false,
            band: None,
            clip: None,
            wire_from: None,
            sim: None,
            sim_key: 0,
            routed: None,
            running: false,
            speed: 2.0,
            last_step: 0.0,
            show_wave: true,
            mem_edit: None,
            table: None,
            picker_open: false,
            fit: true,
        }
    }
}

/// The parts on offer, by family.
fn families() -> Vec<(&'static str, Vec<Kind>)> {
    vec![
        ("Entradas y salidas", vec![Kind::Switch, Kind::Clock, Kind::Zero, Kind::One, Kind::Led, Kind::Seg7, Kind::Note]),
        (
            "Puertas",
            vec![
                Kind::Not,
                Kind::Buf,
                Kind::And(2),
                Kind::And(3),
                Kind::Or(2),
                Kind::Or(3),
                Kind::Nand(2),
                Kind::Nand(3),
                Kind::Nor(2),
                Kind::Nor(3),
                Kind::Xor(2),
                Kind::Xnor(2),
            ],
        ),
        ("Biestables", vec![Kind::FfD, Kind::FfJk, Kind::FfT, Kind::FfSr, Kind::LatchD]),
        (
            "Buses",
            vec![
                Kind::Number(4),
                Kind::Number(8),
                Kind::Hex(4),
                Kind::Hex(8),
                Kind::Join(4),
                Kind::Split(4),
                Kind::AddBus(4),
                Kind::AddBus(8),
                Kind::Compare(4),
                Kind::MuxBus(4),
                Kind::RegBus(4),
                Kind::RegBus(8),
                Kind::CountBus(4),
                Kind::CountBus(8),
            ],
        ),
        (
            "Bloques",
            vec![
                Kind::ShiftReg(4),
                Kind::UpDown(4),
                Kind::Mux(1),
                Kind::Mux(2),
                Kind::Decoder(2),
                Kind::Decoder(3),
                Kind::Adder(4),
                Kind::Counter(4),
                Kind::Register(4),
            ],
        ),
        (
            "Memorias",
            vec![Kind::Rom { addr: 2, data: 4 }, Kind::Rom { addr: 4, data: 8 }, Kind::Ram { addr: 2, data: 4 }, Kind::Ram { addr: 4, data: 4 }],
        ),
        ("Instrumentos", vec![Kind::Words(4), Kind::Words(8), Kind::Analyzer(8)]),
    ]
}

fn is_gate(k: &Kind) -> bool {
    matches!(k, Kind::And(_) | Kind::Or(_) | Kind::Nand(_) | Kind::Nor(_) | Kind::Xor(_) | Kind::Xnor(_))
}

/// The size of a part on the sheet: widths in tens and heights in twenties, so that every pin
/// falls on the routing grid.
fn size(k: &Kind) -> Vec2 {
    let pins = k.inputs().len().max(k.outputs().len()) as f32;
    match k {
        Kind::Switch | Kind::Clock => Vec2::new(50.0, 40.0),
        Kind::Zero | Kind::One => Vec2::new(30.0, 40.0),
        Kind::Led => Vec2::new(40.0, 40.0),
        Kind::Seg7 => Vec2::new(60.0, 100.0),
        Kind::Not | Kind::Buf => Vec2::new(50.0, 40.0),
        _ if is_gate(k) => Vec2::new(60.0, (pins * 20.0).max(40.0)),
        Kind::Rom { .. } | Kind::Ram { .. } => Vec2::new(100.0, pins * 20.0 + 20.0),
        Kind::Join(_) | Kind::Split(_) => Vec2::new(40.0, (pins * 20.0).max(40.0)),
        Kind::Number(_) => Vec2::new(60.0, 40.0),
        Kind::Hex(_) => Vec2::new(80.0, 40.0),
        Kind::Note => Vec2::new(120.0, 20.0),
        Kind::Sub { .. } => Vec2::new(100.0, (pins * 20.0 + 20.0).max(60.0)),
        _ => Vec2::new(80.0, (pins * 20.0 + 20.0).max(60.0)),
    }
}

/// How far down the side pin `i` of `n` is: pins are `step` apart, centred.
fn pin_y(i: usize, n: usize, h: f32, step: f32) -> f32 {
    h / 2.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * step
}

/// Where a part is drawn: on the grid, wherever it has been dragged to.
fn origin(c: &Comp) -> [f32; 2] {
    [(c.pos[0] / GRID).round() * GRID, (c.pos[1] / GRID).round() * GRID]
}

fn in_pos(c: &Comp, i: usize) -> [f32; 2] {
    let o = origin(c);
    [o[0], o[1] + pin_y(i, c.kind.inputs().len(), size(&c.kind).y, 20.0)]
}

fn out_pos(c: &Comp, i: usize) -> [f32; 2] {
    let (o, s) = (origin(c), size(&c.kind));
    [o[0] + s.x, o[1] + pin_y(i, c.kind.outputs().len(), s.y, 20.0)]
}

const GRID: f32 = 10.0;

fn cell(p: [f32; 2]) -> route::Cell {
    ((p[0] / GRID).round() as i32, (p[1] / GRID).round() as i32)
}

/// The way of every wire, for the parts where they are now.
fn routes(c: &Circuit) -> Routed {
    let obstacles: Vec<_> = c
        .comps
        .iter()
        .map(|x| {
            let (a, s) = (origin(x), size(&x.kind));
            let (p, q) = (cell(a), cell([a[0] + s.x, a[1] + s.y]));
            (p.0, p.1, q.0, q.1)
        })
        .collect();
    let mut nets: Vec<(u32, u8)> = Vec::new();
    let jobs: Vec<Job> = c
        .wires
        .iter()
        .map(|w| {
            let net = nets.iter().position(|n| *n == w.from).unwrap_or_else(|| {
                nets.push(w.from);
                nets.len() - 1
            });
            match (c.comp(w.from.0), c.comp(w.to.0)) {
                (Some(a), Some(b)) => {
                    Job { net: net as u32, from: cell(out_pos(a, w.from.1 as usize)), from_dir: 0, to: cell(in_pos(b, w.to.1 as usize)), to_dir: 1 }
                }
                // A wire to nowhere gets no way.
                _ => Job { net: net as u32, from: (0, 0), from_dir: 0, to: (0, 0), to_dir: 1 },
            }
        })
        .collect();
    let mut r = route::route(&obstacles, &jobs);
    // Joints remember the output they belong to, to take its colour.
    for j in &mut r.joints {
        j.0 = c.wires.iter().position(|w| nets.get(j.0 as usize) == Some(&w.from)).unwrap_or(0) as u32;
    }
    r
}

/// Which segments (a…g) are lit for each hexadecimal digit.
const SEGMENTS: [&str; 16] =
    ["abcdef", "bc", "abdeg", "abcdg", "bcfg", "acdfg", "acdefg", "abc", "abcdefg", "abcdfg", "abcefg", "cdefg", "adef", "bcdeg", "adefg", "aefg"];

fn key(c: &Circuit) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for x in &c.comps {
        // A number may change while the circuit runs; anything else makes it start again.
        let mem: &[u32] = if matches!(x.kind, Kind::Number(_)) { &[] } else { &x.mem };
        (x.id, format!("{:?}", x.kind), x.period, mem, x.sub.as_ref().map(|s| (s.comps.len(), s.wires.len()))).hash(&mut h);
    }
    for w in &c.wires {
        (w.from, w.to).hash(&mut h);
    }
    h.finish()
}

impl CircuitUi {
    /// The circuit was put back as it was: what is selected may be gone.
    pub fn after_undo(&mut self) {
        self.wire_from = None;
        self.table = None;
    }

    pub fn reset(&mut self) {
        self.sel.clear();
        self.band = None;
        self.wire_from = None;
        self.sim = None;
        self.running = false;
        self.table = None;
        self.mem_edit = None;
        self.fit = true;
    }

    fn add(&mut self, c: &mut Circuit, kind: Kind, rect: Rect) {
        let mut pos = self.view.centre(rect);
        let n = c.comps.len() as f32;
        pos[0] += (n % 5.0) * 20.0 - 40.0;
        pos[1] += (n % 7.0) * 20.0 - 60.0;
        let label = match kind {
            Kind::Switch => (b'A'..=b'Z').map(|l| (l as char).to_string()).find(|l| !c.comps.iter().any(|x| x.label == *l)).unwrap_or_default(),
            Kind::Led => (1..99).map(|i| format!("L{i}")).find(|l| !c.comps.iter().any(|x| x.label == *l)).unwrap_or_default(),
            Kind::Clock => "CLK".into(),
            Kind::Note => "Texto".into(),
            _ => String::new(),
        };
        self.sel = vec![c.add(kind, pos, &label)];
        self.picker_open = false;
    }

    fn picker(&mut self, ui: &mut egui::Ui, pal: &Palette, c: &mut Circuit, blocks: &[Block], rect: Rect) {
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Buscar pieza…").desired_width(f32::INFINITY));
        let wanted = crate::plain(&self.search);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if !wanted.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for k in families().into_iter().flat_map(|f| f.1).filter(|k| crate::plain(&k.title()).contains(&wanted)) {
                        if comp_tile(ui, pal, k).clicked() {
                            self.add(c, k, rect);
                        }
                    }
                });
                return;
            }
            if !blocks.is_empty() {
                egui::CollapsingHeader::new("Mis bloques").default_open(true).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for b in blocks {
                            if ui.button(&b.name).clicked() {
                                let pos = self.view.centre(rect);
                                self.sel = vec![c.add_block(b, pos)];
                                self.picker_open = false;
                            }
                        }
                    });
                    ui.menu_button("Gestionar", |ui| {
                        for (i, b) in blocks.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(&b.name);
                                if ui
                                    .button("Abrir en la hoja")
                                    .on_hover_text("Cambia lo que hay en la hoja por el circuito del bloque, para verlo o retocarlo")
                                    .clicked()
                                {
                                    self.block_act = Some((i, 0));
                                    ui.close();
                                }
                                if ui.button("Borrar").clicked() {
                                    self.block_act = Some((i, 1));
                                    ui.close();
                                }
                            });
                        }
                    });
                });
            }
            for (family, kinds) in families() {
                egui::CollapsingHeader::new(family).default_open(true).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for k in kinds {
                            if comp_tile(ui, pal, k).clicked() {
                                self.add(c, k, rect);
                            }
                        }
                    });
                });
            }
        });
    }

    pub fn show(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        let blocks = project.blocks.clone();
        let mut keep_block = false;
        let c = &mut project.circuit;
        // The simulation follows the circuit: a new one whenever parts or wires change.
        let k = key(c);
        if self.sim.is_none() || self.sim_key != k {
            self.sim = Some(Sim::new(c));
            self.sim_key = k;
        }
        let now = ui.input(|i| i.time);
        if let Some(sim) = &mut self.sim {
            sim.propagate(c);
            if self.running {
                if now - self.last_step >= 1.0 / self.speed as f64 {
                    sim.step(c);
                    self.last_step = now;
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
            }
        }
        let full = ui.available_rect_before_wrap();
        let side = env.wide && env.skin == Skin::Banco;

        egui::Panel::top("circ_bar").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if !side && ui.button("+ Componente").clicked() {
                    self.picker_open = !self.picker_open;
                }
                let has_clock = c.comps.iter().any(|x| x.kind == Kind::Clock);
                if ui.add_enabled(has_clock, egui::Button::new(if self.running { "⏸ Parar" } else { "▶ Reloj" })).clicked() {
                    self.running = !self.running;
                }
                if ui.button("Paso").on_hover_text("Avanza medio periodo de reloj").clicked()
                    && let Some(sim) = &mut self.sim
                {
                    sim.step(c);
                }
                if ui.button("Reiniciar").clicked() {
                    self.sim = None;
                    self.running = false;
                }
                if self.running || env.wide {
                    ui.add(egui::Slider::new(&mut self.speed, 0.5..=20.0).logarithmic(true).suffix(" pasos/s").max_decimals(1));
                }
                ui.separator();
                ui.toggle_value(&mut self.show_wave, "Cronograma");
                if ui.button("Tabla de verdad").clicked() {
                    self.table = Some(truth_table(c));
                }
                if ui
                    .button("Guardar como bloque")
                    .on_hover_text("Este circuito pasa a ser una pieza: sus interruptores son las entradas y sus LED las salidas")
                    .clicked()
                {
                    keep_block = true;
                }
                if ui.button("Encajar").clicked() {
                    self.fit = true;
                }
                if let Some(sim) = &self.sim {
                    ui.label(RichText::new(format!("t = {}", sim.time)).color(pal.dim));
                    if sim.unstable {
                        ui.colored_label(pal.error, "⚠ No se estabiliza: hay un lazo de puertas que oscila");
                    }
                }
            });
        });

        egui::Panel::bottom("circ_props").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 6))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if let Some(from) = self.wire_from {
                    let name = c.comp(from.0).map(|x| if x.label.is_empty() { x.kind.title() } else { x.label.clone() }).unwrap_or_default();
                    ui.colored_label(pal.accent, format!("Cable desde {name}: toca la entrada a la que va"));
                    if ui.button("Cancelar").clicked() {
                        self.wire_from = None;
                    }
                    return;
                }
                self.sel.retain(|id| c.comp(*id).is_some());
                ui.toggle_value(&mut self.multi, "Seleccionar varios")
                    .on_hover_text("Toca piezas para añadirlas, o arrastra en la hoja para rodearlas");
                if let Some(clip) = self.clip.as_ref().filter(|_| self.sel.len() != 1)
                    && ui.button(format!("Pegar ({})", clip.comps.len())).clicked()
                {
                    self.sel = c.paste(clip, [40.0, 40.0]);
                }
                if self.sel.len() > 1 {
                    ui.label(RichText::new(format!("{} piezas", self.sel.len())).strong());
                    if ui.button("Copiar").clicked() {
                        self.clip = Some(c.copy(&self.sel));
                    }
                    if ui.button("Duplicar").clicked() {
                        let copy = c.copy(&self.sel);
                        self.sel = c.paste(&copy, [40.0, 40.0]);
                    }
                    if ui.button("Borrar").clicked() {
                        for id in std::mem::take(&mut self.sel) {
                            c.remove(id);
                        }
                    }
                    if ui.button("Quitar selección").clicked() {
                        self.sel.clear();
                    }
                    return;
                }
                let Some(id) = self.sel.first().copied() else {
                    ui.label(
                        RichText::new(
                            "Toca una salida (derecha) y luego una entrada (izquierda) para unirlas. Toca una entrada para quitarle el cable.",
                        )
                        .color(pal.dim),
                    );
                    return;
                };
                let mut delete = false;
                let mut copy = false;
                let mut duplicate = false;
                let mut resize: Option<Kind> = None;
                if let Some(x) = c.comp_mut(id) {
                    ui.label(RichText::new(x.kind.title()).strong());
                    ui.label("Nombre:");
                    ui.add(egui::TextEdit::singleline(&mut x.label).desired_width(if x.kind == Kind::Note { 260.0 } else { 70.0 }));
                    match x.kind {
                        Kind::Number(n) => {
                            x.mem.resize(1, 0);
                            ui.label("Valor:");
                            ui.add(egui::DragValue::new(&mut x.mem[0]).range(0..=((1u64 << n) - 1) as u32));
                            if ui.button("−").clicked() {
                                x.mem[0] = x.mem[0].saturating_sub(1);
                            }
                            if ui.button("+").clicked() {
                                x.mem[0] = (x.mem[0] + 1).min(((1u64 << n) - 1) as u32);
                            }
                        }
                        Kind::Clock => {
                            ui.label("Medio periodo:");
                            ui.add(egui::DragValue::new(&mut x.period).range(1..=64).suffix(" pasos"));
                        }
                        Kind::Words(_) => {
                            ui.label("Palabras:");
                            ui.add(egui::DragValue::new(&mut x.period).range(1..=16));
                            if ui.button("Editar contenido").clicked() {
                                self.mem_edit = Some(id);
                            }
                        }
                        Kind::Rom { .. } | Kind::Ram { .. } => {
                            if ui.button("Editar contenido").clicked() {
                                self.mem_edit = Some(id);
                            }
                        }
                        Kind::And(n) | Kind::Or(n) | Kind::Nand(n) | Kind::Nor(n) | Kind::Xor(n) | Kind::Xnor(n) => {
                            ui.label("Entradas:");
                            let with = |m: u8| match x.kind {
                                Kind::And(_) => Kind::And(m),
                                Kind::Or(_) => Kind::Or(m),
                                Kind::Nand(_) => Kind::Nand(m),
                                Kind::Nor(_) => Kind::Nor(m),
                                Kind::Xor(_) => Kind::Xor(m),
                                _ => Kind::Xnor(m),
                            };
                            if ui.add_enabled(n > 2, egui::Button::new("−")).clicked() {
                                resize = Some(with(n - 1));
                            }
                            ui.label(n.to_string());
                            if ui.add_enabled(n < 8, egui::Button::new("+")).clicked() {
                                resize = Some(with(n + 1));
                            }
                        }
                        _ => {}
                    }
                    // A bus part can be made wider or narrower, from 2 to 16 bits.
                    let bus: Option<(u8, MakeBus)> = match x.kind {
                        Kind::Number(n) => Some((n, Kind::Number)),
                        Kind::Hex(n) => Some((n, Kind::Hex)),
                        Kind::Join(n) => Some((n, Kind::Join)),
                        Kind::Split(n) => Some((n, Kind::Split)),
                        Kind::AddBus(n) => Some((n, Kind::AddBus)),
                        Kind::Compare(n) => Some((n, Kind::Compare)),
                        Kind::MuxBus(n) => Some((n, Kind::MuxBus)),
                        Kind::RegBus(n) => Some((n, Kind::RegBus)),
                        Kind::CountBus(n) => Some((n, Kind::CountBus)),
                        Kind::Words(n) => Some((n, Kind::Words)),
                        _ => None,
                    };
                    if let Some((n, make)) = bus {
                        ui.label("Bits:");
                        if ui.add_enabled(n > 2, egui::Button::new("−")).clicked() {
                            resize = Some(make(n - 1));
                        }
                        ui.label(n.to_string());
                        if ui.add_enabled(n < 16, egui::Button::new("+")).clicked() {
                            resize = Some(make(n + 1));
                        }
                    }
                    duplicate = ui.button("Duplicar").clicked();
                    if ui.button("Copiar").clicked() {
                        copy = true;
                    }
                    if ui.button("Borrar").clicked() {
                        delete = true;
                    }
                    if let Some(kind) = resize {
                        x.kind = kind;
                        // A number keeps inside what its new width can hold.
                        if let (Kind::Number(n), Some(v)) = (kind, x.mem.first_mut()) {
                            *v &= ((1u64 << n) - 1) as u32;
                        }
                    }
                }
                if resize.is_some() {
                    c.prune();
                    // Wires that no longer join pins of the same width go.
                    let bad: Vec<_> = c.wires.iter().filter(|w| c.widths(w.from, w.to).is_some_and(|(a, b)| a != b)).copied().collect();
                    c.wires.retain(|w| !bad.contains(w));
                }
                if copy {
                    self.clip = Some(c.copy(&[id]));
                }
                if duplicate {
                    let one = c.copy(&[id]);
                    self.sel = c.paste(&one, [30.0, 30.0]);
                }
                if delete {
                    c.remove(id);
                    self.sel.clear();
                }
            });
        });

        if self.show_wave
            && let Some(sim) = &self.sim
            && !sim.traces.is_empty()
        {
            egui::Panel::bottom("circ_wave").resizable(true).default_size(150.0).frame(egui::Frame::new().fill(pal.panel).inner_margin(6)).show(
                ui,
                |ui| {
                    waves(ui, pal, sim);
                },
            );
        }

        if side {
            egui::Panel::left("circ_parts").resizable(true).default_size(210.0).frame(egui::Frame::new().fill(pal.panel).inner_margin(6)).show(
                ui,
                |ui| {
                    ui.label(RichText::new("Componentes").strong());
                    self.picker(ui, pal, c, &blocks, full);
                },
            );
        } else if self.picker_open {
            let mut open = true;
            egui::Window::new("Componentes").open(&mut open).collapsible(false).default_size([320.0, 420.0]).show(ui.ctx(), |ui| {
                self.picker(ui, pal, c, &blocks, full);
            });
            self.picker_open &= open;
        }

        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.canvas)).show(ui, |ui| self.sheet(ui, c, env));
        if keep_block {
            let (ins, outs) = project.circuit.ports();
            if ins.is_empty() || outs.is_empty() {
                *env.say = Some(("Para ser un bloque, el circuito necesita al menos un interruptor (entrada) y un LED (salida)".into(), true));
            } else {
                let base = if project.name.trim().is_empty() { "Bloque".to_string() } else { project.name.trim().to_string() };
                let name = if project.blocks.iter().any(|b| b.name == base) {
                    (2..).map(|k| format!("{base} {k}")).find(|n| !project.blocks.iter().any(|b| b.name == *n)).unwrap_or(base)
                } else {
                    base
                };
                project.blocks.push(Block { name: name.clone(), circuit: project.circuit.clone() });
                *env.say =
                    Some((format!("Guardado el bloque «{name}» ({} entradas, {} salidas): está en «Mis bloques»", ins.len(), outs.len()), false));
            }
        }
        match self.block_act.take() {
            Some((i, 0)) if i < project.blocks.len() => {
                project.circuit = project.blocks[i].circuit.clone();
                self.reset();
                *env.say = Some((
                    format!(
                        "En la hoja está el circuito de «{}». Retócalo y pulsa «Guardar como bloque» para tener la versión nueva; «Deshacer» vuelve a lo de antes.",
                        project.blocks[i].name
                    ),
                    false,
                ));
            }
            Some((i, _)) if i < project.blocks.len() => {
                let gone = project.blocks.remove(i);
                *env.say = Some((
                    format!("Borrado el bloque «{}» de la lista. Los que ya están puestos en un circuito siguen funcionando.", gone.name),
                    false,
                ));
            }
            _ => {}
        }
        self.windows(ui.ctx(), project, env);
    }

    fn sheet(&mut self, ui: &mut egui::Ui, c: &mut Circuit, env: &mut Env) {
        let pal = env.pal;
        let rect = ui.available_rect_before_wrap();
        let bg = ui.interact(rect, ui.scope_id().with("circ_bg"), Sense::click_and_drag());
        if self.fit && !c.comps.is_empty() {
            let mut content = Rect::NOTHING;
            for x in &c.comps {
                let o = origin(x);
                content = content.union(Rect::from_min_size(Pos2::new(o[0], o[1]), size(&x.kind)));
            }
            self.view.fit(rect, content.expand(30.0));
        }
        self.fit = false;
        self.view.handle_zoom(ui, rect);
        if self.multi {
            // Dragging on the sheet draws a box: what it touches is selected.
            if let Some(p) = bg.interact_pointer_pos().filter(|_| bg.dragged()) {
                // From where the finger went down, not from where the drag was first noticed.
                let start = self.band.map(|b| b.0).or(ui.input(|i| i.pointer.press_origin())).unwrap_or(p);
                self.band = Some((start, p));
            }
            if bg.drag_stopped()
                && let Some((a, b)) = self.band.take()
            {
                let area = Rect::from_two_pos(a, b);
                for x in &c.comps {
                    let body = Rect::from_min_size(self.view.screen(rect.min, origin(x)), size(&x.kind) * self.view.zoom);
                    if area.intersects(body) && !self.sel.contains(&x.id) {
                        self.sel.push(x.id);
                    }
                }
            }
        } else if bg.dragged() {
            self.view.pan += bg.drag_delta();
        }
        if bg.clicked() {
            self.sel.clear();
            self.wire_from = None;
        }
        let painter = ui.painter_at(rect);
        view::grid(&painter, rect, &self.view, pal.grid, env.skin == Skin::Banco);
        let z = self.view.zoom;
        let view = self.view;
        let to = |p: [f32; 2]| view.screen(rect.min, p);
        let index = |id: u32| c.comps.iter().position(|x| x.id == id);
        let sim = self.sim.as_ref();
        let value = |from: (u32, u8)| index(from.0).zip(sim).is_some_and(|(i, s)| s.output_word(i, from.1 as usize) != 0);
        // A bus is drawn thicker.
        let wide = |from: (u32, u8)| c.comp(from.0).is_some_and(|x| x.kind.out_width(from.1 as usize) > 1);

        // Wires, each along its way around the parts; worked out again only when something moved.
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for x in &c.comps {
            (x.id, format!("{:?}", x.kind), cell(origin(x))).hash(&mut h);
        }
        for w in &c.wires {
            (w.from, w.to).hash(&mut h);
        }
        let layout = h.finish();
        if self.routed.as_ref().is_none_or(|r| r.0 != layout) {
            self.routed = Some((layout, routes(c)));
        }
        let empty = Routed::default();
        let routed = self.routed.as_ref().map(|r| &r.1).unwrap_or(&empty);
        let wire_stroke = |on: bool| Stroke::new(if on { 2.6 } else { 1.8 } * z.max(0.6), if on { pal.wire_on } else { pal.wire });
        let spot = |cell: route::Cell| to([cell.0 as f32 * GRID, cell.1 as f32 * GRID]);
        // Those at 1 are drawn last, on top.
        for pass in [false, true] {
            for (wi, w) in c.wires.iter().enumerate() {
                let (Some(a), Some(b)) = (c.comp(w.from.0), c.comp(w.to.0)) else { continue };
                let on = value(w.from);
                if on != pass {
                    continue;
                }
                let points: Vec<Pos2> = match routed.paths.get(wi).filter(|p| p.len() >= 2) {
                    Some(path) => path.iter().map(|p| spot(*p)).collect(),
                    None => {
                        // No way found (parts on top of each other): the short way.
                        let (p, q) = (to(out_pos(a, w.from.1 as usize)), to(in_pos(b, w.to.1 as usize)));
                        let mx = (p.x + q.x) / 2.0;
                        vec![p, Pos2::new(mx, p.y), Pos2::new(mx, q.y), q]
                    }
                };
                let mut stroke = wire_stroke(on);
                if wide(w.from) {
                    stroke.width *= 2.2;
                }
                painter.add(egui::Shape::line(points, stroke));
            }
        }
        for (wi, at) in &routed.joints {
            let on = c.wires.get(*wi as usize).is_some_and(|w| value(w.from));
            painter.circle_filled(spot(*at), 4.2 * z.max(0.6), wire_stroke(on).color);
        }

        // Parts.
        let mut toggled = None;
        for i in 0..c.comps.len() {
            let x = &c.comps[i];
            let body = Rect::from_min_size(to(origin(x)), size(&x.kind) * z);
            let resp = ui.interact(body, ui.scope_id().with(("comp", x.id)), Sense::click_and_drag());
            let selected = self.sel.contains(&x.id);
            draw_part(&painter, pal, x, body, z, selected, sim.map(|s| (s, i)));
            // A selected part drags the whole selection with it.
            let id = c.comps[i].id;
            let group = selected && self.sel.len() > 1;
            if resp.dragged() {
                let d = resp.drag_delta() / z;
                for x in c.comps.iter_mut().filter(|x| x.id == id || (group && self.sel.contains(&x.id))) {
                    x.pos[0] += d.x;
                    x.pos[1] += d.y;
                }
            }
            if resp.drag_stopped() {
                for x in c.comps.iter_mut().filter(|x| x.id == id || (group && self.sel.contains(&x.id))) {
                    x.pos = [(x.pos[0] / 10.0).round() * 10.0, (x.pos[1] / 10.0).round() * 10.0];
                }
            }
            if resp.clicked() {
                if !self.multi {
                    self.sel = vec![id];
                    if c.comps[i].kind == Kind::Switch {
                        toggled = Some(i);
                    }
                } else if let Some(k) = self.sel.iter().position(|x| *x == id) {
                    self.sel.remove(k);
                } else {
                    self.sel.push(id);
                }
            }
        }
        if let Some((a, b)) = self.band {
            painter.rect(Rect::from_two_pos(a, b), 0.0, pal.accent.gamma_multiply(0.12), Stroke::new(1.2, pal.accent), egui::StrokeKind::Middle);
        }
        if let Some(i) = toggled {
            c.comps[i].on = !c.comps[i].on;
        }

        // Pins, on top of the parts so they take the touch.
        let reach = if env.touch { 15.0 } else { 9.0 };
        let mut connect = None;
        let mut cut = None;
        let pointer = ui.input(|i| i.pointer.latest_pos());
        for x in &c.comps {
            for (pin, _) in x.kind.outputs().iter().enumerate() {
                let p = to(out_pos(x, pin));
                let me = (x.id, pin as u8);
                let resp =
                    ui.interact(Rect::from_center_size(p, Vec2::splat(2.0 * reach)), ui.scope_id().with(("out", x.id, pin)), Sense::click_and_drag());
                let active = self.wire_from == Some(me);
                painter.circle_filled(p, if active { 6.0 } else { 3.5 } * z.max(0.7), if active { pal.accent } else { pal.part });
                if resp.clicked() || resp.drag_started() {
                    self.wire_from = if active && resp.clicked() { None } else { Some(me) };
                }
                // Dragged from the output and let go over an input.
                if resp.drag_stopped()
                    && let Some(at) = pointer
                {
                    let target = c
                        .comps
                        .iter()
                        .flat_map(|y| (0..y.kind.inputs().len()).map(move |ip| (y.id, ip)))
                        .find(|(yid, ip)| c.comp(*yid).is_some_and(|y| to(in_pos(y, *ip)).distance(at) < reach + 6.0));
                    if let Some((yid, ip)) = target {
                        connect = Some((me, (yid, ip as u8)));
                    }
                    self.wire_from = None;
                }
            }
            for (pin, _) in x.kind.inputs().iter().enumerate() {
                let p = to(in_pos(x, pin));
                let me = (x.id, pin as u8);
                let resp = ui.interact(Rect::from_center_size(p, Vec2::splat(2.0 * reach)), ui.scope_id().with(("in", x.id, pin)), Sense::click());
                painter.circle_filled(p, 3.5 * z.max(0.7), pal.part);
                if self.wire_from.is_some() {
                    painter.circle_stroke(p, 7.0 * z.max(0.7), Stroke::new(1.5, pal.accent));
                }
                if resp.clicked() {
                    match self.wire_from {
                        Some(from) => connect = Some((from, me)),
                        None => cut = Some(me),
                    }
                }
            }
        }
        if let (Some(from), Some(at)) = (self.wire_from, pointer)
            && let Some(a) = c.comp(from.0)
            && rect.contains(at)
        {
            painter.line_segment([to(out_pos(a, from.1 as usize)), at], Stroke::new(1.5, pal.accent));
            ui.ctx().request_repaint();
        }
        if let Some((from, target)) = connect {
            match c.widths(from, target) {
                Some((a, b)) if a != b => {
                    let bits = |n: u8| if n == 1 { "1 bit".to_string() } else { format!("un bus de {n} bits") };
                    *env.say =
                        Some((format!("No se pueden unir: la salida es de {} y la entrada de {}. Usa «Unir» o «Separar».", bits(a), bits(b)), true));
                }
                _ => c.connect(from, target),
            }
            self.wire_from = None;
        }
        if let Some(target) = cut {
            c.wires.retain(|w| w.to != target);
        }
        if c.comps.is_empty() {
            painter.text(rect.center(), Align2::CENTER_CENTER, "Añade componentes, o abre un ejemplo.", FontId::proportional(16.0), pal.dim);
        }
    }

    fn windows(&mut self, ctx: &egui::Context, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        if let Some(result) = &self.table {
            let mut open = true;
            let mut to_kmap = None;
            egui::Window::new("Tabla de verdad").open(&mut open).collapsible(false).show(ctx, |ui| match result {
                Err(e) => {
                    ui.colored_label(pal.error, format!("No se puede: {e}."));
                }
                Ok(t) => {
                    egui::ScrollArea::both().max_height(360.0).show(ui, |ui| {
                        egui::Grid::new("tt").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                            for name in &t.inputs {
                                ui.label(RichText::new(name).strong());
                            }
                            ui.label("|");
                            for name in &t.outputs {
                                ui.label(RichText::new(name).strong().color(pal.accent));
                            }
                            ui.end_row();
                            for (m, row) in t.rows.iter().enumerate() {
                                for ch in logic::bits_text(m as u32, t.inputs.len()).chars() {
                                    ui.monospace(ch.to_string());
                                }
                                ui.label("|");
                                for v in row {
                                    ui.label(RichText::new(if *v { "1" } else { "0" }).monospace().color(pal.accent));
                                }
                                ui.end_row();
                            }
                        });
                    });
                    if (2..=6).contains(&t.inputs.len()) {
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Simplificar en Karnaugh:");
                            for (o, name) in t.outputs.iter().enumerate() {
                                if ui.button(name).clicked() {
                                    to_kmap = Some(KmapDoc {
                                        vars: t.inputs.clone(),
                                        cells: t.rows.iter().map(|r| if r[o] { Val::One } else { Val::Zero }).collect(),
                                    });
                                }
                            }
                        });
                    }
                }
            });
            if let Some(k) = to_kmap {
                project.kmap = k;
                *env.goto = Some(Tool::Kmap);
                open = false;
            }
            if !open {
                self.table = None;
            }
        }
        if let Some(id) = self.mem_edit {
            let mut open = true;
            let index = project.circuit.comps.iter().position(|x| x.id == id);
            let now: Vec<u32> = index.zip(self.sim.as_ref()).map(|(i, s)| s.ram_words(i).to_vec()).unwrap_or_default();
            if let Some(x) = project.circuit.comp_mut(id)
                && let Some((addr, data)) = x.kind.memory()
            {
                let ram = matches!(x.kind, Kind::Ram { .. });
                x.mem.resize(1 << addr, 0);
                egui::Window::new(format!("Contenido de {}", x.kind.title())).open(&mut open).collapsible(false).show(ctx, |ui| {
                    ui.label(
                        RichText::new(if ram {
                            "Valores con los que arranca la RAM (cambiarlos reinicia la simulación)."
                        } else {
                            "Una palabra por dirección."
                        })
                        .color(pal.dim)
                        .small(),
                    );
                    egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                        egui::Grid::new("mem").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                            ui.label(RichText::new("Dirección").strong());
                            ui.label(RichText::new("Valor").strong());
                            ui.label(RichText::new("Binario").strong());
                            if ram {
                                ui.label(RichText::new("Ahora").strong());
                            }
                            ui.end_row();
                            for a in 0..x.mem.len() {
                                ui.monospace(logic::bits_text(a as u32, addr as usize));
                                ui.add(egui::DragValue::new(&mut x.mem[a]).range(0..=(1u32 << data) - 1));
                                ui.monospace(logic::bits_text(x.mem[a], data as usize));
                                if ram {
                                    ui.monospace(now.get(a).map(|v| logic::bits_text(*v, data as usize)).unwrap_or_default());
                                }
                                ui.end_row();
                            }
                        });
                    });
                    if ui.button("Todo a 0").clicked() {
                        x.mem.fill(0);
                    }
                });
            } else {
                open = false;
            }
            if !open {
                self.mem_edit = None;
            }
        }
    }
}

/// The recorded signals, newest at the right.
fn waves(ui: &mut egui::Ui, pal: &Palette, sim: &Sim) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let (row, name_w, step) = (26.0, 64.0, 14.0);
        let width = ui.available_width();
        let (resp, painter) = ui.allocate_painter(Vec2::new(width, row * sim.traces.len() as f32 + 18.0), Sense::hover());
        let fit = ((width - name_w - 8.0) / step).floor().max(1.0) as usize;
        let x0 = resp.rect.min.x + name_w;
        let total = sim.traces.first().map_or(0, |t| t.samples.len());
        let first = total.saturating_sub(fit);
        // Under the finger: which step it is, and the value of each signal there.
        let at = resp.hover_pos().filter(|p| p.x >= x0).map(|p| (((p.x - x0) / step) as usize).min(total.saturating_sub(first + 1)));
        for (k, t) in sim.traces.iter().enumerate() {
            let top = resp.rect.min.y + k as f32 * row;
            let (hi, lo) = (top + 5.0, top + row - 5.0);
            let color = crate::theme::SERIES[k % crate::theme::SERIES.len()];
            let shown = &t.samples[t.samples.len().saturating_sub(fit)..];
            let reading =
                at.and_then(|i| shown.get(i)).map(|v| if t.bits > 1 { format!(" = {v}") } else { format!(" = {}", v & 1) }).unwrap_or_default();
            painter.text(
                Pos2::new(resp.rect.min.x + 2.0, top + row / 2.0),
                Align2::LEFT_CENTER,
                format!("{}{reading}", t.name),
                FontId::proportional(13.0),
                pal.text,
            );
            painter.line_segment([Pos2::new(x0, lo), Pos2::new(resp.rect.max.x, lo)], Stroke::new(0.5, pal.grid));
            if t.bits > 1 {
                // A bus: a band, with its value written where it changes.
                let mut start = 0;
                for i in 1..=shown.len() {
                    if i == shown.len() || shown[i] != shown[start] {
                        let (a, b) = (x0 + start as f32 * step, x0 + i as f32 * step);
                        painter.rect_stroke(
                            Rect::from_min_max(Pos2::new(a, hi), Pos2::new(b, lo)),
                            2.0,
                            Stroke::new(1.6, color),
                            egui::StrokeKind::Inside,
                        );
                        if b - a > 16.0 {
                            painter.text(
                                Pos2::new(a + 4.0, (hi + lo) / 2.0),
                                Align2::LEFT_CENTER,
                                shown[start].to_string(),
                                FontId::proportional(11.0),
                                pal.text,
                            );
                        }
                        start = i;
                    }
                }
            } else {
                let mut points = Vec::with_capacity(shown.len() * 2);
                for (i, v) in shown.iter().enumerate() {
                    let y = if *v & 1 == 1 { hi } else { lo };
                    points.push(Pos2::new(x0 + i as f32 * step, y));
                    points.push(Pos2::new(x0 + (i + 1) as f32 * step, y));
                }
                painter.add(egui::Shape::line(points, Stroke::new(2.0, color)));
            }
        }
        if let Some(i) = at {
            let x = x0 + (i as f32 + 0.5) * step;
            let bottom = resp.rect.min.y + row * sim.traces.len() as f32;
            painter.line_segment([Pos2::new(x, resp.rect.min.y), Pos2::new(x, bottom)], Stroke::new(1.0, pal.text));
            painter.text(
                Pos2::new(x, bottom + 1.0),
                Align2::CENTER_TOP,
                format!("t = {}", sim.time + 1 + (first + i) as u64 - total as u64),
                FontId::proportional(11.0),
                pal.dim,
            );
            ui.ctx().request_repaint();
        }
    });
}

/// A picker button: the symbol of a part drawn above its name, the same drawing as on the sheet.
fn comp_tile(ui: &mut egui::Ui, pal: &Palette, kind: Kind) -> egui::Response {
    let title = kind.title();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(92.0, 70.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 5.0, if resp.hovered() { pal.accent.gamma_multiply(0.16) } else { pal.chrome });
        let sym = Rect::from_min_max(rect.min + Vec2::new(4.0, 3.0), Pos2::new(rect.max.x - 4.0, rect.min.y + 40.0));
        let s = size(&kind);
        let z = ((sym.width() / s.x).min(sym.height() / s.y)).clamp(0.1, 1.1);
        let body = Rect::from_center_size(sym.center(), Vec2::new(s.x * z, s.y * z));
        let comp = Comp { id: 0, kind, pos: [0.0, 0.0], label: String::new(), on: false, period: 1, mem: Vec::new(), sub: None };
        draw_part(&ui.painter_at(body), pal, &comp, body, z, false, None);
        let galley = painter.layout(title.clone(), FontId::proportional(9.5), pal.text, rect.width() - 6.0);
        painter.galley(Pos2::new(rect.center().x - galley.size().x / 2.0, rect.min.y + 42.0), galley, pal.text);
    }
    resp.on_hover_text(title)
}

fn draw_part(painter: &egui::Painter, pal: &Palette, x: &Comp, body: Rect, z: f32, selected: bool, sim: Option<(&Sim, usize)>) {
    let line = Stroke::new(if selected { 2.6 } else { 1.7 } * z.max(0.6), if selected { pal.accent } else { pal.part });
    let font = FontId::proportional(13.0 * z.max(0.7));
    let small = FontId::proportional(10.0 * z.max(0.75));
    let radius = pal.rounding as f32 * 0.6;
    let out = |pin: usize| sim.is_some_and(|(s, i)| s.output(i, pin));
    let input = |pin: usize| sim.is_some_and(|(s, i)| s.input(i, pin));
    let (c, l, r, t, b) = (body.center(), body.min.x, body.max.x, body.min.y, body.max.y);
    let out_word = sim.map_or(0, |(s, i)| s.output_word(i, 0));
    let boxed = |text: &str, fill: Color32| {
        painter.rect_filled(body, radius, fill);
        painter.rect_stroke(body, radius, line, egui::StrokeKind::Middle);
        painter.text(c, Align2::CENTER_CENTER, text, font.clone(), pal.text);
    };
    match x.kind {
        Kind::Switch => {
            let on = x.on;
            boxed(if on { "1" } else { "0" }, if on { pal.wire_on.gamma_multiply(0.35) } else { pal.part_fill });
        }
        Kind::Zero => boxed("0", pal.part_fill),
        Kind::One => boxed("1", pal.part_fill),
        Kind::Clock => {
            boxed("", if out(0) { pal.wire_on.gamma_multiply(0.35) } else { pal.part_fill });
            let (w, h) = (body.width() * 0.16, body.height() * 0.22);
            let pts = vec![
                Pos2::new(c.x - 2.0 * w, c.y + h),
                Pos2::new(c.x - w, c.y + h),
                Pos2::new(c.x - w, c.y - h),
                Pos2::new(c.x, c.y - h),
                Pos2::new(c.x, c.y + h),
                Pos2::new(c.x + w, c.y + h),
                Pos2::new(c.x + w, c.y - h),
                Pos2::new(c.x + 2.0 * w, c.y - h),
            ];
            painter.add(egui::Shape::line(pts, Stroke::new(1.6 * z.max(0.6), pal.text)));
        }
        Kind::Led => {
            let on = input(0);
            painter.circle_filled(c, body.width() / 2.0, if on { pal.wire_on } else { pal.part_fill });
            painter.circle_stroke(c, body.width() / 2.0, line);
        }
        Kind::Seg7 => {
            painter.rect_filled(body, radius, Color32::from_rgb(0x1c, 0x1c, 0x1c));
            painter.rect_stroke(body, radius, line, egui::StrokeKind::Middle);
            let digit = (0..4).fold(0usize, |acc, p| acc << 1 | input(p) as usize);
            let lit = SEGMENTS[digit];
            let (x0, x1) = (body.min.x + body.width() * 0.28, body.max.x - body.width() * 0.28);
            let (y0, y1, y2) = (body.min.y + body.height() * 0.16, c.y, body.max.y - body.height() * 0.16);
            let seg = |name: char, a: Pos2, bb: Pos2| {
                let color = if lit.contains(name) { Color32::from_rgb(0xff, 0x38, 0x28) } else { Color32::from_rgb(0x3a, 0x20, 0x20) };
                painter.line_segment([a, bb], Stroke::new(5.0 * z, color));
            };
            seg('a', Pos2::new(x0, y0), Pos2::new(x1, y0));
            seg('b', Pos2::new(x1, y0), Pos2::new(x1, y1));
            seg('c', Pos2::new(x1, y1), Pos2::new(x1, y2));
            seg('d', Pos2::new(x0, y2), Pos2::new(x1, y2));
            seg('e', Pos2::new(x0, y1), Pos2::new(x0, y2));
            seg('f', Pos2::new(x0, y0), Pos2::new(x0, y1));
            seg('g', Pos2::new(x0, y1), Pos2::new(x1, y1));
        }
        Kind::Not | Kind::Buf => {
            let tip = if x.kind == Kind::Not { r - 9.0 * z } else { r };
            painter.add(egui::Shape::convex_polygon(vec![Pos2::new(l, t), Pos2::new(tip, c.y), Pos2::new(l, b)], pal.part_fill, line));
            if x.kind == Kind::Not {
                painter.circle_filled(Pos2::new(r - 4.5 * z, c.y), 4.5 * z, pal.part_fill);
                painter.circle_stroke(Pos2::new(r - 4.5 * z, c.y), 4.5 * z, line);
            }
        }
        k if is_gate(&k) => {
            let bubble = k.negated();
            let tip = if bubble { r - 9.0 * z } else { r };
            let h = body.height();
            let mut pts: Vec<Pos2> = Vec::new();
            let steps = 14;
            if matches!(k, Kind::And(_) | Kind::Nand(_)) {
                // Flat back, round front.
                let flat = tip - h / 2.0;
                pts.push(Pos2::new(l, t));
                for s in 0..=steps {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * s as f32 / steps as f32;
                    pts.push(Pos2::new(flat.max(l) + (tip - flat.max(l)) * a.cos(), c.y + h / 2.0 * a.sin()));
                }
                pts.push(Pos2::new(l, b));
                painter.add(egui::Shape::convex_polygon(pts, pal.part_fill, line));
            } else {
                // Curved back, pointed front.
                let back = 9.0 * z;
                let quad = |p0: Pos2, p1: Pos2, p2: Pos2, s: f32| {
                    let u = 1.0 - s;
                    Pos2::new(u * u * p0.x + 2.0 * u * s * p1.x + s * s * p2.x, u * u * p0.y + 2.0 * u * s * p1.y + s * s * p2.y)
                };
                for s in 0..=steps {
                    pts.push(quad(Pos2::new(l, t), Pos2::new(l + (tip - l) * 0.62, t), Pos2::new(tip, c.y), s as f32 / steps as f32));
                }
                for s in 1..=steps {
                    pts.push(quad(Pos2::new(tip, c.y), Pos2::new(l + (tip - l) * 0.62, b), Pos2::new(l, b), s as f32 / steps as f32));
                }
                let back_curve: Vec<Pos2> =
                    (0..=steps).map(|s| quad(Pos2::new(l, b), Pos2::new(l + 2.0 * back, c.y), Pos2::new(l, t), s as f32 / steps as f32)).collect();
                pts.extend(back_curve.iter().skip(1));
                painter.add(egui::Shape::closed_line(pts, line));
                // The inputs reach the curved back.
                let n = k.inputs().len();
                for i in 0..n {
                    let y = t + pin_y(i, n, h, 20.0 * z);
                    let rel = (y - c.y) / (h / 2.0);
                    painter.line_segment([Pos2::new(l, y), Pos2::new(l + back * (1.0 - rel * rel), y)], Stroke::new(1.2 * z.max(0.6), pal.part));
                }
                if matches!(k, Kind::Xor(_) | Kind::Xnor(_)) {
                    let shifted: Vec<Pos2> = back_curve.iter().map(|p| *p - Vec2::new(6.0 * z, 0.0)).collect();
                    painter.add(egui::Shape::line(shifted, line));
                }
            }
            if bubble {
                painter.circle_filled(Pos2::new(r - 4.5 * z, c.y), 4.5 * z, pal.part_fill);
                painter.circle_stroke(Pos2::new(r - 4.5 * z, c.y), 4.5 * z, line);
            }
        }
        Kind::Number(_) => boxed(&out_word.to_string(), pal.part_fill),
        Kind::Note => {
            painter.text(
                body.left_center(),
                Align2::LEFT_CENTER,
                &x.label,
                FontId::proportional(14.0 * z.max(0.75)),
                if selected { pal.accent } else { pal.text },
            );
        }
        Kind::Hex(n) => {
            painter.rect_filled(body, radius, Color32::from_rgb(0x1c, 0x1c, 0x1c));
            painter.rect_stroke(body, radius, line, egui::StrokeKind::Middle);
            let v = sim.map_or(0, |(s, i)| s.input_word(i, 0));
            let digits = (n as usize).div_ceil(4);
            painter.text(
                c,
                Align2::CENTER_CENTER,
                format!("{v:0digits$X}h = {v}"),
                FontId::monospace(13.0 * z.max(0.7)),
                Color32::from_rgb(0xff, 0x48, 0x38),
            );
        }
        k => {
            painter.rect_filled(body, radius, pal.part_fill);
            painter.rect_stroke(body, radius, line, egui::StrokeKind::Middle);
            painter.text(Pos2::new(c.x, t + 3.0 * z), Align2::CENTER_TOP, k.short(), font.clone(), pal.text);
            let (ins, outs) = x.pin_names();
            for (i, name) in ins.iter().enumerate() {
                let y = t + pin_y(i, ins.len(), body.height(), 20.0 * z);
                if name == "CLK" {
                    // The little triangle of an edge-triggered input.
                    painter.add(egui::Shape::line(
                        vec![Pos2::new(l, y - 5.0 * z), Pos2::new(l + 7.0 * z, y), Pos2::new(l, y + 5.0 * z)],
                        Stroke::new(1.2, pal.part),
                    ));
                } else {
                    painter.text(Pos2::new(l + 5.0 * z, y), Align2::LEFT_CENTER, name, small.clone(), pal.dim);
                }
            }
            for (i, name) in outs.iter().enumerate() {
                let y = t + pin_y(i, outs.len(), body.height(), 20.0 * z);
                painter.text(Pos2::new(r - 5.0 * z, y), Align2::RIGHT_CENTER, name, small.clone(), pal.dim);
            }
            // What it holds, for the parts where a number says it best.
            if let (Kind::Counter(_) | Kind::Register(_) | Kind::ShiftReg(_) | Kind::UpDown(_) | Kind::RegBus(_) | Kind::CountBus(_), Some((s, i))) =
                (k, sim)
            {
                painter.text(Pos2::new(c.x, b - 3.0 * z), Align2::CENTER_BOTTOM, s.state(i).to_string(), font.clone(), pal.accent);
            }
        }
    }
    if !x.label.is_empty() && x.kind != Kind::Note {
        painter.text(Pos2::new(c.x, t - 3.0), Align2::CENTER_BOTTOM, &x.label, small, pal.text);
    }
}
