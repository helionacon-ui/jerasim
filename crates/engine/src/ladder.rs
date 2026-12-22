//! Ladder logic (diagrama de contactos) and GRAFCET, on top of the boolean parser in `logic`.
//!
//! A scan-based simulator: the user toggles the inputs (sensors and push-buttons); each scan the
//! program runs top to bottom, and timers, counters and GRAFCET steps keep their state between
//! scans. Signal names are one letter and, if wanted, digits (`m`, `p`, `K1`, `T1`, `X0`), the
//! same rule the boolean parser uses, so a contact condition is written like `(m + K1)·!p`.

use crate::logic;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Which view of the program is shown and run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Mode {
    /// Diagrama de contactos.
    #[default]
    Contacts,
    /// GRAFCET.
    Grafcet,
}

/// What a rung drives at its right end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Out {
    /// A coil: the signal copies the rung every scan.
    Coil(String),
    /// Latch (enclavamiento): the signal is set to 1 when the rung is true, and stays.
    Set(String),
    /// Unlatch: the signal is set to 0 when the rung is true.
    Reset(String),
    /// On-delay timer (TON): while the rung is true, counts up to `ms`; then its signal is 1.
    TimerOn { name: String, ms: u32 },
    /// Off-delay timer (TOF): the signal is 1 while the rung is true and for `ms` after it falls.
    TimerOff { name: String, ms: u32 },
    /// Up counter (CTU): counts rising edges of the rung; its signal is 1 at `preset`. A true
    /// `reset` signal clears the count.
    Counter { name: String, preset: u32, reset: String },
}

impl Out {
    /// The signal this rung writes.
    pub fn signal(&self) -> &str {
        match self {
            Out::Coil(s) | Out::Set(s) | Out::Reset(s) => s,
            Out::TimerOn { name, .. } | Out::TimerOff { name, .. } | Out::Counter { name, .. } => name,
        }
    }
    /// A short label for the coil end, for the drawing.
    pub fn tag(&self) -> &'static str {
        match self {
            Out::Coil(_) => "( )",
            Out::Set(_) => "(S)",
            Out::Reset(_) => "(R)",
            Out::TimerOn { .. } => "TON",
            Out::TimerOff { .. } => "TOF",
            Out::Counter { .. } => "CTU",
        }
    }
}

/// One rung: a contact network (a boolean condition) driving an output.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rung {
    /// The contact network as a boolean expression: NO contact = `S1`, NC contact = `!S1`.
    pub cond: String,
    pub out: Out,
}

/// A GRAFCET step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    /// Its number; referenced in a receptivity as `X<id>` and drawn in the box.
    pub id: u32,
    #[serde(default)]
    pub initial: bool,
    /// The signals set to 1 while the step is active (continuous actions).
    #[serde(default)]
    pub actions: Vec<String>,
    #[serde(default)]
    pub pos: [f32; 2],
}

/// A GRAFCET transition between upstream and downstream steps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trans {
    /// Upstream step ids: all must be active for the transition to be enabled.
    pub up: Vec<u32>,
    /// Downstream step ids: all become active when it fires.
    pub down: Vec<u32>,
    /// The receptivity, a boolean over inputs and `X<id>`; empty means always true.
    #[serde(default)]
    pub cond: String,
    /// Extra condition: the upstream steps active for at least this many ms (0 = none).
    #[serde(default)]
    pub delay: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Grafcet {
    pub steps: Vec<Step>,
    pub trans: Vec<Trans>,
}

/// A ladder/GRAFCET program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Ladder {
    #[serde(default)]
    pub mode: Mode,
    /// The inputs the user can toggle (sensors and push-buttons).
    #[serde(default)]
    pub inputs: Vec<String>,
    #[serde(default)]
    pub rungs: Vec<Rung>,
    #[serde(default)]
    pub grafcet: Grafcet,
}

impl Ladder {
    /// The signals the program writes (coils, timers, counters, GRAFCET actions), without the
    /// inputs, in order of first appearance.
    pub fn outputs(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let push = |s: &str, out: &mut Vec<String>| {
            if !s.is_empty() && !self.inputs.iter().any(|i| i == s) && !out.iter().any(|o| o == s) {
                out.push(s.to_string());
            }
        };
        for r in &self.rungs {
            push(r.out.signal(), &mut out);
        }
        for st in &self.grafcet.steps {
            for a in &st.actions {
                push(a, &mut out);
            }
        }
        out
    }

    /// Every signal the simulator tracks: inputs then outputs.
    pub fn signals(&self) -> Vec<String> {
        let mut v = self.inputs.clone();
        v.extend(self.outputs());
        v
    }

    fn step_index(&self, id: u32) -> Option<usize> {
        self.grafcet.steps.iter().position(|s| s.id == id)
    }

    /// What is wrong or missing, in words for the user. Empty when the program looks complete.
    pub fn check(&self) -> Vec<String> {
        let mut out = Vec::new();
        match self.mode {
            Mode::Contacts => {
                if self.rungs.is_empty() {
                    out.push("No hay peldaños: añade uno con «+ Peldaño».".into());
                }
                for (i, r) in self.rungs.iter().enumerate() {
                    if let Err(e) = logic::parse(&r.cond) {
                        out.push(format!("Peldaño {}: {e}.", i + 1));
                    }
                    if r.out.signal().is_empty() {
                        out.push(format!("Peldaño {}: falta el nombre de la salida.", i + 1));
                    }
                }
            }
            Mode::Grafcet => {
                if self.grafcet.steps.is_empty() {
                    out.push("No hay etapas: añade una con «+ Etapa».".into());
                } else if !self.grafcet.steps.iter().any(|s| s.initial) {
                    out.push("Ninguna etapa es inicial: marca al menos una.".into());
                }
                let mut ids = Vec::new();
                for s in &self.grafcet.steps {
                    if ids.contains(&s.id) {
                        out.push(format!("La etapa {} está repetida.", s.id));
                    }
                    ids.push(s.id);
                }
                for (i, t) in self.grafcet.trans.iter().enumerate() {
                    if !t.cond.is_empty() && logic::parse(&t.cond).is_err() {
                        out.push(format!("Transición {}: la receptividad no se entiende.", i + 1));
                    }
                    for s in t.up.iter().chain(&t.down) {
                        if self.step_index(*s).is_none() {
                            out.push(format!("Transición {}: no existe la etapa {s}.", i + 1));
                        }
                    }
                }
            }
        }
        out
    }
}

/// The running state of a program.
#[derive(Clone, Debug, Default)]
pub struct Sim {
    /// Current value of every signal.
    vals: HashMap<String, bool>,
    /// Elapsed milliseconds and current output of each timer.
    timers: HashMap<String, (u32, bool)>,
    /// Count and the rung value on the previous scan (for the rising edge) of each counter.
    counters: HashMap<String, (u32, bool)>,
    /// GRAFCET: whether each step (by index) is active, and the ms it has been active.
    active: Vec<bool>,
    age: Vec<u32>,
}

impl Sim {
    pub fn new(l: &Ladder) -> Sim {
        let mut s = Sim::default();
        for name in l.signals() {
            s.vals.insert(name, false);
        }
        s.active = l.grafcet.steps.iter().map(|st| st.initial).collect();
        s.age = vec![0; l.grafcet.steps.len()];
        s
    }

    pub fn value(&self, name: &str) -> bool {
        *self.vals.get(name).unwrap_or(&false)
    }
    pub fn set_input(&mut self, name: &str, on: bool) {
        self.vals.insert(name.to_string(), on);
    }
    pub fn toggle(&mut self, name: &str) {
        let v = self.value(name);
        self.set_input(name, !v);
    }
    /// Elapsed milliseconds of a timer.
    pub fn timer(&self, name: &str) -> u32 {
        self.timers.get(name).map(|t| t.0).unwrap_or(0)
    }
    /// Count of a counter.
    pub fn count(&self, name: &str) -> u32 {
        self.counters.get(name).map(|c| c.0).unwrap_or(0)
    }
    pub fn active(&self, i: usize) -> bool {
        self.active.get(i).copied().unwrap_or(false)
    }

    /// One scan of `dt` milliseconds (dt = 0 is a logic-only step; timers do not advance).
    pub fn scan(&mut self, l: &Ladder, dt: u32) {
        match l.mode {
            Mode::Contacts => self.scan_contacts(l, dt),
            Mode::Grafcet => self.scan_grafcet(l, dt),
        }
    }

    fn scan_contacts(&mut self, l: &Ladder, dt: u32) {
        for r in &l.rungs {
            let rung = eval(&r.cond, &self.vals);
            match &r.out {
                Out::Coil(s) => {
                    self.vals.insert(s.clone(), rung);
                }
                Out::Set(s) => {
                    if rung {
                        self.vals.insert(s.clone(), true);
                    }
                }
                Out::Reset(s) => {
                    if rung {
                        self.vals.insert(s.clone(), false);
                    }
                }
                Out::TimerOn { name, ms } => {
                    let t = self.timers.entry(name.clone()).or_insert((0, false));
                    if rung {
                        t.0 = (t.0 + dt).min(*ms);
                        t.1 = t.0 >= *ms;
                    } else {
                        t.0 = 0;
                        t.1 = false;
                    }
                    let q = t.1;
                    self.vals.insert(name.clone(), q);
                }
                Out::TimerOff { name, ms } => {
                    let t = self.timers.entry(name.clone()).or_insert((0, false));
                    if rung {
                        t.0 = 0;
                        t.1 = true;
                    } else if t.1 {
                        t.0 += dt;
                        if t.0 >= *ms {
                            t.1 = false;
                        }
                    }
                    let q = t.1;
                    self.vals.insert(name.clone(), q);
                }
                Out::Counter { name, preset, reset } => {
                    let reset_on = eval(reset, &self.vals);
                    let c = self.counters.entry(name.clone()).or_insert((0, false));
                    if reset_on {
                        c.0 = 0;
                    } else if rung && !c.1 {
                        c.0 = c.0.saturating_add(1);
                    }
                    c.1 = rung;
                    let q = c.0 >= *preset;
                    self.vals.insert(name.clone(), q);
                }
            }
        }
    }

    fn scan_grafcet(&mut self, l: &Ladder, dt: u32) {
        let g = &l.grafcet;
        if self.active.len() != g.steps.len() {
            self.active = g.steps.iter().map(|s| s.initial).collect();
            self.age = vec![0; g.steps.len()];
        }
        let idx = |id: u32| g.steps.iter().position(|s| s.id == id);
        // Resolve a receptivity name: X<id> is a step being active, anything else an input.
        let act = self.active.clone();
        let get = |name: &str| -> bool {
            if let Some(id) = name.strip_prefix('X').and_then(|r| r.parse::<u32>().ok()) {
                idx(id).map(|i| act[i]).unwrap_or(false)
            } else {
                self.value(name)
            }
        };
        // Transitions ready to fire, computed from the current (pre-firing) state.
        let fireable: Vec<usize> = g
            .trans
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                let up_ok = !t.up.is_empty() && t.up.iter().all(|u| idx(*u).map(|i| act[i]).unwrap_or(false));
                let recept = t.cond.trim().is_empty() || logic::parse(&t.cond).map(|e| e.eval(&get)).unwrap_or(false);
                let timed = t.delay == 0 || t.up.iter().all(|u| idx(*u).map(|i| self.age[i] >= t.delay).unwrap_or(false));
                up_ok && recept && timed
            })
            .map(|(i, _)| i)
            .collect();
        // Fire them all at once: clear every upstream step, then set every downstream step
        // (so a step on both sides stays active).
        let mut na = self.active.clone();
        for &ti in &fireable {
            for u in &g.trans[ti].up {
                if let Some(i) = idx(*u) {
                    na[i] = false;
                }
            }
        }
        for &ti in &fireable {
            for d in &g.trans[ti].down {
                if let Some(i) = idx(*d) {
                    na[i] = true;
                }
            }
        }
        // A step that was active and still is ages by `dt`; any other resets to 0.
        self.age = na.iter().zip(&self.active).zip(&self.age).map(|((&now, &was), &a)| if now && was { a.saturating_add(dt) } else { 0 }).collect();
        self.active = na;
        // Continuous actions: an output is on while any active step drives it.
        for name in l.outputs() {
            let on = g.steps.iter().enumerate().any(|(i, s)| self.active[i] && s.actions.iter().any(|a| a == &name));
            self.vals.insert(name, on);
        }
    }
}

/// Evaluate a contact condition against the current signal values (an unparsable one is false).
fn eval(cond: &str, vals: &HashMap<String, bool>) -> bool {
    if cond.trim().is_empty() {
        return false;
    }
    match logic::parse(cond) {
        Ok(e) => e.eval(&|name: &str| *vals.get(name).unwrap_or(&false)),
        Err(_) => false,
    }
}
