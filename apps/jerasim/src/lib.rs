//! JeraSim: logic circuits, Karnaugh maps and Moore/Mealy machines on Android phones and
//! tablets (and in a desktop window, for trying things out). One egui app; the engine does the
//! sums. At start the user picks one of two looks (see `theme`).

mod analog_ui;
#[cfg(target_os = "android")]
mod android;
mod circuit_ui;
pub mod files;
mod fsm_ui;
mod kmap_ui;
mod ladder_ui;
mod logo;
mod pic_ui;
mod route;
pub mod theme;
mod view;

use egui::{Align2, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use files::Store;
use jerasim_engine::{Project, Tool};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use theme::{Palette, Skin};

pub const APP_ID: &str = "JeraSim";

/// Shown in Ayuda so it's clear which build is installed. Set at build time by packaging.
pub const BUILD: &str = match option_env!("JERASIM_BUILD") {
    Some(b) => b,
    None => "local",
};
const SAVE_KEY: &str = "jerasim";

/// What the shell can ask of the platform: on Android the activity, on the desktop nothing.
pub trait Platform {
    /// The window's content rect in pixels (left, top, right, bottom): the part the system bars
    /// and the on-screen keyboard leave.
    fn content_rect(&self) -> Option<[i32; 4]> {
        None
    }
    fn soft_keyboard(&self, _show: bool) {}
    /// Whether files can be copied to and from the public Download/JeraSim folder.
    fn has_downloads(&self) -> bool {
        false
    }
    fn export_to_downloads(&self, _name: &str, _bytes: &[u8]) -> Result<String, String> {
        Err("no disponible".into())
    }
    fn list_downloads(&self) -> Vec<String> {
        Vec::new()
    }
    fn read_download(&self, _name: &str) -> Result<Vec<u8>, String> {
        Err("no disponible".into())
    }
    /// The browser: there is no folder, files come in through its file chooser (`pick_file`,
    /// then `take_opened_file`) and go out as downloads (`export_to_downloads`).
    fn can_pick_file(&self) -> bool {
        false
    }
    fn pick_file(&self) {}
    /// Opens a web page in the device's browser. False when the platform leaves it to egui.
    fn open_url(&self, _url: &str) -> bool {
        false
    }
    /// A file just handed to the app via «Abrir con»/«Compartir», or picked with `pick_file`.
    fn take_opened_file(&self) -> Option<(String, Vec<u8>)> {
        None
    }

    /// Whether the project being worked on comes back the next time the app opens. On the web it
    /// does not: only what the user saves (downloads) is kept.
    fn keeps_session(&self) -> bool {
        true
    }
    /// Told whenever there start or stop being changes not saved, so the web page can ask before
    /// it is closed.
    fn set_unsaved(&self, _unsaved: bool) {}
}

pub struct NoPlatform;
impl Platform for NoPlatform {}

/// A name as it is searched for: lower case and without accents.
pub(crate) fn plain(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

/// What a page gets from the shell.
pub(crate) struct Env<'a> {
    pub pal: &'a Palette,
    pub skin: Skin,
    pub touch: bool,
    pub wide: bool,
    /// A message to show for a moment (text, is it an error).
    pub say: &'a mut Option<(String, bool)>,
    /// A page asks to show another one.
    pub goto: &'a mut Option<Tool>,
    /// The user's own models and parts.
    pub library: &'a mut jerasim_engine::userlib::UserLib,
    /// In a Karnaugh exercise not yet revealed: hide the minimal solution on the page.
    pub hide_solution: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
enum Tab {
    #[default]
    Circuit,
    Fsm,
    Kmap,
    Analog,
    Ladder,
    Pic,
}

impl From<Tool> for Tab {
    fn from(t: Tool) -> Tab {
        match t {
            Tool::Circuit => Tab::Circuit,
            Tool::Fsm => Tab::Fsm,
            Tool::Kmap => Tab::Kmap,
            Tool::Analog => Tab::Analog,
            Tool::Ladder => Tab::Ladder,
            Tool::Pic => Tab::Pic,
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    skin: Option<Skin>,
    remember: bool,
    project: Option<String>,
    file_name: String,
    tab: Tab,
    /// The user's own library of models and parts, as text.
    #[serde(default)]
    library: String,
}

enum Dialog {
    Open,
    SaveAs,
    Examples,
    Exercises,
    Library,
    Help,
    /// There are changes not saved; this is what was asked for.
    Unsaved(Box<(Project, String)>),
}

/// An exercise being worked on: which, with which values, and what has been answered.
struct Practice {
    index: usize,
    seed: u32,
    given: Vec<String>,
    marks: Vec<Option<bool>>,
    checked: bool,
    solution: Option<Result<Vec<f64>, String>>,
}

pub struct App {
    project: Project,
    /// The name it was saved under; empty for a project never saved.
    file_name: String,
    /// The project as last saved or opened, to tell whether there are changes.
    clean: Project,
    /// What the platform was last told about changes not saved.
    unsaved_told: bool,
    skin: Option<Skin>,
    remember: bool,
    tab: Tab,
    circuit: circuit_ui::CircuitUi,
    fsm: fsm_ui::FsmUi,
    kmap: kmap_ui::KmapUi,
    analog: analog_ui::AnalogUi,
    ladder: ladder_ui::LadderUi,
    pic: pic_ui::PicUi,
    store: Store,
    platform: Box<dyn Platform>,
    dialog: Option<Dialog>,
    save_name: String,
    toast: Option<(String, bool, f64)>,
    /// Undo: the project as it was before each change, the newest last; and what was undone.
    past: Vec<Project>,
    future: Vec<Project>,
    seen: Project,
    keyboard_shown: bool,
    styled_for: Option<(Skin, bool)>,
    touch: bool,
    /// A picture of the screen that was asked for, when it arrives.
    shot: std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>>>,
    exports: u32,
    practice: Option<Practice>,
    library: jerasim_engine::userlib::UserLib,
    /// The library as it is being edited in its window.
    library_text: String,
}

fn insets(rect: [i32; 4], screen_px: [f32; 2], ppp: f32) -> [f32; 4] {
    let [l, t, r, b] = rect;
    let ppp = ppp.max(0.1);
    [(l.max(0) as f32) / ppp, (t.max(0) as f32) / ppp, ((screen_px[0] - r as f32).max(0.0)) / ppp, ((screen_px[1] - b as f32).max(0.0)) / ppp]
}

/// Android's Back closes what Escape closes on the desktop.
pub fn back_is_escape(raw: &mut egui::RawInput) {
    for event in &mut raw.events {
        if let egui::Event::Key { key, .. } = event
            && *key == egui::Key::BrowserBack
        {
            *key = egui::Key::Escape;
        }
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, platform: Box<dyn Platform>, data_dir: PathBuf) -> Self {
        Self::with_store(cc, platform, Store::new(data_dir))
    }

    pub fn with_store(cc: &eframe::CreationContext<'_>, platform: Box<dyn Platform>, store: Store) -> Self {
        let mut saved: Saved = cc.storage.and_then(|s| eframe::get_value(s, SAVE_KEY)).unwrap_or_default();
        if !platform.keeps_session() {
            // A fresh start every time: the look and the user's own library are kept, the last
            // project is not.
            saved.project = None;
            saved.file_name.clear();
        }
        let restored = saved.project.as_deref().and_then(|j| Project::from_json(j).ok());
        let first_run = restored.is_none();
        let project = restored.unwrap_or_else(|| jerasim_engine::examples().into_iter().next().map(|e| e.1).unwrap_or_default());
        let clean = if saved.file_name.is_empty() {
            project.clone()
        } else {
            store.read(&saved.file_name).ok().and_then(|t| Project::from_json(&t).ok()).unwrap_or_else(|| project.clone())
        };
        let mut app = Self {
            tab: if first_run { project.tool.into() } else { saved.tab },
            project,
            file_name: saved.file_name,
            clean,
            skin: saved.skin.filter(|_| saved.remember),
            remember: saved.remember,
            circuit: Default::default(),
            fsm: Default::default(),
            kmap: Default::default(),
            analog: Default::default(),
            ladder: Default::default(),
            pic: Default::default(),
            store,
            platform,
            dialog: None,
            save_name: String::new(),
            toast: None,
            past: Vec::new(),
            future: Vec::new(),
            seen: Project::default(),
            keyboard_shown: false,
            styled_for: None,
            touch: cfg!(target_os = "android"),
            shot: Default::default(),
            exports: 0,
            practice: None,
            library: jerasim_engine::userlib::UserLib::parse(&saved.library),
            library_text: String::new(),
            unsaved_told: false,
        };
        app.startup_env();
        app.seen = app.project.clone();
        app.past.clear();
        if !app.platform.keeps_session() && app.skin.is_some() {
            app.say("En la web no se guarda nada solo: «Guardar» descarga el proyecto y «Abrir» lo vuelve a cargar.", false);
        }
        app
    }

    /// Desktop preview only: JERASIM_SKIN (banco/trazo), JERASIM_EXAMPLE (part of a name),
    /// JERASIM_TAB (circuito/estados/karnaugh/analogico) and JERASIM_SUB (tabla/simular/diseño)
    /// open the app straight on a page, to look at it.
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    fn startup_env(&mut self) {
        let var = |k: &str| std::env::var(k).ok();
        match var("JERASIM_SKIN").as_deref() {
            Some("banco") => self.skin = Some(Skin::Banco),
            Some("trazo") => self.skin = Some(Skin::Trazo),
            Some("elegir") => self.skin = None,
            _ => {}
        }
        if let Some(name) = var("JERASIM_EXAMPLE")
            && let Some((_, p)) = jerasim_engine::examples().into_iter().find(|e| e.1.name.contains(&name))
        {
            self.load(p, String::new());
        }
        if let Some(text) = var("JERASIM_LIBRARY").and_then(|path| std::fs::read_to_string(path).ok()) {
            self.library = jerasim_engine::userlib::UserLib::parse(&text);
        }
        if let Some(index) = var("JERASIM_EXERCISE").and_then(|v| v.parse().ok()) {
            self.start_practice(index, 7);
        }
        match var("JERASIM_TAB").as_deref() {
            Some("circuito") => self.tab = Tab::Circuit,
            Some("estados") => self.tab = Tab::Fsm,
            Some("karnaugh") => self.tab = Tab::Kmap,
            Some("analogico") => self.tab = Tab::Analog,
            Some("escalera") => self.tab = Tab::Ladder,
            Some("micro") => self.tab = Tab::Pic,
            _ => {}
        }
        if var("JERASIM_EDIT").is_some() {
            self.ladder.open_editor();
        }
        if let Some(sub) = var("JERASIM_SUB").filter(|_| self.tab == Tab::Analog) {
            self.analog.open_sub(&sub, &mut self.project);
        } else if let Some(sub) = var("JERASIM_SUB") {
            self.fsm.open_sub(&sub);
            if sub == "circuito" {
                self.fsm.generate(&mut self.project);
                self.tab = Tab::Circuit;
            }
        }
    }
    #[cfg(any(target_os = "android", target_arch = "wasm32"))]
    fn startup_env(&mut self) {}

    /// Hands a file to the user: to Download/JeraSim on Android, as a download in the browser,
    /// and beside the projects elsewhere.
    fn save_bytes(&mut self, kind: &str, bytes: &[u8]) {
        self.exports += 1;
        let base = if self.file_name.is_empty() { "JeraSim".to_string() } else { files::clean_name(&self.file_name) };
        let (stem, ext) = kind.rsplit_once('.').unwrap_or((kind, "dat"));
        let file = format!("{base} {stem} {}.{ext}", self.exports);
        let result = if self.platform.has_downloads() || self.platform.can_pick_file() {
            self.platform
                .export_to_downloads(&file, bytes)
                .map(|_| if self.platform.can_pick_file() { format!("Descargado {file}") } else { format!("Guardado en Descargas/JeraSim/{file}") })
        } else {
            self.store.write_raw(&file, bytes).map(|p| format!("Guardado en {}", self.store.display(&p)))
        };
        match result {
            Ok(done) => self.say(done, false),
            Err(e) => self.say(format!("No se pudo guardar {file}: {e}"), true),
        }
    }

    fn say(&mut self, text: impl Into<String>, error: bool) {
        self.toast = Some((text.into(), error, -1.0));
    }

    /// Whether there are changes to save. Flipping a switch is using the circuit, not editing it.
    fn dirty(&self) -> bool {
        let switches_off = |p: &Project| {
            let mut p = p.clone();
            p.circuit.comps.iter_mut().for_each(|c| c.on = false);
            p
        };
        self.project != self.clean && switches_off(&self.project) != switches_off(&self.clean)
    }

    /// Puts a project on screen (opened, an example, or a new one).
    /// Opens one of the examples by its name (or the start of it), as a link from the guides
    /// asks: «…/jerasim/?ejemplo=Temporizador 555 astable». False when there is none like it.
    pub fn open_example(&mut self, name: &str) -> bool {
        let wanted = name.trim().to_lowercase();
        if wanted.is_empty() {
            return false;
        }
        let all = jerasim_engine::examples();
        let found =
            all.iter().find(|e| e.1.name.to_lowercase() == wanted).or_else(|| all.iter().find(|e| e.1.name.to_lowercase().starts_with(&wanted)));
        match found {
            Some((_, p)) => {
                self.load(p.clone(), String::new());
                self.say(format!("Ejemplo: {}", p.name), false);
                true
            }
            None => {
                self.say(format!("No hay ningún ejemplo llamado «{}»", name.trim()), true);
                false
            }
        }
    }

    fn load(&mut self, project: Project, file_name: String) {
        self.tab = project.tool.into();
        self.clean = project.clone();
        self.project = project;
        self.file_name = file_name;
        self.circuit.reset();
        self.fsm.reset();
        self.analog.reset();
        self.ladder.reset();
        self.pic.reset();
        self.dialog = None;
        self.seen = self.project.clone();
        self.past.clear();
        self.future.clear();
    }

    /// The same, asking first when there are changes that were not saved.
    /// Starts an exercise: its circuit with the values `seed` picks, and nothing answered yet.
    fn start_practice(&mut self, index: usize, seed: u32) {
        let Some(ex) = jerasim_engine::exercise::EXERCISES.get(index) else { return };
        let Some(project) = ex.project(seed) else { return };
        self.practice = Some(Practice {
            index,
            seed,
            given: vec![String::new(); ex.questions.len()],
            marks: vec![None; ex.questions.len()],
            checked: false,
            solution: None,
        });
        self.load_asking(project, String::new());
    }

    /// The window of the exercise in hand: its statement, a box for each answer and the marks.
    fn practice_window(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(practice) = &mut self.practice else { return };
        let Some(ex) = jerasim_engine::exercise::EXERCISES.get(practice.index) else { return };
        // Only while its circuit is the one on the sheet.
        if self.project.name != format!("Ejercicio: {}", ex.name) || self.dialog.is_some() {
            return;
        }
        let (mut open, mut again) = (true, false);
        egui::Window::new(format!("Ejercicio: {}", ex.name))
            .id(egui::Id::unique("practice"))
            .open(&mut open)
            .collapsible(true)
            .default_width(360.0)
            .default_pos(ctx.content_rect().right_top() + Vec2::new(-400.0, 120.0))
            .show(ctx, |ui| {
                ui.label(ex.statement);
                ui.label(
                    RichText::new("Los valores están en el esquema. Escribe los resultados como en una pieza: 4.7k, 2.5m, 330u…")
                        .color(pal.dim)
                        .small(),
                );
                ui.add_space(4.0);
                for (k, question) in ex.questions.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.add(egui::TextEdit::singleline(&mut practice.given[k]).hint_text("resultado").desired_width(80.0)).changed() {
                            practice.marks[k] = None;
                        }
                        ui.label(if question.unit.is_empty() { question.text.to_string() } else { format!("{} ({})", question.text, question.unit) });
                        match (practice.checked, practice.marks[k]) {
                            (true, Some(true)) => ui.colored_label(pal.ok, "Bien"),
                            (true, Some(false)) => ui.colored_label(pal.error, "Revisa"),
                            (true, None) if !practice.given[k].trim().is_empty() => ui.colored_label(pal.error, "No es un número"),
                            _ => ui.label(""),
                        };
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Comprobar").clicked() {
                        match ex.answers(&self.project) {
                            Ok(right) => {
                                for (k, question) in ex.questions.iter().enumerate() {
                                    practice.marks[k] = jerasim_engine::exercise::check(&practice.given[k], right[k], question.tolerance);
                                }
                                practice.checked = true;
                            }
                            Err(e) => practice.solution = Some(Err(e)),
                        }
                    }
                    if ui.button("Ver solución").clicked() {
                        practice.solution = Some(ex.answers(&self.project));
                    }
                    again = ui.button("Otros valores").on_hover_text("El mismo ejercicio con otros números").clicked();
                });
                if practice.checked && practice.marks.iter().all(|m| *m == Some(true)) {
                    ui.colored_label(pal.ok, "Todo bien. Pulsa «Otros valores» para otro igual con números distintos.");
                }
                match &practice.solution {
                    Some(Ok(right)) => {
                        ui.separator();
                        for (question, v) in ex.questions.iter().zip(right) {
                            ui.label(
                                RichText::new(if question.unit.is_empty() {
                                    format!("{} = {}", question.text, v.round())
                                } else {
                                    format!("{} = {}", question.text, jerasim_engine::analog::format_value(*v, question.unit))
                                })
                                .monospace(),
                            );
                        }
                        ui.label(
                            RichText::new("En la pestaña Analógico, «Simular» en Punto de trabajo y «Pasos del cálculo» enseñan cómo sale.")
                                .color(pal.dim)
                                .small(),
                        );
                    }
                    Some(Err(e)) => {
                        ui.colored_label(pal.error, format!("No se puede corregir: {e}."));
                    }
                    None => {}
                }
            });
        if again {
            let (index, seed) = (practice.index, practice.seed.wrapping_add(1));
            // Another try of the same exercise replaces this one without asking.
            self.clean = self.project.clone();
            self.start_practice(index, seed);
        } else if !open {
            self.practice = None;
        }
    }

    fn load_asking(&mut self, project: Project, file_name: String) {
        if self.dirty() {
            self.dialog = Some(Dialog::Unsaved(Box::new((project, file_name))));
        } else {
            self.load(project, file_name);
        }
    }

    fn save_as(&mut self, name: &str) -> bool {
        self.project.name = name.trim().to_string();
        self.project.tool = match self.tab {
            Tab::Fsm => Tool::Fsm,
            Tab::Kmap => Tool::Kmap,
            Tab::Analog => Tool::Analog,
            Tab::Ladder => Tool::Ladder,
            Tab::Pic => Tool::Pic,
            _ => Tool::Circuit,
        };
        let web = self.platform.can_pick_file();
        let result = self.project.to_json().and_then(|text| {
            if web {
                let file = format!("{}.{}", files::clean_name(name), files::EXT);
                self.platform.export_to_downloads(&file, text.as_bytes()).map(|_| format!("Descargado {file}"))
            } else {
                self.store.write(name, &text).map(|p| format!("Guardado en {}", self.store.display(&p)))
            }
        });
        match result {
            Ok(done) => {
                self.file_name = files::clean_name(name);
                self.clean = self.project.clone();
                self.say(done, false);
                true
            }
            Err(e) => {
                self.say(format!("No se pudo guardar: {e}"), true);
                false
            }
        }
    }

    fn save(&mut self) {
        if self.file_name.is_empty() {
            self.save_name = if self.project.name.is_empty() { "mi circuito".into() } else { self.project.name.clone() };
            self.dialog = Some(Dialog::SaveAs);
        } else {
            let name = self.file_name.clone();
            self.save_as(&name);
        }
    }

    /// Steps back (or forward again) through the changes made to the project.
    fn undo(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.past, &mut self.future) } else { (&mut self.future, &mut self.past) };
        if let Some(p) = from.pop() {
            to.push(std::mem::replace(&mut self.project, p));
            self.seen = self.project.clone();
            self.circuit.after_undo();
        }
    }

    /// Remembers the project as it was whenever it has changed and no finger is down.
    fn track_changes(&mut self, ctx: &egui::Context) {
        if self.project != self.seen && !ctx.input(|i| i.pointer.any_down()) {
            self.past.push(std::mem::replace(&mut self.seen, self.project.clone()));
            if self.past.len() > 100 {
                self.past.remove(0);
            }
            self.future.clear();
        }
    }

    /// A file that came from outside (another app, Descargas): checked, kept in the app's folder
    /// and opened.
    fn open_bytes(&mut self, name: &str, bytes: &[u8]) {
        let text = jerasim_engine::decode_text(bytes);
        let ext = std::path::Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        match ext.as_str() {
            // A schematic from a SPICE editor: converted to a list of connections.
            "asc" => match jerasim_engine::asc::to_netlist(&text) {
                Ok(list) => {
                    self.project.netlist = list;
                    self.tab = Tab::Analog;
                    self.analog.open_list();
                    self.say(format!("{name} convertido a lista de conexiones: pulsa Simular"), false);
                }
                Err(e) => self.say(format!("No se pudo convertir {name}: {e}"), true),
            },
            "cir" | "net" | "sp" | "spice" | "ckt" | "txt" => {
                self.project.netlist = text;
                self.tab = Tab::Analog;
                self.analog.open_list();
                self.say(format!("Abierto {name} como lista de conexiones"), false);
            }
            // Models and subcircuits: added to the list that is there.
            "lib" | "sub" | "mod" | "model" | "inc" => {
                if !self.project.netlist.ends_with('\n') && !self.project.netlist.is_empty() {
                    self.project.netlist.push('\n');
                }
                self.project.netlist.push_str(&format!("* --- {name} ---\n{text}\n"));
                // And into the user's library, to use them on the sheet too.
                let (models, parts) = self.library.merge(jerasim_engine::userlib::UserLib::parse(&text));
                self.tab = Tab::Analog;
                self.analog.open_list();
                self.say(format!("{name}: {models} modelos y {parts} elementos añadidos a tu biblioteca, y su texto al final de la lista"), false);
            }
            _ => match Project::from_json(&text) {
                Ok(p) => {
                    let stem = std::path::Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or("importado").to_string();
                    let kept = self.store.write(&stem, &text).is_ok();
                    self.load_asking(p, if kept { files::clean_name(&stem) } else { String::new() });
                    self.say(format!("Abierto {name}"), false);
                }
                Err(e) => self.say(format!("No se pudo abrir {name}: {e}"), true),
            },
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui, pal: &Palette, skin: Skin) {
        ui.horizontal_wrapped(|ui| {
            let (r, p) = ui.allocate_painter(Vec2::splat(30.0), Sense::hover());
            logo::paint(&p, r.rect, pal.rounding as f32);
            ui.label(RichText::new("JeraSim").strong());
            let name = if self.file_name.is_empty() { "sin guardar".to_string() } else { self.file_name.clone() };
            ui.label(RichText::new(format!("{name}{}", if self.dirty() { " •" } else { "" })).color(pal.dim));
            ui.separator();
            let narrow = ui.ctx().content_rect().width() < 700.0;
            let mut act = None;
            let items = ["Nuevo", "Abrir", "Guardar", "Guardar como", "Ejemplos", "Ejercicios", "Exportar imagen"];
            if narrow {
                ui.menu_button("Archivo", |ui| {
                    for (k, name) in items.iter().enumerate() {
                        if ui.button(*name).clicked() {
                            act = Some(k);
                            ui.close();
                        }
                    }
                });
            } else {
                for (k, name) in items.iter().enumerate() {
                    if ui.button(*name).clicked() {
                        act = Some(k);
                    }
                }
            }
            match act {
                Some(0) => self.load_asking(Project::default(), String::new()),
                Some(1) => self.dialog = Some(Dialog::Open),
                Some(2) => self.save(),
                Some(3) => {
                    self.save_name = if self.file_name.is_empty() { "mi circuito".into() } else { self.file_name.clone() };
                    self.dialog = Some(Dialog::SaveAs);
                }
                Some(4) => self.dialog = Some(Dialog::Examples),
                Some(5) => self.dialog = Some(Dialog::Exercises),
                Some(6) => {
                    // The next frame, as it is painted, comes back as a picture.
                    let (slot, ctx) = (self.shot.clone(), ui.ctx().clone());
                    ui.ctx().request_screenshot(move |image| {
                        if let Ok(mut s) = slot.lock() {
                            *s = Some(image);
                        }
                        ctx.request_repaint();
                    });
                }
                _ => {}
            }
            if ui.add_enabled(!self.past.is_empty(), egui::Button::new("Deshacer")).clicked() {
                self.undo(true);
            }
            if ui.add_enabled(!self.future.is_empty(), egui::Button::new("Rehacer")).clicked() {
                self.undo(false);
            }
            if ui.button("Interfaz").on_hover_text("Cambiar entre Banco de trabajo y Esquema clásico").clicked() {
                self.skin = None;
            }
            if ui.button("Ayuda").clicked() {
                self.dialog = Some(Dialog::Help);
            }
            if skin == Skin::Trazo {
                ui.separator();
                self.tabs(ui);
            }
        });
    }

    fn tabs(&mut self, ui: &mut egui::Ui) {
        let narrow = ui.ctx().content_rect().width() < 700.0;
        for (t, name) in [
            (Tab::Circuit, "Circuito"),
            (Tab::Fsm, if narrow { "Estados" } else { "Máquina de estados" }),
            (Tab::Kmap, "Karnaugh"),
            (Tab::Analog, "Analógico"),
            (Tab::Ladder, "Automatización"),
            (Tab::Pic, "Micro"),
        ] {
            if ui.selectable_label(self.tab == t, name).clicked() {
                self.tab = t;
            }
        }
    }

    /// The first screen: which of the two looks to work with.
    fn chooser(&mut self, ui: &mut egui::Ui, inner: Rect) {
        let pal = Skin::Banco.palette();
        ui.painter().rect_filled(inner, 0.0, pal.chrome);
        let wide = inner.width() >= 700.0;
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner.shrink(16.0)), |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(if wide { 30.0 } else { 6.0 });
                    let (r, p) = ui.allocate_painter(Vec2::splat(96.0), Sense::hover());
                    logo::paint(&p, r.rect, 20.0);
                    ui.label(RichText::new("JeraSim").size(28.0).strong());
                    ui.label(RichText::new("¿Con qué interfaz quieres trabajar?").size(17.0));
                    ui.add_space(10.0);
                });
                let card = Vec2::new(if wide { (ui.available_width() - 24.0) / 2.0 } else { ui.available_width() }.min(460.0), 250.0);
                let mut picked = None;
                let total = if wide { card.x * 2.0 + 16.0 } else { card.x };
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                    for skin in [Skin::Banco, Skin::Trazo] {
                        let (resp, painter) = ui.allocate_painter(card, Sense::click());
                        let sp = skin.palette();
                        let rect = resp.rect;
                        let border = if resp.hovered() { Stroke::new(2.5, pal.accent) } else { Stroke::new(1.0, pal.dim) };
                        painter.rect_filled(rect, 10.0, egui::Color32::WHITE);
                        painter.rect_stroke(rect, 10.0, border, egui::StrokeKind::Inside);
                        // A small picture of the look.
                        let pic = Rect::from_min_size(rect.min + Vec2::splat(12.0), Vec2::new(rect.width() - 24.0, 130.0));
                        painter.rect_filled(pic, sp.rounding as f32, sp.canvas);
                        painter.rect_filled(Rect::from_min_size(pic.min, Vec2::new(pic.width(), 18.0)), 0.0, sp.chrome);
                        for k in 0..6 {
                            painter.rect_filled(
                                Rect::from_min_size(pic.min + Vec2::new(6.0 + 22.0 * k as f32, 4.0), Vec2::new(16.0, 10.0)),
                                sp.rounding as f32 / 3.0,
                                sp.part.gamma_multiply(0.45),
                            );
                        }
                        let mut sheet = Rect::from_min_max(pic.min + Vec2::new(0.0, 18.0), pic.max);
                        if skin == Skin::Banco {
                            let bins = Rect::from_min_size(sheet.min, Vec2::new(52.0, sheet.height()));
                            painter.rect_filled(bins, 0.0, sp.chrome);
                            for k in 0..5 {
                                painter.rect_filled(
                                    Rect::from_min_size(bins.min + Vec2::new(6.0, 8.0 + 18.0 * k as f32), Vec2::new(40.0, 10.0)),
                                    3.0,
                                    sp.part.gamma_multiply(0.3),
                                );
                            }
                            sheet.min.x += 52.0;
                        }
                        view::grid(&painter.with_clip_rect(sheet), sheet, &view::View { pan: Vec2::ZERO, zoom: 0.8 }, sp.grid, skin == Skin::Banco);
                        let c = sheet.center();
                        let gate = Rect::from_center_size(c, Vec2::new(40.0, 30.0));
                        painter.rect_filled(gate, sp.rounding as f32, sp.part_fill);
                        painter.rect_stroke(gate, sp.rounding as f32, Stroke::new(1.6, sp.part), egui::StrokeKind::Middle);
                        painter.text(c, Align2::CENTER_CENTER, "&", FontId::proportional(15.0), sp.text);
                        for dy in [-8.0, 8.0] {
                            painter.line_segment(
                                [Pos2::new(gate.min.x - 46.0, c.y + dy), Pos2::new(gate.min.x, c.y + dy)],
                                Stroke::new(1.8, if dy < 0.0 { sp.wire_on } else { sp.wire }),
                            );
                        }
                        painter.line_segment([Pos2::new(gate.max.x, c.y), Pos2::new(gate.max.x + 46.0, c.y)], Stroke::new(1.8, sp.wire));
                        painter.text(
                            Pos2::new(rect.min.x + 14.0, pic.max.y + 12.0),
                            Align2::LEFT_TOP,
                            skin.title(),
                            FontId::proportional(19.0),
                            pal.text,
                        );
                        let galley = painter.layout(skin.about().to_string(), FontId::proportional(13.5), pal.dim, rect.width() - 28.0);
                        painter.galley(Pos2::new(rect.min.x + 14.0, pic.max.y + 40.0), galley, pal.dim);
                        if resp.clicked() {
                            picked = Some(skin);
                        }
                        ui.add_space(8.0);
                    }
                });
                ui.vertical_centered(|ui| {
                    ui.add_space(10.0);
                    ui.checkbox(&mut self.remember, "Recordar mi elección (se puede cambiar con el botón «Interfaz»)");
                    ui.label(
                        RichText::new("Las dos hacen lo mismo y abren los mismos archivos: solo cambia cómo se ve y dónde están las cosas.")
                            .color(pal.dim)
                            .small(),
                    );
                });
                if picked.is_some() {
                    self.skin = picked;
                    self.styled_for = None;
                }
            });
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(dialog) = self.dialog.take() else { return };
        let mut open = true;
        let mut keep = true;
        let centre = |w: egui::Window<'static>| w.collapsible(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).resizable(false);
        match &dialog {
            Dialog::Open => {
                centre(egui::Window::new("Abrir")).open(&mut open).show(ctx, |ui| {
                    ui.set_width(ui.available_width().min(380.0));
                    egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                        if self.platform.can_pick_file() {
                            if ui.button("Elegir un archivo de este dispositivo (.jsim, .asc, .cir, .lib)").clicked() {
                                self.platform.pick_file();
                                keep = false;
                            }
                            ui.label(
                                RichText::new("En la versión web los proyectos no se quedan en una carpeta: «Guardar» los descarga y aquí se vuelven a abrir. Lo que tengas en pantalla se conserva en este navegador.")
                                    .color(pal.dim)
                                    .small(),
                            );
                            return;
                        }
                        ui.label(RichText::new("En la carpeta de JeraSim").strong());
                        let names = self.store.list();
                        if names.is_empty() {
                            ui.label(RichText::new("Todavía no has guardado ningún proyecto.").color(pal.dim));
                        }
                        for name in names {
                            ui.horizontal(|ui| {
                                if ui.button("Abrir").clicked() {
                                    match self.store.read(&name).and_then(|t| Project::from_json(&t)) {
                                        Ok(p) => {
                                            self.load_asking(p, name.clone());
                                            keep = matches!(self.dialog, Some(Dialog::Unsaved(_)));
                                        }
                                        Err(e) => self.say(format!("No se pudo abrir {name}: {e}"), true),
                                    }
                                }
                                if ui.button("🗑").on_hover_text("Borrar el archivo").clicked() {
                                    match self.store.delete(&name) {
                                        Ok(()) => self.say(format!("Borrado {name}"), false),
                                        Err(e) => self.say(format!("No se pudo borrar: {e}"), true),
                                    }
                                }
                                ui.label(&name);
                            });
                        }
                        if self.platform.has_downloads() {
                            ui.separator();
                            ui.label(RichText::new("En Descargas/JeraSim").strong());
                            let suffix = format!(".{}", files::EXT);
                            let found: Vec<String> = self.platform.list_downloads().into_iter().filter(|n| n.ends_with(&suffix) || [".asc", ".cir", ".net", ".lib", ".sub"].iter().any(|e| n.to_lowercase().ends_with(e))).collect();
                            if found.is_empty() {
                                ui.label(RichText::new("No hay archivos .jsim, .asc, .cir ni .lib ahí.").color(pal.dim));
                            }
                            for name in found {
                                ui.horizontal(|ui| {
                                    if ui.button("Traer y abrir").clicked() {
                                        match self.platform.read_download(&name) {
                                            Ok(bytes) => {
                                                self.open_bytes(&name, &bytes);
                                                keep = matches!(self.dialog, Some(Dialog::Unsaved(_)));
                                            }
                                            Err(e) => self.say(format!("No se pudo leer {name}: {e}"), true),
                                        }
                                    }
                                    ui.label(&name);
                                });
                            }
                        }
                        ui.separator();
                        ui.label(RichText::new("Desde otra app: toca un archivo .jsim en tu gestor de archivos (o en un correo) y elige «Abrir con JeraSim» o «Compartir».").color(pal.dim).small());
                        ui.label(RichText::new(format!("Por cable USB: copia los .jsim a {}", self.store.root.display())).color(pal.dim).small());
                    });
                });
            }
            Dialog::SaveAs => {
                centre(egui::Window::new("Guardar como")).open(&mut open).show(ctx, |ui| {
                    ui.label("Nombre del proyecto:");
                    let edit = ui.add(egui::TextEdit::singleline(&mut self.save_name).desired_width(260.0));
                    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let web = self.platform.can_pick_file();
                    let exists = !web && self.store.path(&self.save_name).is_file() && files::clean_name(&self.save_name) != self.file_name;
                    if exists {
                        ui.colored_label(pal.error, "Ya hay un proyecto con ese nombre: se sustituirá.");
                    }
                    ui.horizontal(|ui| {
                        if ui.button(if web { "Descargar" } else { "Guardar" }).clicked() || enter {
                            let name = self.save_name.clone();
                            keep = !self.save_as(&name);
                        }
                        if !web
                            && self.platform.has_downloads()
                            && ui
                                .button("Guardar y copiar a Descargas")
                                .on_hover_text("Para verlo desde cualquier gestor de archivos o enviarlo")
                                .clicked()
                        {
                            let name = self.save_name.clone();
                            if self.save_as(&name) {
                                let file = format!("{}.{}", files::clean_name(&name), files::EXT);
                                match self.project.to_json().and_then(|t| self.platform.export_to_downloads(&file, t.as_bytes())) {
                                    Ok(_) => self.say(format!("Guardado, y copia en Descargas/JeraSim/{file}"), false),
                                    Err(e) => self.say(format!("Guardado, pero la copia a Descargas falló: {e}"), true),
                                }
                                keep = false;
                            }
                        }
                    });
                });
            }
            Dialog::Examples => {
                centre(egui::Window::new("Ejemplos")).open(&mut open).show(ctx, |ui| {
                    ui.set_width(ui.available_width().min(520.0));
                    ui.label(
                        RichText::new("Por asignatura, siguiendo los temas de los Apuntes. «Guía» abre la página del tema.").color(pal.dim).small(),
                    );
                    let mut link: Option<String> = None;
                    egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                        let mut last = "";
                        let mut topic = "";
                        for (group, p) in jerasim_engine::examples() {
                            let guide = jerasim_engine::guide(&p.name);
                            if group != last {
                                ui.add_space(8.0);
                                ui.label(RichText::new(group).strong().size(17.0).color(pal.accent));
                                last = group;
                                topic = "";
                            }
                            if let Some(g) = &guide
                                && g.topic != topic
                            {
                                topic = g.topic;
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(g.topic).color(pal.dim));
                                    if ui.link("Guía").on_hover_text(&g.url).clicked() {
                                        link = Some(g.url.clone());
                                    }
                                });
                            }
                            if ui.button(&p.name).clicked() {
                                self.load_asking(p, String::new());
                                keep = matches!(self.dialog, Some(Dialog::Unsaved(_)));
                            }
                        }
                    });
                    if let Some(url) = link {
                        if !self.platform.open_url(&url) {
                            ctx.open_url(egui::OpenUrl::new_tab(&url));
                        }
                        ctx.copy_text(url.clone());
                        self.say(format!("Abriendo {url} (enlace copiado)"), false);
                    }
                });
            }
            Dialog::Library => {
                centre(egui::Window::new("Mi biblioteca")).open(&mut open).show(ctx, |ui| {
                    ui.set_width(ui.available_width().min(560.0));
                    ui.label(
                        RichText::new("Tus modelos y elementos, escritos como en una biblioteca SPICE. Un modelo es una línea .model; un elemento, un bloque de .subckt a .ends. También puedes abrir un archivo .lib, .sub o .mod y se añade aquí.")
                            .color(pal.dim)
                            .small(),
                    );
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        ui.add(egui::TextEdit::multiline(&mut self.library_text).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY).desired_rows(12));
                    });
                    let read = jerasim_engine::userlib::UserLib::parse(&self.library_text);
                    ui.label(format!("Se leen {} modelos y {} elementos.", read.models.len(), read.parts.len()));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Guardar").clicked() {
                            self.library = read.clone();
                            self.say(format!("Biblioteca guardada: {} modelos y {} elementos", read.models.len(), read.parts.len()), false);
                            keep = false;
                        }
                        if ui.button("Añadir un ejemplo").on_hover_text("Un modelo de diodo y un elemento de muestra, para ver cómo se escriben").clicked() {
                            self.library_text.push_str(LIBRARY_SAMPLE);
                        }
                        if ui.button("Exportar").on_hover_text("La biblioteca como archivo .lib, para guardarla o llevarla a otro programa").clicked() {
                            let bytes = self.library_text.clone().into_bytes();
                            self.save_bytes("biblioteca.lib", &bytes);
                        }
                    });
                    ui.label(
                        RichText::new("Modelos: D (IS, N, BV, CJO), NPN y PNP (BF, IS, BR, CJE, CJC), NMOS y PMOS (KP, VTO, LAMBDA, CGS, CGD) y OPAMP (GAIN, VSAT, GBW, VOS, IB, SR). Dentro de un elemento valen las mismas líneas que en la lista de conexiones.")
                            .color(pal.dim)
                            .small(),
                    );
                });
            }
            Dialog::Exercises => {
                centre(egui::Window::new("Ejercicios")).open(&mut open).show(ctx, |ui| {
                    ui.set_width(ui.available_width().min(520.0));
                    ui.label(
                        RichText::new("Cada ejercicio sale con valores distintos cada vez. Calcula, escribe tus resultados y la app los corrige.")
                            .color(pal.dim)
                            .small(),
                    );
                    egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                        let mut last = "";
                        for (index, ex) in jerasim_engine::exercise::EXERCISES.iter().enumerate() {
                            if ex.subject != last {
                                ui.add_space(8.0);
                                ui.label(RichText::new(ex.subject).strong().size(17.0).color(pal.accent));
                                last = ex.subject;
                            }
                            if ui.button(ex.name).clicked() {
                                self.start_practice(index, ctx.input(|i| i.time * 1000.0) as u32);
                                keep = matches!(self.dialog, Some(Dialog::Unsaved(_)));
                            }
                        }
                    });
                });
            }
            Dialog::Help => {
                centre(egui::Window::new("Ayuda")).open(&mut open).show(ctx, |ui| {
                    ui.set_width(ui.available_width().min(460.0));
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        if ui.button("Descargar el manual (PDF)").clicked() {
                            let url = format!("{}manual.pdf", jerasim_engine::WEB_APP);
                            if !self.platform.open_url(&url) {
                                ctx.open_url(egui::OpenUrl::new_tab(&url));
                            }
                        }
                        ui.add_space(8.0);
                        for (title, text) in HELP {
                            ui.label(RichText::new(*title).strong());
                            ui.label(*text);
                            ui.add_space(6.0);
                        }
                        ui.label(RichText::new(format!("JeraSim {} · build {BUILD}", env!("CARGO_PKG_VERSION"))).color(pal.dim).small());
                        ui.label(RichText::new(format!("Carpeta de proyectos: {}", self.store.root.display())).color(pal.dim).small());
                    });
                });
            }
            Dialog::Unsaved(next) => {
                centre(egui::Window::new("Hay cambios sin guardar")).show(ctx, |ui| {
                    ui.label("Si sigues sin guardar, se pierden los cambios de este proyecto.");
                    ui.horizontal(|ui| {
                        if ui.button("Guardar antes").clicked() {
                            if self.file_name.is_empty() {
                                self.say("Guárdalo con un nombre y vuelve a abrir el otro", false);
                                self.save();
                                keep = false;
                            } else {
                                let name = self.file_name.clone();
                                if self.save_as(&name) {
                                    self.load(next.0.clone(), next.1.clone());
                                }
                                keep = false;
                            }
                        }
                        if ui.button("Seguir sin guardar").clicked() {
                            self.load(next.0.clone(), next.1.clone());
                            keep = false;
                        }
                        if ui.button("Cancelar").clicked() {
                            keep = false;
                        }
                    });
                });
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
        // A dialog opened from inside this one (save as, unsaved changes) wins.
        if self.dialog.is_none() && open && keep {
            self.dialog = Some(dialog);
        }
    }
}

/// What «Añadir un ejemplo» writes into the library: one model and one part, to copy from.
const LIBRARY_SAMPLE: &str = "
* Un modelo: un diodo Zener de 3,3 V
.model ZENER3V3 D(IS=1e-14 N=1 BV=3.3)
* Un elemento: un filtro paso bajo con tres terminales (entrada, salida, masa)
.subckt PASOBAJO ent sal masa
R1 ent sal 1.6k
C1 sal masa 100n
.ends
";

const HELP: &[(&str, &str)] = &[
    (
        "Circuito",
        "Añade componentes y arrástralos. Para unir: toca una salida (a la derecha de la pieza) y luego una entrada (a la izquierda), o arrastra de una a otra. Toca una entrada para quitarle el cable. Los interruptores cambian al tocarlos y el circuito responde al momento; los cables a 1 cambian de color. «Paso» avanza medio periodo de reloj, «▶ Reloj» lo deja correr. El cronograma dibuja relojes, interruptores y LED; pasa el dedo para leer todas las señales en un instante. «Tabla de verdad» analiza un circuito combinacional y lo lleva a Karnaugh.",
    ),
    (
        "Buses y bloques",
        "Un cable grueso es un bus: lleva un número de 2 a 16 bits (se colocan de 4 u 8; «Bits − +» cambia el ancho). «Número» lo introduce y «Visor» lo enseña; «Unir bits» y «Separar bits» pasan de cables sueltos a bus y al revés. Solo se unen terminales del mismo ancho. «Guardar como bloque» convierte el circuito en una pieza de «Mis bloques»: sus interruptores son las entradas y sus LED las salidas.",
    ),
    (
        "Memorias",
        "ROM: selecciónala y pulsa «Editar contenido» para escribir una palabra por dirección. RAM: lee siempre la dirección A; escribe DI en el flanco de subida de CLK si WE vale 1.",
    ),
    (
        "Máquina de estados",
        "Diagrama: «+ Estado», tócalo para ponerle nombre (y salida, si es Moore) y pulsa «Nueva transición desde aquí» y el estado de destino. Toca la etiqueta de una flecha para cambiar su entrada (y su salida, si es Mealy); «-» vale por 0 y 1. Tabla: la tabla de estados y lo que falta. Simular: escribe la secuencia de entrada. Diseño: códigos, ecuaciones de los biestables con su mapa y el circuito hecho.",
    ),
    (
        "Karnaugh",
        "De 2 a 6 variables. Toca las casillas (0, 1, X) o escribe la función: A'B + C(A ^ D). La negación es A' o !A; el producto, AB o A·B; la suma, A+B. Abajo salen la función mínima y cada grupo con su término. «Montar circuito» la lleva ya montada a la pestaña Circuito.",
    ),
    (
        "Analógico",
        "Esquema: añade piezas, tócalas para cambiar su valor (4.7k, 100n, 2.2u, 1Meg) o girarlas, y une terminales tocando uno y luego otro. Hace falta una Tierra. Las sondas dicen qué tensiones se miden; el amperímetro, qué corrientes. Elige el análisis (punto de trabajo, transitorio, frecuencia o barrido) y pulsa Simular. En las gráficas, pasa el dedo para leer los valores. Lista de conexiones: el mismo circuito escrito línea a línea (R1 ent sal 1k), con .op, .tran, .ac o .dc.",
    ),
    (
        "Instrumentos",
        "Generador de funciones, multímetro, osciloscopio, analizador de Bode y vatímetro se cablean como una pieza más. El multímetro va en paralelo para tensión y en serie para corriente, y enseña el número en su pantalla al simular. Selecciona el osciloscopio y pulsa «Ver pantalla»: tiene tiempo por división, voltios por división, disparo y modo XY. Con «En vivo» se vuelve a simular sola a cada cambio. En la pestaña Circuito, la familia Instrumentos tiene un generador de palabras y un analizador lógico de 8 canales. El vatímetro lleva la corriente en serie (I+, I-) y la tensión en paralelo (V+, V-). En el tiempo leen la segunda mitad de lo simulado: simula varios periodos.",
    ),
    (
        "Digital en el analógico",
        "En la hoja analógica, la familia «Digital (mixto)» tiene puertas, un inversor con histéresis, un biestable D, un contador de 4 bits y el temporizador 555. Leen tensiones: una entrada vale 1 por encima de la mitad de la «Tensión del 1», y la salida da 0 V o esa tensión. Se cablean con resistencias y condensadores como cualquier pieza; mira los ejemplos del 555 y del contador con la escalera R-2R. Un circuito guardado como bloque en la pestaña Circuito aparece aquí en «Mis bloques digitales» y se usa como una pieza más (hasta 8 entradas y 8 salidas).",
    ),
    (
        "Mi biblioteca",
        "En la pestaña Analógico, arriba de la lista de componentes está «Mi biblioteca». «Editar…» abre tus modelos (.model) y elementos (.subckt a .ends) como texto; al abrir un archivo .lib, .sub o .mod se añaden solos. En el menú Modelo de una pieza salen tus modelos, y «Guardar esta pieza en mi biblioteca» guarda sus valores. Un elemento tuyo se pone en la hoja como una caja con sus terminales.",
    ),
    (
        "Ejercicios",
        "«Ejercicios» abre un problema con valores distintos cada vez. Calcula a mano, escribe cada resultado (4.7k, 2.5m…) y pulsa «Comprobar»: la app marca cada respuesta. «Ver solución» enseña los resultados y «Otros valores» te pone el mismo problema con números nuevos. Hay de Análisis de circuitos y de Electrónica digital (Karnaugh y contador).",
    ),
    (
        "Estudiar y entregar",
        "En Punto de trabajo, «Pasos del cálculo» escribe las ecuaciones de nudos y su solución (circuitos de resistencias y fuentes de continua). «Opciones» tiene la temperatura y el análisis paramétrico: una pieza y varios valores, una curva por valor. La pieza «Texto» es una nota en la hoja. «Exportar imagen» guarda la pantalla como PNG y «Exportar datos» las curvas como CSV. Con una sonda diferencial seleccionada, «Thévenin» da el equivalente visto desde sus dos puntos. En Frecuencia, «Fasores» dibuja cada señal como una flecha.",
    ),
    (
        "Ejemplos",
        "Los ejemplos van por asignatura y por tema, en el orden de los Apuntes: Análisis de circuitos, Electrotecnia, Fundamentos de electrónica industrial, Electrónica analógica, Diseño y simulación electrónica, Electrónica digital y Regulación automática. Junto a cada tema, «Guía» abre su página (pide la contraseña de los Apuntes).",
    ),
    (
        "Archivos",
        "En Android los proyectos (.jsim) se guardan en la carpeta propia de la app, sin pedir permisos. Para sacarlos: «Guardar como» y «Guardar y copiar a Descargas». Para meterlos: «Abrir con JeraSim» desde el gestor de archivos, la carpeta Descargas/JeraSim o el cable USB. Lo que tengas en pantalla se conserva aunque cierres la app. También se abren esquemas .asc (se convierten a lista de conexiones), listas .cir y archivos de modelos .lib, que se añaden a la lista. Deshacer y Rehacer recorren los últimos cambios. Con «Seleccionar varios» se tocan o se rodean varias piezas para moverlas, copiarlas, pegarlas o borrarlas juntas. En la versión web, «Guardar» descarga el archivo y «Abrir» deja elegir uno del dispositivo.",
    ),
];

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let touch = cfg!(target_os = "android") || ctx.input(|i| i.any_touches()) || self.touch;
        let skin = self.skin.unwrap_or(Skin::Banco);
        if self.styled_for != Some((skin, touch)) {
            theme::apply(ctx, skin, touch);
            self.styled_for = Some((skin, touch));
            self.touch = touch;
        }
        if let Some((name, bytes)) = self.platform.take_opened_file() {
            self.open_bytes(&name, &bytes);
        }
        if !ctx.egui_wants_keyboard_input() {
            let (z, y) = ctx.input(|i| (i.modifiers.command && i.key_pressed(egui::Key::Z), i.modifiers.command && i.key_pressed(egui::Key::Y)));
            let shift = ctx.input(|i| i.modifiers.shift);
            if z && !shift {
                self.undo(true);
            } else if y || (z && shift) {
                self.undo(false);
            }
        }
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) {
            self.save();
        }
        let wants = ctx.egui_wants_keyboard_input();
        if wants != self.keyboard_shown {
            self.platform.soft_keyboard(wants);
            self.keyboard_shown = wants;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let unsaved = self.dirty();
        if unsaved != self.unsaved_told {
            self.unsaved_told = unsaved;
            self.platform.set_unsaved(unsaved);
        }
        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let [l, t, r, b] = self.platform.content_rect().map(|rc| insets(rc, [screen.width() * ppp, screen.height() * ppp], ppp)).unwrap_or([0.0; 4]);
        let inner = Rect::from_min_max(screen.min + Vec2::new(l, t), screen.max - Vec2::new(r, b));
        ui.painter().rect_filled(screen, 0.0, ui.visuals().panel_fill);
        let Some(skin) = self.skin else {
            self.chooser(ui, inner);
            return;
        };
        let shot = self.shot.lock().ok().and_then(|mut s| s.take());
        if let Some(image) = shot {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, image.size[0] as u32, image.size[1] as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let raw: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
            let done = encoder.write_header().and_then(|mut w| w.write_image_data(&raw).and_then(|()| w.finish()));
            match done {
                Ok(()) => self.save_bytes("captura.png", &bytes),
                Err(e) => self.say(format!("No se pudo hacer la imagen: {e}"), true),
            }
        }
        if let Some((name, bytes)) = self.analog.export.take() {
            self.save_bytes(&name, &bytes);
        }
        let pal = skin.palette();
        let wide = inner.width() >= 900.0;
        let mut say = None;
        let mut goto = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.set_clip_rect(inner);
            egui::Panel::top("bar")
                .frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 5)))
                .show(ui, |ui| self.top_bar(ui, &pal, skin));
            if skin == Skin::Banco {
                egui::Panel::top("tabs").frame(egui::Frame::new().fill(pal.panel).inner_margin(egui::Margin::symmetric(8, 3))).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| self.tabs(ui));
                });
            }
            // While a Karnaugh exercise is open and unsolved, the page must not give the answer.
            let hide_solution = self
                .practice
                .as_ref()
                .filter(|pr| pr.solution.is_none())
                .and_then(|pr| jerasim_engine::exercise::EXERCISES.get(pr.index))
                .is_some_and(|ex| {
                    matches!(ex.kind, jerasim_engine::exercise::ExKind::Karnaugh { .. }) && self.project.name == format!("Ejercicio: {}", ex.name)
                });
            let mut env = Env { pal: &pal, skin, touch: self.touch, wide, say: &mut say, goto: &mut goto, library: &mut self.library, hide_solution };
            match self.tab {
                Tab::Circuit => self.circuit.show(ui, &mut self.project, &mut env),
                Tab::Fsm => self.fsm.show(ui, &mut self.project, &mut env),
                Tab::Kmap => {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::new().fill(pal.panel).inner_margin(egui::Margin::symmetric(10, 0)))
                        .show(ui, |ui| self.kmap.show(ui, &mut self.project.kmap, &mut env));
                }
                Tab::Analog => self.analog.show(ui, &mut self.project, &mut env),
                Tab::Ladder => self.ladder.show(ui, &mut self.project, &mut env),
                Tab::Pic => self.pic.show(ui, &mut self.project, &mut env),
            }
        });
        if let Some((text, error)) = say {
            self.say(text, error);
        }
        if std::mem::take(&mut self.analog.open_library) {
            self.library_text = self.library.text();
            self.dialog = Some(Dialog::Library);
        }
        if let Some(circuit) = self.kmap.built.take() {
            // The function of the map as a circuit, on the Circuito page; «Deshacer» brings
            // back what was there.
            self.project.circuit = circuit;
            self.circuit.reset();
            self.tab = Tab::Circuit;
            self.say("Circuito montado con la función mínima. «Tabla de verdad» la comprueba.", false);
        }
        if let Some(tool) = goto {
            self.tab = tool.into();
            if tool == Tool::Circuit {
                self.circuit.reset();
            }
        }
        self.practice_window(&ctx, &pal);
        self.dialogs(&ctx, &pal);
        self.track_changes(&ctx);
        // The message of the moment, at the bottom for a few seconds.
        let now = ctx.input(|i| i.time);
        if let Some((text, error, since)) = &mut self.toast {
            if *since < 0.0 {
                *since = now;
            }
            if now - *since > 4.0 {
                self.toast = None;
            } else {
                let color = if *error { pal.error } else { pal.text };
                egui::Area::new(egui::Id::unique("toast"))
                    .order(egui::Order::Foreground)
                    .anchor(Align2::CENTER_BOTTOM, [0.0, -(b + 70.0)])
                    .interactable(false)
                    .show(&ctx, |ui| {
                        egui::Frame::popup(ui.style()).fill(pal.panel).stroke(Stroke::new(1.0, color)).show(ui, |ui| {
                            ui.set_max_width(inner.width() - 40.0);
                            ui.colored_label(color, text.as_str());
                        });
                    });
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
        }
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        back_is_escape(raw_input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let saved = Saved {
            skin: self.skin,
            remember: self.remember,
            // On the web only what was saved is kept: the project starts afresh next time.
            project: if self.platform.keeps_session() { self.project.to_json().ok() } else { None },
            file_name: if self.platform.keeps_session() { self.file_name.clone() } else { String::new() },
            tab: self.tab,
            library: self.library.text(),
        };
        eframe::set_value(storage, SAVE_KEY, &saved);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_closes_like_escape() {
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Key {
            key: egui::Key::BrowserBack,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        back_is_escape(&mut raw);
        assert!(matches!(raw.events[0], egui::Event::Key { key: egui::Key::Escape, .. }));
    }

    #[test]
    fn insets_leave_the_status_and_navigation_bars() {
        let i = insets([0, 80, 1080, 2200], [1080.0, 2340.0], 2.0);
        assert!(i[1] > 0.0 && i[3] > 0.0 && i[0] == 0.0 && i[2] == 0.0);
    }
}
