//! The analog page: the schematic drawn by touch (parts, wires from pin to pin), the analysis
//! to run and its results (the operating point as a list, the rest as plots); and the same
//! circuit written as a list of connections for those who prefer to type it.

use crate::Env;
use crate::route::{self, Job, Routed};
use crate::theme::{Palette, SERIES, Skin};
use crate::view::{self, View};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use jerasim_engine::analog::format_value;
use jerasim_engine::schematic::{AnKind, Output, Part, PartKind, Reading, Schematic, Trace};
use jerasim_engine::{Project, spice};
use std::hash::{Hash, Hasher};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Sub {
    #[default]
    Sheet,
    List,
}

pub struct AnalogUi {
    sub: Sub,
    view: View,
    sel: Vec<u32>,
    /// Touching parts adds them to the selection, and dragging the sheet draws a box around them.
    multi: bool,
    band: Option<(Pos2, Pos2)>,
    clip: Option<Schematic>,
    wire_from: Option<(u32, u8)>,
    routed: Option<(u64, Routed)>,
    output: Option<Result<Output, String>>,
    picker_open: bool,
    /// What is typed to find a part by its name.
    search: String,
    plot_view: PlotView,
    /// The oscilloscope whose screen is open.
    scope: Option<u32>,
    /// With the oscilloscope open: simulate again whenever the circuit changes; and the
    /// circuit (hashed) it was last done for.
    live: bool,
    live_key: u64,
    /// The Thévenin equivalent last asked for, to show in its window.
    thevenin: Option<Result<Vec<String>, String>>,
    /// The user asked for the window of their library.
    pub open_library: bool,
    /// A file to hand to the user (its name and content): the app saves it where it can.
    pub export: Option<(String, Vec<u8>)>,
    pub fit: bool,
}

impl Default for AnalogUi {
    fn default() -> Self {
        AnalogUi {
            sub: Sub::Sheet,
            view: View::default(),
            sel: Vec::new(),
            multi: false,
            band: None,
            clip: None,
            wire_from: None,
            routed: None,
            output: None,
            picker_open: false,
            search: String::new(),
            plot_view: PlotView::default(),
            scope: None,
            live: false,
            live_key: 0,
            thevenin: None,
            open_library: false,
            export: None,
            fit: true,
        }
    }
}

const GRID: f32 = 10.0;

fn origin(p: &Part) -> [f32; 2] {
    [(p.pos[0] / GRID).round() * GRID, (p.pos[1] / GRID).round() * GRID]
}

fn cell(p: [f32; 2]) -> route::Cell {
    ((p[0] / GRID).round() as i32, (p[1] / GRID).round() as i32)
}

/// Where a pin is on the sheet and the way a wire leaves it.
fn pin_at(p: &Part, pin: usize) -> Option<([f32; 2], u8)> {
    let pins = p.kind.pins();
    let q = pins.get(pin)?;
    let (o, t) = (origin(p), p.turned(q.at));
    Some(([o[0] + t[0], o[1] + t[1]], p.turned_dir(q.dir)))
}

fn routes(s: &Schematic) -> Routed {
    let obstacles: Vec<_> = s
        .parts
        .iter()
        .map(|p| {
            let (o, size) = (origin(p), p.size());
            let (a, b) = (cell(o), cell([o[0] + size[0], o[1] + size[1]]));
            (a.0, a.1, b.0, b.1)
        })
        .collect();
    let nets = s.nets();
    let jobs: Vec<Job> = s
        .wires
        .iter()
        .map(|w| {
            let net = nets.iter().find(|n| n.0 == w.a).map_or(0, |n| n.1) as u32;
            let a = s.part(w.a.0).and_then(|p| pin_at(p, w.a.1 as usize));
            let b = s.part(w.b.0).and_then(|p| pin_at(p, w.b.1 as usize));
            match (a, b) {
                (Some((pa, da)), Some((pb, db))) => Job { net, from: cell(pa), from_dir: da, to: cell(pb), to_dir: db },
                _ => Job { net, from: (0, 0), from_dir: 0, to: (0, 0), to_dir: 1 },
            }
        })
        .collect();
    route::route(&obstacles, &jobs)
}

impl AnalogUi {
    pub fn reset(&mut self) {
        self.sel.clear();
        self.band = None;
        self.wire_from = None;
        self.output = None;
        self.fit = true;
    }

    /// Opens an inner page by name, or runs the analysis (the desktop preview uses it).
    pub fn open_sub(&mut self, name: &str, project: &mut Project) {
        match name {
            "lista" => {
                self.sub = Sub::List;
                if project.netlist.trim().is_empty() {
                    project.netlist = spice::EXAMPLE.to_string();
                }
                self.output = Some(spice::run(&project.netlist));
            }
            "bode" => {
                project.analog.analysis.kind = AnKind::Ac;
                self.output = Some(project.analog.run());
            }
            "op" => {
                project.analog.analysis.kind = AnKind::Op;
                self.output = Some(project.analog.run());
            }
            "thevenin" => {
                self.output = Some(project.analog.run());
                if let Some(p) = project.analog.parts.iter().find(|p| p.kind == PartKind::ProbeDiff) {
                    self.thevenin = Some(project.analog.thevenin((p.id, 0), (p.id, 1)));
                }
            }
            "fasores" => {
                project.analog.analysis.kind = AnKind::Ac;
                self.plot_view.phasors = true;
                self.output = Some(project.analog.run());
            }
            "osciloscopio" => {
                self.scope = project.analog.parts.iter().find(|p| p.kind == PartKind::Scope).map(|p| p.id);
                self.output = Some(project.analog.run());
            }
            _ => self.output = Some(project.analog.run()),
        }
    }

    /// Shows the list of connections (a file was just opened into it).
    pub fn open_list(&mut self) {
        self.sub = Sub::List;
        self.output = None;
    }

    fn add(&mut self, s: &mut Schematic, kind: PartKind, rect: Rect) {
        let mut pos = self.view.centre(rect);
        let n = s.parts.len() as f32;
        pos[0] += (n % 5.0) * 20.0 - 40.0;
        pos[1] += (n % 7.0) * 20.0 - 60.0;
        self.sel = vec![s.add(kind, pos)];
        self.picker_open = false;
    }

    fn picker(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        s: &mut Schematic,
        blocks: &[jerasim_engine::circuit::Block],
        library: &jerasim_engine::userlib::UserLib,
        rect: Rect,
    ) {
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Buscar pieza…").desired_width(f32::INFINITY));
        let wanted = crate::plain(&self.search);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if !wanted.is_empty() {
                // Every part whose name has what was typed, whatever its family.
                ui.horizontal_wrapped(|ui| {
                    for k in PartKind::ALL.iter().flat_map(|f| f.1.iter()).filter(|k| crate::plain(k.title()).contains(&wanted)) {
                        if part_tile(ui, pal, *k).clicked() {
                            self.add(s, *k, rect);
                        }
                    }
                });
                return;
            }
            egui::CollapsingHeader::new("Mi biblioteca").default_open(true).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for part in &library.parts {
                        if ui.button(&part.name).clicked() {
                            self.sel = vec![s.add_custom(&library.standalone(part), self.view.centre(rect))];
                            self.picker_open = false;
                        }
                    }
                    if ui.button("Editar…").on_hover_text("Tus modelos y elementos: crearlos, cambiarlos o traerlos de un archivo .lib").clicked() {
                        self.open_library = true;
                        self.picker_open = false;
                    }
                });
            });
            if !blocks.is_empty() {
                // The blocks saved in the Circuito page work here too, as digital parts.
                egui::CollapsingHeader::new("Mis bloques digitales").default_open(true).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for b in blocks {
                            if ui.button(&b.name).clicked() {
                                self.sel = vec![s.add_block(b, self.view.centre(rect))];
                                self.picker_open = false;
                            }
                        }
                    });
                });
            }
            for (family, kinds) in PartKind::ALL {
                egui::CollapsingHeader::new(family).default_open(true).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for k in kinds {
                            if part_tile(ui, pal, *k).clicked() {
                                self.add(s, *k, rect);
                            }
                        }
                    });
                });
            }
        });
    }

    pub fn show(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        let full = ui.available_rect_before_wrap();
        let side = env.wide && env.skin == Skin::Banco && self.sub == Sub::Sheet;
        egui::Panel::top("an_bar").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (s, name) in [(Sub::Sheet, "Esquema"), (Sub::List, "Lista de conexiones")] {
                    if ui.selectable_label(self.sub == s, name).clicked() && self.sub != s {
                        self.sub = s;
                        self.output = None;
                        if s == Sub::List && project.netlist.trim().is_empty() {
                            project.netlist = spice::EXAMPLE.to_string();
                        }
                    }
                }
                ui.separator();
                if self.sub == Sub::List {
                    if ui.button("▶ Simular").clicked() {
                        self.output = Some(spice::run(&project.netlist));
                    }
                    ui.label(RichText::new("El análisis se elige con una línea: .op, .tran, .ac o .dc").color(pal.dim).small());
                    return;
                }
                if !side && ui.button("+ Componente").clicked() {
                    self.picker_open = !self.picker_open;
                }
                let a = &mut project.analog.analysis;
                for (k, name) in
                    [(AnKind::Op, "Punto de trabajo"), (AnKind::Tran, "Transitorio"), (AnKind::Ac, "Frecuencia"), (AnKind::Dc, "Barrido")]
                {
                    if ui.selectable_label(a.kind == k, name).clicked() {
                        a.kind = k;
                    }
                }
                let field = |ui: &mut egui::Ui, label: &str, text: &mut String| {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(text).desired_width(54.0));
                };
                match a.kind {
                    AnKind::Op => {}
                    AnKind::Tran => field(ui, "hasta (s):", &mut a.stop),
                    AnKind::Ac => {
                        field(ui, "de (Hz):", &mut a.f1);
                        field(ui, "a (Hz):", &mut a.f2);
                    }
                    AnKind::Dc => {
                        field(ui, "fuente:", &mut a.source);
                        field(ui, "de:", &mut a.from);
                        field(ui, "a:", &mut a.to);
                    }
                }
                let extras = !a.temp.trim().is_empty() || !a.step_part.trim().is_empty();
                ui.menu_button(if extras { "Opciones ·" } else { "Opciones" }, |ui| {
                    ui.set_max_width(300.0);
                    egui::Grid::new("an_options").num_columns(2).show(ui, |ui| {
                        ui.label("Temperatura (°C):");
                        ui.add(egui::TextEdit::singleline(&mut a.temp).hint_text("27").desired_width(70.0));
                        ui.end_row();
                        ui.label("Paramétrico, pieza:");
                        ui.add(egui::TextEdit::singleline(&mut a.step_part).hint_text("R1").desired_width(70.0));
                        ui.end_row();
                        ui.label("valores:");
                        ui.add(egui::TextEdit::singleline(&mut a.step_values).hint_text("1k 2k 5k").desired_width(140.0));
                        ui.end_row();
                    });
                    ui.label(
                        RichText::new(
                            "El paramétrico repite el análisis con cada valor de la pieza y lo dibuja todo junto. Déjalo vacío para no usarlo.",
                        )
                        .color(pal.dim)
                        .small(),
                    );
                });
                if ui.button("▶ Simular").clicked() {
                    self.output = Some(project.analog.run());
                }
                if ui.button("Encajar").clicked() {
                    self.fit = true;
                }
            });
        });

        if self.output.is_some() {
            let tall = (full.height() * 0.45).clamp(170.0, 420.0);
            egui::Panel::bottom("an_out").resizable(true).default_size(tall).frame(egui::Frame::new().fill(pal.panel).inner_margin(6)).show(
                ui,
                |ui| {
                    let mut close = false;
                    ui.horizontal(|ui| {
                        let title = match &self.output {
                            Some(Ok(Output::Op { .. })) => "Punto de trabajo".to_string(),
                            Some(Ok(Output::Plot { title, .. })) => title.clone(),
                            _ => "Resultado".to_string(),
                        };
                        ui.label(RichText::new(title).strong());
                        if ui.button("Cerrar").clicked() {
                            close = true;
                        }
                    });
                    match &self.output {
                        Some(Err(e)) => {
                            ui.colored_label(pal.error, format!("No se puede simular: {e}."));
                        }
                        Some(Ok(out)) => {
                            let steps =
                                (self.plot_view.steps && self.sub == Sub::Sheet && matches!(out, Output::Op { .. })).then(|| project.analog.steps());
                            results(ui, pal, out, &mut self.plot_view, steps.as_ref().map(|s| s.as_deref()), &mut self.export);
                        }
                        None => {}
                    }
                    if close {
                        self.output = None;
                    }
                },
            );
        }

        if self.sub == Sub::List {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.panel).inner_margin(8)).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut project.netlist).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY).desired_rows(12));
                    ui.label(RichText::new("Una línea por componente: nombre, nudos y valor. La primera letra dice qué es: R, C, L, V (fuente de tensión), I (de corriente), D, Q (transistor bipolar), M (MOSFET). El nudo 0 es tierra. Las líneas que empiezan por * son comentarios.").color(pal.dim).small());
                });
            });
            return;
        }

        let (s, blocks) = (&mut project.analog, &project.blocks);
        egui::Panel::bottom("an_props").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 6))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if let Some(from) = self.wire_from {
                    let name =
                        s.part(from.0).map(|p| if p.label.is_empty() { p.kind.title().to_string() } else { p.label.clone() }).unwrap_or_default();
                    ui.colored_label(pal.accent, format!("Cable desde {name}: toca el otro terminal (o el mismo para quitarle los cables)"));
                    if ui.button("Cancelar").clicked() {
                        self.wire_from = None;
                    }
                    return;
                }
                self.sel.retain(|id| s.part(*id).is_some());
                ui.toggle_value(&mut self.multi, "Seleccionar varios")
                    .on_hover_text("Toca piezas para añadirlas, o arrastra en la hoja para rodearlas");
                if let Some(clip) = self.clip.as_ref().filter(|_| self.sel.len() != 1)
                    && ui.button(format!("Pegar ({})", clip.parts.len())).clicked()
                {
                    self.sel = s.paste(clip, [40.0, 40.0]);
                }
                if self.sel.len() > 1 {
                    ui.label(RichText::new(format!("{} piezas", self.sel.len())).strong());
                    if ui.button("Copiar").clicked() {
                        self.clip = Some(s.copy(&self.sel));
                    }
                    if ui.button("Duplicar").clicked() {
                        let copy = s.copy(&self.sel);
                        self.sel = s.paste(&copy, [40.0, 40.0]);
                    }
                    if ui.button("Quitar cables").clicked() {
                        s.wires.retain(|w| !self.sel.contains(&w.a.0) && !self.sel.contains(&w.b.0));
                    }
                    if ui.button("Borrar").clicked() {
                        for id in std::mem::take(&mut self.sel) {
                            s.remove(id);
                        }
                    }
                    if ui.button("Quitar selección").clicked() {
                        self.sel.clear();
                    }
                    return;
                }
                let Some(id) = self.sel.first().copied() else {
                    ui.label(
                        RichText::new("Toca un terminal y luego otro para unirlos. Toca una pieza para cambiar su valor o girarla.").color(pal.dim),
                    );
                    return;
                };
                let mut delete = false;
                let mut unwire = false;
                let mut duplicate = false;
                let mut copy = false;
                let mut thevenin = false;
                if let Some(p) = s.part_mut(id) {
                    ui.label(RichText::new(p.kind.title()).strong());
                    if p.kind != PartKind::Ground {
                        ui.add(egui::TextEdit::singleline(&mut p.label).desired_width(if p.kind == PartKind::Text { 260.0 } else { 46.0 }));
                    }
                    let names = p.kind.params();
                    p.params.resize(names.len(), String::new());
                    // Instruments choose with buttons what other parts write as a number.
                    let choices: &[&str] = match p.kind {
                        PartKind::Generator => &["Seno", "Cuadrada", "Triangular"],
                        PartKind::Multimeter => &["V continua", "V alterna", "A continua", "A alterna", "Ohmios"],
                        _ => &[],
                    };
                    for (k, name) in choices.iter().enumerate() {
                        let on = p.params[0].trim().parse::<usize>().unwrap_or(1) == k + 1;
                        if ui.selectable_label(on, *name).clicked() {
                            p.params[0] = (k + 1).to_string();
                        }
                    }
                    if p.kind == PartKind::Scope {
                        if ui.button("Ver pantalla").clicked() {
                            self.scope = Some(id);
                        }
                    } else {
                        for (i, (name, _)) in names.iter().enumerate().skip(usize::from(!choices.is_empty())) {
                            ui.label(format!("{name}:"));
                            ui.add(egui::TextEdit::singleline(&mut p.params[i]).desired_width(58.0));
                        }
                    }
                    if let Some(kind) = p.kind.model_kind() {
                        let title = if p.model.is_empty() { "Modelo".to_string() } else { format!("Modelo: {}", p.model) };
                        ui.menu_button(title, |ui| {
                            // The user's own models first.
                            for m in env.library.models.iter().filter(|m| m.kind == kind) {
                                if ui.button(format!("{} · de mi biblioteca", m.name)).clicked() {
                                    for (i, key) in jerasim_engine::userlib::keys(kind).iter().enumerate() {
                                        if let (Some(v), Some(slot)) = (m.get(key), p.params.get_mut(i)) {
                                            *slot = if v != 0.0 && (v.abs() < 1e-3 || v.abs() >= 1e6) { format!("{v:e}") } else { format!("{v}") };
                                        }
                                    }
                                    p.model = m.name.clone();
                                    ui.close();
                                }
                            }
                            if ui
                                .button("Guardar esta pieza en mi biblioteca")
                                .on_hover_text("Sus valores de ahora pasan a ser un modelo tuyo, para usarlo en otras piezas y otros proyectos")
                                .clicked()
                            {
                                let known = jerasim_engine::library::find(&p.model).is_some();
                                let name = if p.model.is_empty() || known { format!("{}_{}", kind.to_uppercase(), p.label) } else { p.model.clone() };
                                let params = jerasim_engine::userlib::keys(kind)
                                    .iter()
                                    .enumerate()
                                    .filter_map(|(i, key)| Some((key.to_string(), jerasim_engine::analog::parse_value(p.params.get(i)?)?)))
                                    .collect();
                                let one = jerasim_engine::userlib::UserModel { name: name.clone(), kind: kind.to_string(), params };
                                env.library.merge(jerasim_engine::userlib::UserLib { models: vec![one], parts: Vec::new() });
                                p.model = name.clone();
                                *env.say = Some((format!("Guardado el modelo «{name}» en tu biblioteca"), false));
                                ui.close();
                            }
                            ui.separator();
                            for m in jerasim_engine::library::MODELS.iter().filter(|m| m.kind == kind) {
                                if ui.button(format!("{} · {}", m.name, m.about)).clicked() {
                                    let keys: &[&str] = match kind {
                                        "d" => &["is", "n", "bv", "cjo"],
                                        "npn" | "pnp" => &["bf", "is", "br", "cje", "cjc"],
                                        "opamp" => &["gain", "vsat", "gbw", "vos", "ib", "sr"],
                                        _ => &["kp", "vto", "lambda", "cgs", "cgd"],
                                    };
                                    for (i, key) in keys.iter().enumerate() {
                                        if i < p.params.len() {
                                            let v = m.get(key, 0.0);
                                            p.params[i] =
                                                if v != 0.0 && (v.abs() < 1e-3 || v.abs() >= 1e6) { format!("{v:e}") } else { format!("{v}") };
                                        }
                                    }
                                    p.model = m.name.to_string();
                                    ui.close();
                                }
                            }
                            ui.label(RichText::new("Valores aproximados de hoja de datos.").color(pal.dim).small());
                        });
                    }
                    if p.kind == PartKind::ProbeDiff {
                        thevenin = ui
                            .button("Thévenin")
                            .on_hover_text("El equivalente Thévenin y Norton del circuito visto desde los dos puntos de esta sonda")
                            .clicked();
                    }
                    if p.kind == PartKind::Pot {
                        // The knob of the potentiometer.
                        let mut at = jerasim_engine::analog::parse_value(&p.params[1]).unwrap_or(50.0).clamp(0.0, 100.0);
                        if ui.add(egui::Slider::new(&mut at, 0.0..=100.0).suffix(" %").fixed_decimals(0)).changed() {
                            p.params[1] = format!("{at:.0}");
                        }
                    }
                    if p.kind == PartKind::Switch && ui.button("Abrir / cerrar").clicked() {
                        p.params[0] = if p.params[0].trim() == "0" { "1".into() } else { "0".into() };
                    }
                    if ui.button("Girar").clicked() {
                        p.rot = (p.rot + 1) % 4;
                    }
                    if !p.kind.pins().is_empty()
                        && ui.button("Espejo").on_hover_text("La misma pieza vista en un espejo: lo de la izquierda pasa a la derecha").clicked()
                    {
                        p.flip = !p.flip;
                    }
                    duplicate = ui.button("Duplicar").clicked();
                    if ui.button("Copiar").clicked() {
                        copy = true;
                    }
                    unwire = ui.button("Quitar cables").clicked();
                    delete = ui.button("Borrar").clicked();
                }
                if thevenin {
                    self.thevenin = Some(s.thevenin((id, 0), (id, 1)));
                }
                if unwire {
                    s.wires.retain(|w| w.a.0 != id && w.b.0 != id);
                }
                if copy {
                    self.clip = Some(s.copy(&[id]));
                }
                if duplicate {
                    let one = s.copy(&[id]);
                    self.sel = s.paste(&one, [30.0, 30.0]);
                }
                if delete {
                    s.remove(id);
                    self.sel.clear();
                }
            });
        });

        if side {
            egui::Panel::left("an_parts").resizable(true).default_size(210.0).frame(egui::Frame::new().fill(pal.panel).inner_margin(6)).show(
                ui,
                |ui| {
                    ui.label(RichText::new("Componentes").strong());
                    self.picker(ui, pal, s, blocks, env.library, full);
                },
            );
        } else if self.picker_open {
            let mut open = true;
            egui::Window::new("Componentes analógicos").open(&mut open).collapsible(false).default_size([320.0, 420.0]).show(ui.ctx(), |ui| {
                self.picker(ui, pal, s, blocks, env.library, full);
            });
            self.picker_open &= open;
        }
        if self.live && self.scope.is_some() {
            // Live: any change to the circuit (a knob, a switch, a value) is simulated at once.
            s.analysis.kind = AnKind::Tran;
            let mut h = std::collections::hash_map::DefaultHasher::new();
            serde_json::to_string(&*s).unwrap_or_default().hash(&mut h);
            if h.finish() != self.live_key {
                self.live_key = h.finish();
                self.output = Some(s.run());
            }
        }
        self.scope_window(ui.ctx(), s, pal);
        if let Some(result) = &self.thevenin {
            let mut open = true;
            egui::Window::new("Equivalente Thévenin y Norton").open(&mut open).collapsible(false).default_width(420.0).show(ui.ctx(), |ui| match result {
                Ok(lines) => {
                    for line in lines {
                        ui.add(egui::Label::new(RichText::new(line).monospace()).wrap_mode(egui::TextWrapMode::Wrap));
                    }
                    ui.label(RichText::new("Entre el + y el − de la sonda diferencial, en continua. La sonda no carga el circuito: si quieres el equivalente visto por una carga, quítala antes.").color(pal.dim).small());
                }
                Err(e) => {
                    ui.colored_label(pal.error, format!("No se puede calcular: {e}."));
                }
            });
            if !open {
                self.thevenin = None;
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.canvas)).show(ui, |ui| self.sheet(ui, s, env));
    }

    /// The screen of the oscilloscope chosen, as a window over the sheet: what its two
    /// channels saw in the last simulation in time, with its own scales and trigger.
    fn scope_window(&mut self, ctx: &egui::Context, s: &mut Schematic, pal: &Palette) {
        let Some(id) = self.scope else { return };
        let Some(label) = s.part(id).filter(|p| p.kind == PartKind::Scope).map(|p| p.label.clone()) else {
            self.scope = None;
            return;
        };
        let (mut open, mut run) = (true, false);
        egui::Window::new(format!("Osciloscopio {label}"))
            .id(egui::Id::unique("an_scope"))
            .open(&mut open)
            .collapsible(false)
            .default_size([430.0, 430.0])
            .default_pos(ctx.content_rect().right_top() + Vec2::new(-470.0, 110.0))
            .show(ctx, |ui| {
                let Some(p) = s.part_mut(id) else { return };
                p.params.resize(p.kind.params().len(), "0".into());
                let get = |p: &Part, i: usize| jerasim_engine::analog::parse_value(&p.params[i]).unwrap_or(0.0);
                let signals: Option<(&[f64], Option<&Trace>, Option<&Trace>)> = match &self.output {
                    Some(Ok(Output::Plot { x, traces, x_unit: "s", .. })) if x.len() > 2 => {
                        let find = |ch: &str| traces.iter().find(|t| t.name == format!("V({label}.{ch})"));
                        Some((x, find("A"), find("B")))
                    }
                    _ => None,
                };
                let side = (ui.available_width()).min(ui.available_height() * 1.1).clamp(220.0, 520.0);
                let (resp, painter) = ui.allocate_painter(Vec2::new(side, side * 0.8), Sense::hover());
                let screen = resp.rect;
                painter.rect_filled(screen, 4.0, Color32::from_rgb(0x10, 0x16, 0x12));
                let grid = Stroke::new(1.0, Color32::from_rgb(0x3a, 0x4a, 0x3e));
                for k in 0..=10 {
                    let x = screen.left() + screen.width() * k as f32 / 10.0;
                    painter.line_segment(
                        [Pos2::new(x, screen.top()), Pos2::new(x, screen.bottom())],
                        if k == 5 { Stroke::new(1.6, grid.color) } else { grid },
                    );
                }
                for k in 0..=8 {
                    let y = screen.top() + screen.height() * k as f32 / 8.0;
                    painter.line_segment(
                        [Pos2::new(screen.left(), y), Pos2::new(screen.right(), y)],
                        if k == 4 { Stroke::new(1.6, grid.color) } else { grid },
                    );
                }
                let colors = [Color32::from_rgb(0xff, 0xd8, 0x40), Color32::from_rgb(0x40, 0xd8, 0xff)];
                let mut status: String;
                match signals {
                    Some((x, a, b)) if a.is_some() || b.is_some() => {
                        let span = x[x.len() - 1] - x[0];
                        let volts_div = |t: Option<&Trace>, set: f64| {
                            if set > 0.0 {
                                return set;
                            }
                            let peak = t.map(|t| t.y.iter().fold(0.0f64, |m, v| m.max(v.abs()))).unwrap_or(0.0);
                            // The smallest step of the knob that keeps the peak inside the four divisions.
                            let fit = if peak > 0.0 { peak / 4.0 } else { 1.0 };
                            [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * 10f64.powf(fit.log10().floor())).find(|d| *d >= fit * 0.999).unwrap_or(fit)
                        };
                        let (va, vb) = (volts_div(a, get(p, 1)), volts_div(b, get(p, 2)));
                        // The picture starts where channel A (or B alone) crosses the trigger level.
                        let (edge, level) = (get(p, 3) as i64, get(p, 4));
                        let start = a.or(b).filter(|_| edge != 0).and_then(|t| {
                            (1..x.len())
                                .find(|k| if edge == 2 { t.y[k - 1] > level && t.y[*k] <= level } else { t.y[k - 1] < level && t.y[*k] >= level })
                        });
                        let t0 = start.map(|k| x[k]).unwrap_or(x[0]);
                        // On automatic, everything from the trigger to the end fills the screen.
                        let time_div = if get(p, 0) > 0.0 { get(p, 0) } else { (x[x.len() - 1] - t0).max(span * 0.1) / 10.0 };
                        let clip = painter.with_clip_rect(screen);
                        let py = |v: f64, div: f64| screen.center().y - (v / div) as f32 * screen.height() / 8.0;
                        if get(p, 5) != 0.0 {
                            if let (Some(a), Some(b)) = (a, b) {
                                let pts =
                                    a.y.iter()
                                        .zip(&b.y)
                                        .map(|(u, v)| Pos2::new(screen.center().x + (u / va) as f32 * screen.width() / 10.0, py(*v, vb)))
                                        .collect();
                                clip.add(egui::Shape::line(pts, Stroke::new(1.6, colors[0])));
                            }
                            status = format!("XY   X (A): {}/div   Y (B): {}/div", format_value(va, "V"), format_value(vb, "V"));
                        } else {
                            for (t, div, color) in [(a, va, colors[0]), (b, vb, colors[1])] {
                                let Some(t) = t else { continue };
                                let pts = x
                                    .iter()
                                    .zip(&t.y)
                                    .filter(|(time, _)| **time >= t0 && **time <= t0 + time_div * 10.0)
                                    .map(|(time, v)| Pos2::new(screen.left() + ((time - t0) / time_div) as f32 * screen.width() / 10.0, py(*v, div)))
                                    .collect();
                                clip.add(egui::Shape::line(pts, Stroke::new(1.6, color)));
                            }
                            if edge != 0 && start.is_some() {
                                let y = py(level, if a.is_some() { va } else { vb });
                                clip.add(egui::Shape::convex_polygon(
                                    vec![Pos2::new(screen.left(), y - 5.0), Pos2::new(screen.left() + 8.0, y), Pos2::new(screen.left(), y + 5.0)],
                                    colors[usize::from(a.is_none())],
                                    Stroke::NONE,
                                ));
                            }
                            status = format!("Tiempo: {}/div", format_value(time_div, "s"));
                            if edge != 0 && start.is_none() {
                                status.push_str("   (sin disparo: la señal no cruza el nivel)");
                            }
                        }
                        for (name, t, div, color) in [("A", a, va, colors[0]), ("B", b, vb, colors[1])] {
                            let Some(t) = t else { continue };
                            let mut text = format!("{name}: {}/div", format_value(div, "V"));
                            if let Some(m) = jerasim_engine::analog::measure(x, &t.y) {
                                let mean = if m.mean.abs() < 1e-3 * (m.max - m.min) { 0.0 } else { m.mean };
                                text.push_str(&format!("   pico a pico {}   media {}", format_value(m.max - m.min, "V"), format_value(mean, "V")));
                                if let Some(f) = m.freq {
                                    text.push_str(&format!("   {}", format_value(f, "Hz")));
                                }
                            }
                            painter.text(
                                screen.left_top() + Vec2::new(if name == "A" { 6.0 } else { 22.0 }, 4.0),
                                Align2::LEFT_TOP,
                                name,
                                FontId::proportional(13.0),
                                color,
                            );
                            ui.label(RichText::new(text).color(pal.text).monospace().small());
                        }
                    }
                    Some(_) => status = "Ningún canal tiene cable: une A o B al punto que quieres ver.".into(),
                    None => status = "Sin señal. Pulsa «Simular en el tiempo».".into(),
                }
                ui.label(RichText::new(status).monospace().small());
                ui.horizontal_wrapped(|ui| {
                    if ui.button("▶ Simular en el tiempo").clicked() {
                        run = true;
                    }
                    if ui
                        .toggle_value(&mut self.live, "En vivo")
                        .on_hover_text("Vuelve a simular sola cada vez que cambias algo del circuito")
                        .changed()
                    {
                        self.live_key = 0;
                    }
                    for (i, name, unit) in [(0, "Tiempo/div", "s"), (1, "A", "V"), (2, "B", "V")] {
                        ui.separator();
                        let now = get(p, i);
                        ui.label(if now > 0.0 { format!("{name}: {}", format_value(now, unit)) } else { format!("{name}: auto") });
                        // The steps of a real knob: 1, 2, 5, 10…
                        let base = if now > 0.0 {
                            now
                        } else if i == 0 {
                            1e-3
                        } else {
                            1.0
                        };
                        if ui.button("−").clicked() {
                            p.params[i] = knob(nice(base * 0.45));
                        }
                        if ui.button("+").clicked() {
                            p.params[i] = knob(nice(base * 1.9));
                        }
                        if now > 0.0 && ui.button("auto").clicked() {
                            p.params[i] = "0".into();
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Disparo:");
                    for (k, name) in ["no", "subida", "bajada"].iter().enumerate() {
                        if ui.selectable_label(get(p, 3) as usize == k, *name).clicked() {
                            p.params[3] = k.to_string();
                        }
                    }
                    ui.label("nivel (V):");
                    ui.add(egui::TextEdit::singleline(&mut p.params[4]).desired_width(46.0));
                    ui.separator();
                    let mut xy = get(p, 5) != 0.0;
                    if ui.toggle_value(&mut xy, "XY").on_hover_text("El canal A mueve el punto en horizontal y el B en vertical").changed() {
                        p.params[5] = if xy { "1".into() } else { "0".into() };
                    }
                });
            });
        if run {
            s.analysis.kind = AnKind::Tran;
            self.output = Some(s.run());
        }
        if !open {
            self.scope = None;
        }
    }

    fn sheet(&mut self, ui: &mut egui::Ui, s: &mut Schematic, env: &mut Env) {
        let pal = env.pal;
        let rect = ui.available_rect_before_wrap();
        let bg = ui.interact(rect, ui.scope_id().with("an_bg"), Sense::click_and_drag());
        if self.fit && !s.parts.is_empty() {
            let mut content = Rect::NOTHING;
            for p in &s.parts {
                let (o, size) = (origin(p), p.size());
                content = content.union(Rect::from_min_size(Pos2::new(o[0], o[1]), Vec2::new(size[0], size[1])));
            }
            self.view.fit(rect, content.expand(40.0));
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
                for p in &s.parts {
                    let size = p.size();
                    let body = Rect::from_min_size(self.view.screen(rect.min, origin(p)), Vec2::new(size[0], size[1]) * self.view.zoom);
                    if area.intersects(body) && !self.sel.contains(&p.id) {
                        self.sel.push(p.id);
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

        // Wires.
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for p in &s.parts {
            (p.id, format!("{:?}", p.kind), p.rot, cell(origin(p))).hash(&mut h);
        }
        for w in &s.wires {
            (w.a, w.b).hash(&mut h);
        }
        let layout = h.finish();
        if self.routed.as_ref().is_none_or(|r| r.0 != layout) {
            self.routed = Some((layout, routes(s)));
        }
        let empty = Routed::default();
        let routed = self.routed.as_ref().map(|r| &r.1).unwrap_or(&empty);
        let wire = Stroke::new(1.9 * z.max(0.6), pal.wire);
        let spot = |c: route::Cell| to([c.0 as f32 * GRID, c.1 as f32 * GRID]);
        for (wi, w) in s.wires.iter().enumerate() {
            let points: Vec<Pos2> = match routed.paths.get(wi).filter(|p| p.len() >= 2) {
                Some(path) => path.iter().map(|p| spot(*p)).collect(),
                None => {
                    let a = s.part(w.a.0).and_then(|p| pin_at(p, w.a.1 as usize));
                    let b = s.part(w.b.0).and_then(|p| pin_at(p, w.b.1 as usize));
                    match (a, b) {
                        (Some(a), Some(b)) => vec![to(a.0), to(b.0)],
                        _ => continue,
                    }
                }
            };
            painter.add(egui::Shape::line(points, wire));
        }
        for (_, at) in &routed.joints {
            painter.circle_filled(spot(*at), 4.0 * z.max(0.6), pal.wire);
        }

        // Parts.
        let volts: &[((u32, u8), f64)] = match &self.output {
            Some(Ok(Output::Op { pins, .. })) => pins,
            _ => &[],
        };
        let readings: Vec<Reading> = match &self.output {
            Some(Ok(out)) => s.readings(out),
            _ => Vec::new(),
        };
        for i in 0..s.parts.len() {
            let p = &s.parts[i];
            let size = p.size();
            let body = Rect::from_min_size(to(origin(p)), Vec2::new(size[0], size[1]) * z);
            let resp = ui.interact(body, ui.scope_id().with(("an_part", p.id)), Sense::click_and_drag());
            let selected = self.sel.contains(&p.id);
            draw_part(&painter, pal, p, &to, z, selected, readings.iter().find(|r| r.part == p.id));
            let pin_volt = |pin: u8| volts.iter().find(|v| v.0 == (p.id, pin)).map(|v| v.1);
            let reading = match p.kind {
                PartKind::Probe => pin_volt(0),
                PartKind::ProbeDiff => pin_volt(0).zip(pin_volt(1)).map(|(a, b)| a - b),
                _ => None,
            };
            if let Some(v) = &reading {
                painter.text(
                    body.center_bottom() + Vec2::new(0.0, 3.0),
                    Align2::CENTER_TOP,
                    format_value(*v, "V"),
                    FontId::proportional(12.0 * z.max(0.8)),
                    pal.ok,
                );
            }
            // A selected part drags the whole selection with it.
            let id = s.parts[i].id;
            let group = selected && self.sel.len() > 1;
            if resp.dragged() {
                let d = resp.drag_delta() / z;
                for p in s.parts.iter_mut().filter(|p| p.id == id || (group && self.sel.contains(&p.id))) {
                    p.pos[0] += d.x;
                    p.pos[1] += d.y;
                }
            }
            if resp.drag_stopped() {
                for p in s.parts.iter_mut().filter(|p| p.id == id || (group && self.sel.contains(&p.id))) {
                    p.pos = origin(p);
                }
            }
            if resp.clicked() {
                if !self.multi {
                    self.sel = vec![id];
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

        // Terminals, on top so they take the touch.
        let reach = if env.touch { 14.0 } else { 9.0 };
        let mut connect = None;
        let mut unwire = None;
        let pointer = ui.input(|i| i.pointer.latest_pos());
        for p in &s.parts {
            for pin in 0..p.kind.pins().len() {
                let Some((at, _)) = pin_at(p, pin) else { continue };
                let at = to(at);
                let me = (p.id, pin as u8);
                let resp = ui.interact(
                    Rect::from_center_size(at, Vec2::splat(2.0 * reach)),
                    ui.scope_id().with(("an_pin", p.id, pin)),
                    Sense::click_and_drag(),
                );
                let active = self.wire_from == Some(me);
                painter.circle_filled(at, if active { 6.0 } else { 3.2 } * z.max(0.7), if active { pal.accent } else { pal.part });
                if self.wire_from.is_some() && !active {
                    painter.circle_stroke(at, 7.0 * z.max(0.7), Stroke::new(1.3, pal.accent));
                }
                if resp.clicked() {
                    match self.wire_from {
                        Some(from) if from == me => {
                            unwire = Some(me);
                            self.wire_from = None;
                        }
                        Some(from) => connect = Some((from, me)),
                        None => self.wire_from = Some(me),
                    }
                }
                if resp.drag_started() {
                    self.wire_from = Some(me);
                }
                if resp.drag_stopped()
                    && let Some(end) = pointer
                {
                    let target = s
                        .parts
                        .iter()
                        .flat_map(|q| (0..q.kind.pins().len()).map(move |k| (q, k)))
                        .find(|(q, k)| (q.id, *k as u8) != me && pin_at(q, *k).is_some_and(|x| to(x.0).distance(end) < reach + 6.0));
                    if let Some((q, k)) = target {
                        connect = Some((me, (q.id, k as u8)));
                    }
                    self.wire_from = None;
                }
            }
        }
        if let (Some(from), Some(at)) = (self.wire_from, pointer)
            && let Some((a, _)) = s.part(from.0).and_then(|p| pin_at(p, from.1 as usize))
            && rect.contains(at)
        {
            painter.line_segment([to(a), at], Stroke::new(1.5, pal.accent));
            ui.ctx().request_repaint();
        }
        if let Some((a, b)) = connect {
            s.connect(a, b);
            self.wire_from = None;
        }
        if let Some(pin) = unwire {
            s.wires.retain(|w| w.a != pin && w.b != pin);
        }
        if s.parts.is_empty() {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Añade componentes (no olvides la tierra), o abre un ejemplo.",
                FontId::proportional(16.0),
                pal.dim,
            );
        }
    }
}

/// What the user has asked to see of a plot.
#[derive(Default)]
pub struct PlotView {
    /// Two marks on the horizontal axis, set by touching the plot.
    cursors: [Option<f64>; 2],
    next: usize,
    /// The place being read on every plot at once: it follows the finger and stays.
    track: Option<f64>,
    measures: bool,
    spectrum: bool,
    /// Show the equations of the operating point.
    steps: bool,
    /// In a frequency analysis: draw the signals as phasors at the frequency being read.
    phasors: bool,
}

/// The operating point as a list; any other analysis as plots, one for each unit.
fn results(
    ui: &mut egui::Ui,
    pal: &Palette,
    out: &Output,
    pv: &mut PlotView,
    steps: Option<Option<&[String]>>,
    export: &mut Option<(String, Vec<u8>)>,
) {
    match out {
        Output::Op { lines, .. } => {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.toggle_value(&mut pv.steps, "Pasos del cálculo").on_hover_text("Las ecuaciones de nudos escritas, para comparar con las tuyas");
                match steps {
                    Some(Some(list)) => {
                        for line in list {
                            ui.add(egui::Label::new(RichText::new(line).monospace()).wrap_mode(egui::TextWrapMode::Wrap));
                        }
                        ui.separator();
                    }
                    Some(None) => {
                        ui.label(RichText::new("Los pasos se escriben para circuitos de resistencias y fuentes de continua (también controladas), de hasta 8 incógnitas.").color(pal.dim));
                    }
                    None => {}
                }
                ui.horizontal_wrapped(|ui| {
                    for (name, value) in lines {
                        // Plain labels, so that a long list goes on to the next line.
                        ui.add(
                            egui::Label::new(RichText::new(format!(" {name} = {value} ")).monospace().background_color(pal.chrome))
                                .wrap_mode(egui::TextWrapMode::Extend),
                        );
                    }
                });
            });
        }
        Output::Plot { x, x_name, x_unit, log_x, traces, phase, .. } => {
            let in_time = *x_unit == "s";
            ui.horizontal_wrapped(|ui| {
                ui.toggle_value(&mut pv.measures, "Medidas");
                if in_time {
                    ui.toggle_value(&mut pv.spectrum, "Espectro");
                }
                if ui.button("Exportar datos").on_hover_text("Los números de las gráficas, en un archivo .csv para una hoja de cálculo").clicked()
                {
                    // One column for the horizontal axis and one for each signal; ; apart, as Spanish spreadsheets read it.
                    let mut text = format!("{x_name} ({x_unit})");
                    for t in traces.iter().chain(phase.iter()) {
                        text.push_str(&format!(";{} ({})", t.name, t.unit));
                    }
                    for (k, at) in x.iter().enumerate() {
                        text.push_str(&format!("\n{}", format!("{at:.6e}").replace('.', ",")));
                        for t in traces.iter().chain(phase.iter()) {
                            text.push_str(&format!(";{}", format!("{:.6e}", t.y.get(k).copied().unwrap_or(f64::NAN)).replace('.', ",")));
                        }
                    }
                    *export = Some(("datos.csv".into(), text.into_bytes()));
                }
                if !phase.is_empty() {
                    ui.toggle_value(&mut pv.phasors, "Fasores")
                        .on_hover_text("Cada señal como una flecha: su módulo y su ángulo a la frecuencia que estás leyendo");
                }
                if pv.cursors.iter().any(Option::is_some) && ui.button("Quitar cursores").clicked() {
                    pv.cursors = [None, None];
                    pv.track = None;
                }
                match pv.cursors {
                    [Some(a), Some(b)] => {
                        let mut text =
                            format!("A: {}   B: {}   B − A: {}", format_value(a, x_unit), format_value(b, x_unit), format_value(b - a, x_unit));
                        if in_time && (b - a).abs() > 0.0 {
                            text.push_str(&format!("   1/(B − A): {}", format_value(1.0 / (b - a).abs(), "Hz")));
                        }
                        ui.label(RichText::new(text).monospace());
                    }
                    [Some(a), None] => {
                        ui.label(RichText::new(format!("A: {}   (toca otra vez para B)", format_value(a, x_unit))).monospace());
                    }
                    _ => {
                        ui.label(
                            RichText::new("Arrastra el dedo por una gráfica para leer todas a la vez; toca para fijar los cursores A y B.")
                                .color(pal.dim)
                                .small(),
                        );
                    }
                }
            });
            // The spectrum is another plot of the same signals: amplitude at each harmonic.
            let spectra: Option<(Vec<f64>, Vec<Trace>)> = (pv.spectrum && in_time && x.len() > 2).then(|| {
                let span = x[x.len() - 1] - x[0];
                let mut f = Vec::new();
                let list = traces
                    .iter()
                    .map(|t| {
                        let (freqs, amps) = jerasim_engine::analog::spectrum(&t.y, span, 60);
                        f = freqs;
                        Trace { name: t.name.clone(), unit: t.unit, y: amps }
                    })
                    .collect();
                (f, list)
            });
            let (x, traces, x_name, x_unit): (&[f64], &[Trace], &str, &str) = match &spectra {
                Some((f, list)) => (f, list, "f", "Hz"),
                None => (x, traces, x_name, x_unit),
            };
            // Voltages, currents, and the phase: each in its own plot.
            let mut groups: Vec<(&str, Vec<(usize, &Trace)>)> = Vec::new();
            for (i, t) in traces.iter().enumerate() {
                match groups.iter_mut().find(|g| g.0 == t.unit) {
                    Some(g) => g.1.push((i, t)),
                    None => groups.push((t.unit, vec![(i, t)])),
                }
            }
            if !phase.is_empty() && spectra.is_none() {
                groups.push(("°", phase.iter().enumerate().collect()));
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if pv.measures && spectra.is_none() {
                    measures(ui, x, traces, in_time, pv.cursors);
                }
                if pv.phasors && !phase.is_empty() && spectra.is_none() {
                    // At the frequency under the finger; at the first one until a plot is touched.
                    let k = pv.track.map_or(0, |f| x.partition_point(|v| *v < f).min(x.len() - 1));
                    phasors(ui, pal, x[k], traces, phase, k);
                }
                let each = ((ui.available_height() - 4.0) / groups.len().max(1) as f32).max(110.0);
                let cursors = if spectra.is_none() { pv.cursors } else { [None, None] };
                for (unit, list) in &groups {
                    if let Some(at) = plot(ui, pal, x, x_name, x_unit, *log_x && spectra.is_none(), unit, list, each - 4.0, cursors, &mut pv.track)
                        && spectra.is_none()
                    {
                        pv.cursors[pv.next % 2] = Some(at);
                        pv.next += 1;
                    }
                }
            });
        }
    }
}

/// The signals of a frequency analysis at one frequency, as arrows from the centre: as long as
/// their amplitude (the source is 1) and turned by their phase.
fn phasors(ui: &mut egui::Ui, pal: &Palette, f: f64, traces: &[Trace], phase: &[Trace], k: usize) {
    let list: Vec<(&str, f64, f64)> = traces
        .iter()
        .filter_map(|t| {
            let angle = phase.iter().find(|p| p.name == t.name)?.y.get(k)?;
            Some((t.name.as_str(), 10f64.powf(t.y.get(k)? / 20.0), *angle))
        })
        .collect();
    let longest = list.iter().fold(1e-12f64, |m, p| m.max(p.1));
    ui.horizontal(|ui| {
        let (resp, painter) = ui.allocate_painter(Vec2::splat(190.0), Sense::hover());
        let (centre, radius) = (resp.rect.center(), 84.0);
        painter.rect_filled(resp.rect, 0.0, Color32::WHITE);
        painter.circle_stroke(centre, radius, Stroke::new(1.0, Color32::from_gray(200)));
        painter.line_segment([centre - Vec2::new(radius, 0.0), centre + Vec2::new(radius, 0.0)], Stroke::new(1.0, Color32::from_gray(200)));
        painter.line_segment([centre - Vec2::new(0.0, radius), centre + Vec2::new(0.0, radius)], Stroke::new(1.0, Color32::from_gray(200)));
        for (i, (_, module, angle)) in list.iter().enumerate() {
            let a = angle.to_radians() as f32;
            let tip = centre + Vec2::new(a.cos(), -a.sin()) * (radius * (module / longest) as f32);
            let color = SERIES[i % SERIES.len()];
            painter.line_segment([centre, tip], Stroke::new(2.2, color));
            painter.circle_filled(tip, 3.5, color);
        }
        ui.vertical(|ui| {
            ui.label(RichText::new(format!("Fasores a {} (la fuente vale 1 con ángulo 0°)", format_value(f, "Hz"))).strong().small());
            for (i, (name, module, angle)) in list.iter().enumerate() {
                let (re, im) = (module * angle.to_radians().cos(), module * angle.to_radians().sin());
                ui.label(
                    RichText::new(format!(
                        "{name}: módulo {module:.4}, ángulo {angle:.1}°   =   {re:.4} {} j{:.4}",
                        if im < 0.0 { "−" } else { "+" },
                        im.abs()
                    ))
                    .color(SERIES[i % SERIES.len()])
                    .monospace()
                    .small(),
                );
            }
            ui.label(RichText::new("Arrastra el dedo por la gráfica para cambiar de frecuencia.").color(pal.dim).small());
        });
    });
}

/// The table of what each signal measures: over the whole plot and at the cursors.
fn measures(ui: &mut egui::Ui, x: &[f64], traces: &[Trace], in_time: bool, cursors: [Option<f64>; 2]) {
    let at = |t: &Trace, c: Option<f64>| c.map(|c| t.y[x.partition_point(|v| *v < c).min(x.len() - 1)]);
    egui::Grid::new("an_measures").striped(true).spacing([14.0, 3.0]).show(ui, |ui| {
        let mut heads = vec!["Señal", "Mínimo", "Máximo", "Pico a pico"];
        if in_time {
            heads.extend(["Media", "Eficaz", "Frecuencia", "Distorsión"]);
        }
        if cursors[0].is_some() {
            heads.push("En A");
        }
        if cursors[1].is_some() {
            heads.extend(["En B", "B − A"]);
        }
        for h in heads {
            ui.label(RichText::new(h).strong().small());
        }
        ui.end_row();
        for (i, t) in traces.iter().enumerate() {
            let Some(m) = jerasim_engine::analog::measure(x, &t.y) else { continue };
            let show = |v: f64| if t.unit == "dB" { format!("{v:.2} dB") } else { format_value(v, t.unit) };
            ui.label(RichText::new(&t.name).color(SERIES[i % SERIES.len()]));
            for v in [m.min, m.max, m.max - m.min] {
                ui.label(RichText::new(show(v)).monospace().small());
            }
            if in_time {
                ui.label(RichText::new(show(m.mean)).monospace().small());
                ui.label(RichText::new(show(m.rms)).monospace().small());
                ui.label(RichText::new(m.freq.map_or("—".to_string(), |f| format_value(f, "Hz"))).monospace().small());
                let thd = jerasim_engine::analog::thd(x, &t.y).map_or("—".to_string(), |d| format!("{:.2} %", d * 100.0));
                ui.label(RichText::new(thd).monospace().small());
            }
            let (a, b) = (at(t, cursors[0]), at(t, cursors[1]));
            if let Some(a) = a {
                ui.label(RichText::new(show(a)).monospace().small());
            }
            if let (Some(a), Some(b)) = (a, b) {
                ui.label(RichText::new(show(b)).monospace().small());
                ui.label(RichText::new(show(b - a)).monospace().small());
            }
            ui.end_row();
        }
    });
}

/// Round numbers that cover lo..hi in about `n` steps.
fn ticks(lo: f64, hi: f64, n: f64) -> Vec<f64> {
    let raw = (hi - lo) / n;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw).unwrap_or(mag * 10.0);
    let mut v = Vec::new();
    let mut t = (lo / step).ceil() * step;
    while t <= hi + step * 1e-9 && v.len() < 50 {
        v.push(if t.abs() < step * 1e-9 { 0.0 } else { t });
        t += step;
    }
    v
}

/// Draws one plot. Returns the horizontal value touched, if it was.
#[allow(clippy::too_many_arguments)]
fn plot(
    ui: &mut egui::Ui,
    pal: &Palette,
    x: &[f64],
    x_name: &str,
    x_unit: &str,
    log_x: bool,
    unit: &str,
    traces: &[(usize, &Trace)],
    height: f32,
    cursors: [Option<f64>; 2],
    track: &mut Option<f64>,
) -> Option<f64> {
    let (resp, painter) = ui.allocate_painter(Vec2::new(ui.available_width(), height), Sense::click_and_drag());
    let area = Rect::from_min_max(resp.rect.min + Vec2::new(62.0, 6.0), resp.rect.max - Vec2::new(30.0, 20.0));
    if x.len() < 2 || area.width() < 40.0 || area.height() < 30.0 {
        return None;
    }
    painter.rect_filled(area, 0.0, Color32::WHITE);
    let fx = |v: f64| if log_x { v.max(1e-30).log10() } else { v };
    let (x0, x1) = (fx(x[0]), fx(x[x.len() - 1]));
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for (_, t) in traces {
        for v in &t.y {
            if v.is_finite() {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
        }
    }
    if lo > hi {
        return None;
    }
    let pad = if hi - lo < 1e-12 * (1.0 + hi.abs()) { hi.abs().max(1.0) * 0.1 } else { (hi - lo) * 0.06 };
    let (lo, hi) = (lo - pad, hi + pad);
    let px = |v: f64| area.min.x + ((fx(v) - x0) / (x1 - x0)) as f32 * area.width();
    let py = |v: f64| area.max.y - ((v - lo) / (hi - lo)) as f32 * area.height();
    let small = FontId::proportional(11.0);
    let grid = Stroke::new(0.6, pal.grid);
    let plain = unit == "dB" || unit == "°";
    for t in ticks(lo, hi, (area.height() / 34.0).max(2.0) as f64) {
        let y = py(t);
        painter.line_segment([Pos2::new(area.min.x, y), Pos2::new(area.max.x, y)], grid);
        let text = if plain { format!("{} {unit}", (t * 1000.0).round() / 1000.0) } else { format_value(t, unit) };
        painter.text(Pos2::new(area.min.x - 4.0, y), Align2::RIGHT_CENTER, text, small.clone(), pal.dim);
    }
    let x_ticks: Vec<f64> = if log_x {
        (x0.ceil() as i32..=x1.floor() as i32).map(|d| 10f64.powi(d)).collect()
    } else {
        ticks(x[0], x[x.len() - 1], (area.width() / 90.0).max(2.0) as f64)
    };
    for t in x_ticks {
        let xp = px(t);
        painter.line_segment([Pos2::new(xp, area.min.y), Pos2::new(xp, area.max.y)], grid);
        painter.text(Pos2::new(xp, area.max.y + 3.0), Align2::CENTER_TOP, format_value(t, x_unit), small.clone(), pal.dim);
    }
    painter.rect_stroke(area, 0.0, Stroke::new(1.0, pal.dim), egui::StrokeKind::Middle);
    let clip = painter.with_clip_rect(area);
    for (i, t) in traces {
        let points: Vec<Pos2> = x.iter().zip(&t.y).filter(|(_, v)| v.is_finite()).map(|(xv, v)| Pos2::new(px(*xv), py(*v))).collect();
        clip.add(egui::Shape::line(points, Stroke::new(1.8, SERIES[i % SERIES.len()])));
    }
    for (c, name) in cursors.iter().zip(["A", "B"]) {
        if let Some(c) = c.filter(|c| fx(*c) >= x0 && fx(*c) <= x1) {
            let xp = px(c);
            clip.line_segment([Pos2::new(xp, area.min.y), Pos2::new(xp, area.max.y)], Stroke::new(1.4, pal.accent));
            clip.text(Pos2::new(xp + 3.0, area.max.y - 2.0), Align2::LEFT_BOTTOM, name, small.clone(), pal.accent);
        }
    }
    // Under the finger: the values at that point.
    let nearest = |p: Pos2| {
        let target = x0 + ((p.x - area.min.x) / area.width()) as f64 * (x1 - x0);
        x.partition_point(|v| fx(*v) < target).min(x.len() - 1)
    };
    // The finger (or the mouse) over any of the plots moves the reading on all of them.
    let over = if resp.dragged() || resp.is_pointer_button_down_on() { resp.interact_pointer_pos() } else { resp.hover_pos() };
    if let Some(p) = over.filter(|p| p.x >= area.min.x && p.x <= area.max.x) {
        *track = Some(x[nearest(p)]);
        ui.ctx().request_repaint();
    }
    let hover = track.filter(|t| fx(*t) >= x0 - 1e-12 && fx(*t) <= x1 + 1e-12).map(|t| {
        let k = x.partition_point(|v| *v < t).min(x.len() - 1);
        clip.line_segment([Pos2::new(px(x[k]), area.min.y), Pos2::new(px(x[k]), area.max.y)], Stroke::new(1.0, pal.text));
        for (i, tr) in traces {
            if let Some(v) = tr.y.get(k).filter(|v| v.is_finite()) {
                clip.circle_filled(Pos2::new(px(x[k]), py(*v)), 3.5, SERIES[i % SERIES.len()]);
            }
        }
        k
    });
    let mut y = area.min.y + 4.0;
    if let Some(k) = hover {
        let text = format!("{x_name} = {}", format_value(x[k], x_unit));
        let g = painter.layout_no_wrap(text, small.clone(), pal.text);
        let r = Rect::from_min_size(Pos2::new(area.max.x - g.size().x - 10.0, y), g.size() + Vec2::new(6.0, 2.0));
        painter.rect_filled(r, 2.0, Color32::from_white_alpha(225));
        painter.galley(r.min + Vec2::new(3.0, 1.0), g, pal.text);
        y += 15.0;
    }
    for (i, t) in traces {
        let color = SERIES[i % SERIES.len()];
        let text = match hover.and_then(|k| t.y.get(k)) {
            Some(v) if plain => format!("{}: {:.2} {unit}", t.name, v),
            Some(v) => format!("{}: {}", t.name, format_value(*v, unit)),
            None => t.name.clone(),
        };
        let g = painter.layout_no_wrap(text, small.clone(), color);
        let r = Rect::from_min_size(Pos2::new(area.max.x - g.size().x - 10.0, y), g.size() + Vec2::new(6.0, 2.0));
        painter.rect_filled(r, 2.0, Color32::from_white_alpha(225));
        painter.galley(r.min + Vec2::new(3.0, 1.0), g, color);
        y += 15.0;
    }
    resp.interact_pointer_pos().filter(|p| resp.clicked() && area.contains(*p)).map(|p| x[nearest(p)])
}

/// Draws a part with its usual symbol. Points are given on the part before turning it.
/// The value of a knob that goes 1, 2, 5, 10…: the one nearest to `v`.
fn nice(v: f64) -> f64 {
    let decade = 10f64.powf(v.abs().max(1e-12).log10().floor());
    let m = v.abs() / decade;
    decade
        * if m < 1.5 {
            1.0
        } else if m < 3.5 {
            2.0
        } else if m < 7.5 {
            5.0
        } else {
            10.0
        }
}

/// A knob value as the text of a parameter («200u»).
fn knob(v: f64) -> String {
    format_value(v, "").trim().replace(' ', "").replace('µ', "u").replace('M', "Meg")
}

/// A picker button: the symbol of a part drawn above its name. The symbol is the same drawing
/// as on the sheet, scaled into a small square and clipped to it so its value and label stay out.
fn part_tile(ui: &mut egui::Ui, pal: &Palette, kind: PartKind) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(92.0, 70.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 5.0, if resp.hovered() { pal.accent.gamma_multiply(0.16) } else { pal.chrome });
        let sym = Rect::from_min_max(rect.min + Vec2::new(4.0, 3.0), Pos2::new(rect.max.x - 4.0, rect.min.y + 40.0));
        let [pw, ph] = kind.size();
        let z = ((sym.width() / pw).min(sym.height() / ph)).clamp(0.1, 1.2);
        let body = Rect::from_center_size(sym.center(), Vec2::new(pw * z, ph * z));
        let to = move |q: [f32; 2]| body.min + Vec2::new(q[0], q[1]) * z;
        let part = Part {
            id: 0,
            kind,
            pos: [0.0, 0.0],
            rot: 0,
            label: String::new(),
            params: kind.params().iter().map(|p| p.1.to_string()).collect(),
            model: String::new(),
            sub: None,
            text: String::new(),
            flip: false,
        };
        draw_part(&ui.painter_at(body), pal, &part, &to, z, false, None);
        let galley = painter.layout(kind.title().to_string(), FontId::proportional(9.5), pal.text, rect.width() - 6.0);
        painter.galley(Pos2::new(rect.center().x - galley.size().x / 2.0, rect.min.y + 42.0), galley, pal.text);
    }
    resp.on_hover_text(kind.title())
}

fn draw_part(painter: &egui::Painter, pal: &Palette, p: &Part, to: &dyn Fn([f32; 2]) -> Pos2, z: f32, selected: bool, reading: Option<&Reading>) {
    let o = origin(p);
    let m = |x: f32, y: f32| {
        let t = p.turned([x, y]);
        to([o[0] + t[0], o[1] + t[1]])
    };
    let color = if selected { pal.accent } else { pal.part };
    let stroke = Stroke::new(if selected { 2.4 } else { 1.7 } * z.max(0.6), color);
    let line = |pts: &[(f32, f32)]| {
        painter.add(egui::Shape::line(pts.iter().map(|q| m(q.0, q.1)).collect(), stroke));
    };
    let circle = |x: f32, y: f32, r: f32| {
        painter.circle_filled(m(x, y), r * z, pal.part_fill);
        painter.circle_stroke(m(x, y), r * z, stroke);
    };
    let filled = |pts: &[(f32, f32)]| {
        painter.add(egui::Shape::convex_polygon(pts.iter().map(|q| m(q.0, q.1)).collect(), color, Stroke::NONE));
    };
    let font = FontId::proportional(12.0 * z.max(0.75));
    let text = |x: f32, y: f32, s: &str| {
        painter.text(m(x, y), Align2::CENTER_CENTER, s, font.clone(), pal.text);
    };
    // The case of an instrument and its dark display.
    let case = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        painter.add(egui::Shape::convex_polygon(pts.iter().map(|q| m(q.0, q.1)).collect(), pal.part_fill, stroke));
    };
    let display = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        painter.add(egui::Shape::convex_polygon(pts.iter().map(|q| m(q.0, q.1)).collect(), Color32::from_rgb(0x10, 0x16, 0x12), Stroke::NONE));
    };
    const LCD: Color32 = Color32::from_rgb(0x6a, 0xf0, 0x8a);
    use PartKind as K;
    match p.kind {
        K::Ground => {
            line(&[(20.0, 0.0), (20.0, 8.0)]);
            line(&[(6.0, 8.0), (34.0, 8.0)]);
            line(&[(12.0, 13.0), (28.0, 13.0)]);
            line(&[(17.0, 18.0), (23.0, 18.0)]);
        }
        K::Resistor => line(&[
            (0.0, 10.0),
            (12.0, 10.0),
            (15.0, 3.0),
            (21.0, 17.0),
            (27.0, 3.0),
            (33.0, 17.0),
            (39.0, 3.0),
            (45.0, 17.0),
            (48.0, 10.0),
            (60.0, 10.0),
        ]),
        K::Capacitor => {
            line(&[(0.0, 10.0), (26.0, 10.0)]);
            line(&[(26.0, 0.0), (26.0, 20.0)]);
            line(&[(34.0, 0.0), (34.0, 20.0)]);
            line(&[(34.0, 10.0), (60.0, 10.0)]);
        }
        K::Inductor => {
            let mut pts = vec![(0.0, 10.0), (10.0, 10.0)];
            for bump in 0..4 {
                for s in 1..=8 {
                    let a = std::f32::consts::PI * s as f32 / 8.0;
                    pts.push((15.0 + 10.0 * bump as f32 - 5.0 * a.cos(), 10.0 - 6.0 * a.sin()));
                }
            }
            pts.push((60.0, 10.0));
            line(&pts);
        }
        K::Diode | K::Led | K::Zener => {
            line(&[(0.0, 10.0), (20.0, 10.0)]);
            line(&[(20.0, 2.0), (20.0, 18.0), (40.0, 10.0), (20.0, 2.0)]);
            line(&[(40.0, 2.0), (40.0, 18.0)]);
            line(&[(40.0, 10.0), (60.0, 10.0)]);
            if p.kind == K::Zener {
                line(&[(36.0, 0.0), (40.0, 2.0)]);
                line(&[(40.0, 18.0), (44.0, 20.0)]);
            }
            if p.kind == K::Led {
                line(&[(30.0, 0.0), (36.0, -7.0)]);
                line(&[(38.0, 0.0), (44.0, -7.0)]);
            }
        }
        K::Vdc | K::Vsine | K::Vpulse | K::Vtri | K::Idc => {
            line(&[(20.0, 0.0), (20.0, 12.0)]);
            line(&[(20.0, 48.0), (20.0, 60.0)]);
            circle(20.0, 30.0, 18.0);
            match p.kind {
                K::Vdc => {
                    text(20.0, 21.0, "+");
                    text(20.0, 39.0, "−");
                }
                K::Vsine => {
                    let pts: Vec<(f32, f32)> =
                        (0..=16).map(|s| (10.0 + 20.0 * s as f32 / 16.0, 30.0 - 7.0 * (std::f32::consts::TAU * s as f32 / 16.0).sin())).collect();
                    line(&pts);
                    text(31.0, 17.0, "+");
                }
                K::Vtri => {
                    line(&[(9.0, 30.0), (14.0, 23.0), (24.0, 37.0), (31.0, 27.0)]);
                    text(31.0, 16.0, "+");
                }
                K::Vpulse => {
                    line(&[(9.0, 36.0), (14.0, 36.0), (14.0, 24.0), (22.0, 24.0), (22.0, 36.0), (30.0, 36.0), (30.0, 24.0)]);
                    text(31.0, 16.0, "+");
                }
                _ => {
                    line(&[(20.0, 42.0), (20.0, 22.0)]);
                    filled(&[(20.0, 17.0), (15.0, 26.0), (25.0, 26.0)]);
                }
            }
        }
        K::Npn | K::Pnp => {
            line(&[(0.0, 30.0), (14.0, 30.0)]);
            line(&[(14.0, 16.0), (14.0, 44.0)]);
            line(&[(14.0, 24.0), (30.0, 12.0), (30.0, 0.0)]);
            line(&[(14.0, 36.0), (30.0, 48.0), (30.0, 60.0)]);
            if p.kind == K::Npn {
                filled(&[(30.0, 48.0), (21.0, 46.0), (25.0, 39.5)]);
            } else {
                filled(&[(16.0, 37.5), (25.0, 39.5), (21.0, 46.0)]);
            }
        }
        K::Nmos | K::Pmos => {
            line(&[(0.0, 30.0), (10.0, 30.0)]);
            line(&[(10.0, 17.0), (10.0, 43.0)]);
            line(&[(16.0, 13.0), (16.0, 47.0)]);
            line(&[(16.0, 18.0), (30.0, 18.0), (30.0, 0.0)]);
            line(&[(16.0, 42.0), (30.0, 42.0), (30.0, 60.0)]);
            line(&[(16.0, 30.0), (30.0, 30.0), (30.0, 42.0)]);
            if p.kind == K::Nmos {
                filled(&[(17.0, 30.0), (25.0, 26.0), (25.0, 34.0)]);
            } else {
                filled(&[(29.0, 30.0), (21.0, 26.0), (21.0, 34.0)]);
            }
        }
        K::OpAmp => {
            painter.add(egui::Shape::convex_polygon(vec![m(10.0, 4.0), m(10.0, 76.0), m(70.0, 40.0)], pal.part_fill, stroke));
            line(&[(0.0, 20.0), (10.0, 20.0)]);
            line(&[(0.0, 60.0), (10.0, 60.0)]);
            line(&[(70.0, 40.0), (80.0, 40.0)]);
            text(19.0, 20.0, "−");
            text(19.0, 60.0, "+");
        }
        K::Switch => {
            line(&[(0.0, 10.0), (18.0, 10.0)]);
            line(&[(42.0, 10.0), (60.0, 10.0)]);
            let open = p.params.first().is_some_and(|v| v.trim() == "0");
            line(&[(18.0, 10.0), if open { (40.0, 0.0) } else { (42.0, 10.0) }]);
            painter.circle_filled(m(18.0, 10.0), 2.6 * z, color);
            painter.circle_filled(m(42.0, 10.0), 2.6 * z, color);
        }
        K::Pot => {
            line(&[
                (0.0, 10.0),
                (12.0, 10.0),
                (15.0, 3.0),
                (21.0, 17.0),
                (27.0, 3.0),
                (33.0, 17.0),
                (39.0, 3.0),
                (45.0, 17.0),
                (48.0, 10.0),
                (60.0, 10.0),
            ]);
            line(&[(30.0, 40.0), (30.0, 26.0)]);
            filled(&[(30.0, 19.0), (26.0, 27.0), (34.0, 27.0)]);
        }
        K::Transformer => {
            for (x, lead, bulge) in [(20.0, 0.0, 1.0), (40.0, 60.0, -1.0)] {
                let mut pts = vec![(lead, 10.0), (x, 10.0)];
                for bump in 0..6 {
                    for s in 1..=6 {
                        let a = std::f32::consts::PI * s as f32 / 6.0;
                        pts.push((x + bulge * 5.0 * a.sin(), 15.0 + 10.0 * bump as f32 - 5.0 * a.cos()));
                    }
                }
                pts.push((lead, 70.0));
                line(&pts);
            }
            line(&[(28.5, 12.0), (28.5, 68.0)]);
            line(&[(31.5, 12.0), (31.5, 68.0)]);
        }
        K::Vcvs | K::Vccs | K::Cccs | K::Ccvs => {
            line(&[(0.0, 10.0), (14.0, 10.0)]);
            line(&[(0.0, 50.0), (14.0, 50.0)]);
            if matches!(p.kind, K::Cccs | K::Ccvs) {
                // The current to follow goes through, from c+ to c-.
                line(&[(14.0, 10.0), (14.0, 50.0)]);
                filled(&[(14.0, 36.0), (10.0, 28.0), (18.0, 28.0)]);
            } else {
                text(21.0, 10.0, "+");
                text(21.0, 50.0, "−");
            }
            line(&[(80.0, 10.0), (60.0, 10.0), (60.0, 14.0)]);
            line(&[(60.0, 46.0), (60.0, 50.0), (80.0, 50.0)]);
            painter.add(egui::Shape::convex_polygon(vec![m(60.0, 14.0), m(76.0, 30.0), m(60.0, 46.0), m(44.0, 30.0)], pal.part_fill, stroke));
            if matches!(p.kind, K::Vcvs | K::Ccvs) {
                text(60.0, 23.0, "+");
                text(60.0, 37.0, "−");
            } else {
                line(&[(60.0, 21.0), (60.0, 34.0)]);
                filled(&[(60.0, 40.0), (56.0, 32.0), (64.0, 32.0)]);
            }
        }
        K::ProbeDiff => {
            line(&[(0.0, 10.0), (10.0, 10.0)]);
            line(&[(0.0, 50.0), (10.0, 50.0)]);
            painter.add(egui::Shape::convex_polygon(
                vec![m(10.0, 2.0), m(40.0, 2.0), m(40.0, 58.0), m(10.0, 58.0)],
                pal.ok.gamma_multiply(0.18),
                Stroke::new(stroke.width, if selected { pal.accent } else { pal.ok }),
            ));
            text(18.0, 10.0, "+");
            text(18.0, 50.0, "−");
            text(26.0, 30.0, &p.label);
        }
        K::Label => {
            line(&[(0.0, 10.0), (8.0, 10.0)]);
            painter.add(egui::Shape::closed_line(vec![m(8.0, 10.0), m(15.0, 2.0), m(40.0, 2.0), m(40.0, 18.0), m(15.0, 18.0)], stroke));
            text(27.0, 10.0, &p.label);
        }
        K::Probe => {
            line(&[(0.0, 10.0), (8.0, 10.0)]);
            painter.add(egui::Shape::convex_polygon(
                vec![m(8.0, 10.0), m(15.0, 2.0), m(40.0, 2.0), m(40.0, 18.0), m(15.0, 18.0)],
                pal.ok.gamma_multiply(0.18),
                Stroke::new(stroke.width, if selected { pal.accent } else { pal.ok }),
            ));
            text(27.0, 10.0, &p.label);
        }
        K::Ammeter => {
            line(&[(0.0, 20.0), (6.0, 20.0)]);
            line(&[(34.0, 20.0), (40.0, 20.0)]);
            circle(20.0, 20.0, 14.0);
            text(20.0, 20.0, "A");
        }
        K::Generator => {
            line(&[(30.0, 0.0), (30.0, 6.0)]);
            line(&[(30.0, 54.0), (30.0, 60.0)]);
            case(4.0, 6.0, 56.0, 54.0);
            match p.params.first().map(|t| t.trim()) {
                Some("2") => line(&[(12.0, 38.0), (12.0, 22.0), (24.0, 22.0), (24.0, 38.0), (36.0, 38.0), (36.0, 22.0), (48.0, 22.0), (48.0, 38.0)]),
                Some("3") => line(&[(12.0, 30.0), (18.0, 20.0), (30.0, 40.0), (42.0, 20.0), (48.0, 30.0)]),
                _ => line(
                    &(0..=24).map(|k| (12.0 + 1.5 * k as f32, 30.0 - 10.0 * (k as f32 * std::f32::consts::TAU / 12.0).sin())).collect::<Vec<_>>(),
                ),
            }
            text(40.0, 13.0, "+");
        }
        K::Multimeter => {
            line(&[(10.0, 52.0), (10.0, 60.0)]);
            line(&[(50.0, 52.0), (50.0, 60.0)]);
            case(0.0, 0.0, 60.0, 52.0);
            display(5.0, 6.0, 55.0, 28.0);
            let shown = reading.map(|r| r.main.clone()).unwrap_or_else(|| "- - -".into());
            painter.text(m(30.0, 17.0), Align2::CENTER_CENTER, shown, FontId::monospace(11.0 * z.max(0.75)), LCD);
            text(10.0, 42.0, "+");
            text(50.0, 42.0, "-");
        }
        K::Scope | K::BodeMeter => {
            line(&[(0.0, 20.0), (8.0, 20.0)]);
            line(&[(0.0, 40.0), (8.0, 40.0)]);
            case(8.0, 2.0, 80.0, 58.0);
            display(30.0, 8.0, 74.0, 52.0);
            let wave: Vec<(f32, f32)> = if p.kind == K::Scope {
                (0..=28).map(|k| (32.0 + 1.43 * k as f32, 30.0 - 14.0 * (k as f32 * std::f32::consts::TAU / 14.0).sin())).collect()
            } else {
                vec![(32.0, 18.0), (52.0, 18.0), (58.0, 22.0), (72.0, 46.0)]
            };
            painter.add(egui::Shape::line(wave.iter().map(|q| m(q.0, q.1)).collect(), Stroke::new(1.4 * z.max(0.6), LCD)));
            let (a, b) = if p.kind == K::Scope { ("A", "B") } else { ("ent", "sal") };
            text(19.0, 20.0, a);
            text(19.0, 40.0, b);
        }
        K::Wattmeter => {
            line(&[(0.0, 20.0), (8.0, 20.0)]);
            line(&[(72.0, 20.0), (80.0, 20.0)]);
            line(&[(20.0, 52.0), (20.0, 60.0)]);
            line(&[(60.0, 52.0), (60.0, 60.0)]);
            case(8.0, 2.0, 72.0, 52.0);
            display(16.0, 8.0, 64.0, 30.0);
            let shown = reading.map(|r| r.main.clone()).unwrap_or_else(|| "W".into());
            painter.text(m(40.0, 19.0), Align2::CENTER_CENTER, shown, FontId::monospace(10.0 * z.max(0.75)), LCD);
            text(20.0, 42.0, "V+");
            text(60.0, 42.0, "V-");
        }
        K::Vthree => {
            for (y, name) in [(10.0, "R"), (30.0, "S"), (50.0, "T"), (70.0, "N")] {
                line(&[(44.0, y), (60.0, y)]);
                text(50.0, y - 6.0, name);
            }
            case(0.0, 0.0, 44.0, 80.0);
            circle(22.0, 40.0, 16.0);
            text(22.0, 40.0, "3~");
        }
        K::GateNot | K::Schmitt => {
            line(&[(0.0, 10.0), (14.0, 10.0)]);
            case(14.0, 0.0, 44.0, 20.0);
            if p.kind == K::Schmitt {
                line(&[(19.0, 15.0), (33.0, 15.0), (33.0, 5.0), (40.0, 5.0)]);
                line(&[(26.0, 15.0), (26.0, 5.0), (33.0, 5.0)]);
            } else {
                text(29.0, 10.0, "1");
            }
            circle(47.5, 10.0, 3.5);
            line(&[(51.0, 10.0), (60.0, 10.0)]);
        }
        K::GateAnd | K::GateOr | K::GateNand | K::GateNor | K::GateXor => {
            line(&[(0.0, 10.0), (12.0, 10.0)]);
            line(&[(0.0, 30.0), (12.0, 30.0)]);
            case(12.0, 0.0, 46.0, 40.0);
            text(
                29.0,
                20.0,
                match p.kind {
                    K::GateAnd | K::GateNand => "&",
                    K::GateXor => "=1",
                    _ => "≥1",
                },
            );
            if matches!(p.kind, K::GateNand | K::GateNor) {
                circle(49.5, 20.0, 3.5);
                line(&[(53.0, 20.0), (60.0, 20.0)]);
            } else {
                line(&[(46.0, 20.0), (60.0, 20.0)]);
            }
        }
        K::Text => {
            painter.text(
                m(0.0, 10.0),
                Align2::LEFT_CENTER,
                &p.label,
                FontId::proportional(14.0 * z.max(0.75)),
                if selected { pal.accent } else { pal.text },
            );
        }
        K::FlipD | K::FlipJk | K::Comparator | K::Adc4 | K::Dac4 | K::Counter4 | K::Timer555 | K::Block { .. } | K::Custom { .. } => {
            let [w, h] = p.kind.size();
            let inset = if p.kind == K::Timer555 { 8.0 } else { 0.0 };
            case(10.0, inset, w - 10.0, h - inset);
            for (index, pin) in p.kind.pins().into_iter().enumerate() {
                let [x, y] = pin.at;
                let name = p.pin_name(index);
                // A short lead from the pin to the case, and its name inside.
                let (lead, name_at) = match pin.dir {
                    1 => ((10.0, y), (if name.len() > 3 { 27.0 } else { 23.0 }, y)),
                    0 => ((w - 10.0, y), (w - if name.len() > 3 { 27.0 } else { 23.0 }, y)),
                    3 => ((x, inset), (x, inset + 10.0)),
                    _ => ((x, h - inset), (x, h - inset - 10.0)),
                };
                line(&[(x, y), lead]);
                if name == "CLK" && pin.dir == 1 {
                    line(&[(10.0, y - 5.0), (17.0, y), (10.0, y + 5.0)]);
                } else {
                    text(name_at.0, name_at.1, &name);
                }
            }
        }
    }
    // What a wattmeter adds to its number: apparent power and power factor.
    if let Some(r) = reading.filter(|r| !r.more.is_empty()) {
        let size = p.size();
        let body = Rect::from_min_size(to(o), Vec2::new(size[0], size[1]) * z);
        painter.text(body.center_top() - Vec2::new(0.0, 4.0 + 14.0 * z.max(0.75)), Align2::CENTER_BOTTOM, r.more.join("   "), font.clone(), pal.ok);
    }
    // The name and the value, beside the part where they do not cover its pins.
    if !matches!(p.kind, K::Ground | K::Label | K::Probe | K::ProbeDiff | K::Text) {
        let size = p.size();
        let body = Rect::from_min_size(to(o), Vec2::new(size[0], size[1]) * z);
        let summary = p.summary();
        let above = matches!(
            p.kind,
            K::OpAmp
                | K::Wattmeter
                | K::GateNot
                | K::Schmitt
                | K::GateAnd
                | K::GateOr
                | K::GateNand
                | K::GateNor
                | K::GateXor
                | K::FlipD
                | K::FlipJk
                | K::Comparator
                | K::Adc4
                | K::Dac4
                | K::Counter4
                | K::Block { .. }
                | K::Custom { .. }
        ) || (matches!(p.kind, K::Resistor | K::Capacitor | K::Inductor | K::Diode | K::Led | K::Zener | K::Switch | K::Ammeter)
            && size[0] > size[1]);
        if above {
            painter.text(body.center_top() - Vec2::new(0.0, 2.0), Align2::CENTER_BOTTOM, &p.label, font.clone(), pal.text);
            painter.text(body.center_bottom() + Vec2::new(0.0, 2.0), Align2::CENTER_TOP, summary, font, pal.dim);
        } else {
            painter.text(body.right_center() + Vec2::new(4.0, -8.0 * z.max(0.75)), Align2::LEFT_CENTER, &p.label, font.clone(), pal.text);
            painter.text(body.right_center() + Vec2::new(4.0, 8.0 * z.max(0.75)), Align2::LEFT_CENTER, summary, font, pal.dim);
        }
    }
}
