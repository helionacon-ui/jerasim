//! The analog schematic as the user draws it (parts with pins, wires from pin to pin), the
//! analysis asked for, and the way from there to a netlist and to results ready to show.

use crate::analog::{Elem, Netlist, Wave, format_value, parse_value};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartKind {
    Ground,
    Resistor,
    Capacitor,
    Inductor,
    Vdc,
    Vsine,
    Vpulse,
    Idc,
    Diode,
    Led,
    Npn,
    Pnp,
    Nmos,
    Pmos,
    OpAmp,
    Zener,
    Vtri,
    Switch,
    Pot,
    Transformer,
    Vcvs,
    Vccs,
    /// Marks a node to measure and plot its voltage.
    Probe,
    /// Measures and plots the voltage between two nodes.
    ProbeDiff,
    /// Measures and plots the current through it.
    Ammeter,
}

/// A pin of a part: where it is on the part (in sheet units, before turning it) and the way a
/// wire leaves it (0 right, 1 left, 2 down, 3 up).
pub struct Pin {
    pub name: &'static str,
    pub at: [f32; 2],
    pub dir: u8,
}

impl PartKind {
    pub const ALL: [(&'static str, &'static [PartKind]); 6] = [
        (
            "Básicos",
            &[PartKind::Ground, PartKind::Resistor, PartKind::Capacitor, PartKind::Inductor, PartKind::Pot, PartKind::Switch, PartKind::Transformer],
        ),
        ("Fuentes", &[PartKind::Vdc, PartKind::Vsine, PartKind::Vpulse, PartKind::Vtri, PartKind::Idc]),
        ("Fuentes controladas", &[PartKind::Vcvs, PartKind::Vccs]),
        ("Diodos", &[PartKind::Diode, PartKind::Zener, PartKind::Led]),
        ("Transistores y amplificadores", &[PartKind::Npn, PartKind::Pnp, PartKind::Nmos, PartKind::Pmos, PartKind::OpAmp]),
        ("Medida", &[PartKind::Probe, PartKind::ProbeDiff, PartKind::Ammeter]),
    ];

    /// The kind of library model that fits this part, if any.
    pub fn model_kind(self) -> Option<&'static str> {
        match self {
            PartKind::Diode | PartKind::Zener | PartKind::Led => Some("d"),
            PartKind::Npn => Some("npn"),
            PartKind::Pnp => Some("pnp"),
            PartKind::Nmos => Some("nmos"),
            PartKind::Pmos => Some("pmos"),
            PartKind::OpAmp => Some("opamp"),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            PartKind::Ground => "Tierra",
            PartKind::Resistor => "Resistencia",
            PartKind::Capacitor => "Condensador",
            PartKind::Inductor => "Bobina",
            PartKind::Vdc => "Fuente de tensión continua",
            PartKind::Vsine => "Fuente senoidal",
            PartKind::Vpulse => "Fuente de pulsos",
            PartKind::Idc => "Fuente de corriente",
            PartKind::Diode => "Diodo",
            PartKind::Led => "LED",
            PartKind::Npn => "Transistor NPN",
            PartKind::Pnp => "Transistor PNP",
            PartKind::Nmos => "MOSFET de canal N",
            PartKind::Pmos => "MOSFET de canal P",
            PartKind::OpAmp => "Amplificador operacional",
            PartKind::Zener => "Diodo Zener",
            PartKind::Vtri => "Fuente triangular",
            PartKind::Switch => "Interruptor",
            PartKind::Pot => "Potenciómetro",
            PartKind::Transformer => "Transformador",
            PartKind::Vcvs => "Fuente de tensión controlada por tensión",
            PartKind::Vccs => "Fuente de corriente controlada por tensión",
            PartKind::Probe => "Sonda de tensión",
            PartKind::ProbeDiff => "Sonda diferencial (entre dos puntos)",
            PartKind::Ammeter => "Amperímetro",
        }
    }

    /// The letter its names start with (R1, C2…).
    pub fn prefix(self) -> &'static str {
        match self {
            PartKind::Ground => "",
            PartKind::Resistor => "R",
            PartKind::Capacitor => "C",
            PartKind::Inductor => "L",
            PartKind::Vdc | PartKind::Vsine | PartKind::Vpulse | PartKind::Vtri => "V",
            PartKind::Switch => "SW",
            PartKind::Pot => "P",
            PartKind::Transformer => "T",
            PartKind::Vcvs => "E",
            PartKind::Vccs => "G",
            PartKind::Idc => "I",
            PartKind::Diode | PartKind::Led | PartKind::Zener => "D",
            PartKind::Npn | PartKind::Pnp => "Q",
            PartKind::Nmos | PartKind::Pmos => "M",
            PartKind::OpAmp => "U",
            PartKind::Probe | PartKind::ProbeDiff => "S",
            PartKind::Ammeter => "A",
        }
    }

    /// Its parameters: name and value to start with.
    pub fn params(self) -> &'static [(&'static str, &'static str)] {
        match self {
            PartKind::Ground | PartKind::Probe | PartKind::ProbeDiff | PartKind::Ammeter => &[],
            PartKind::Resistor => &[("Resistencia (Ω)", "1k")],
            PartKind::Capacitor => &[("Capacidad (F)", "1u")],
            PartKind::Inductor => &[("Inductancia (H)", "10m")],
            PartKind::Vdc => &[("Tensión (V)", "5")],
            PartKind::Vsine => &[("Amplitud (V)", "1"), ("Frecuencia (Hz)", "1k"), ("Continua (V)", "0")],
            PartKind::Vpulse => {
                &[("Nivel bajo (V)", "0"), ("Nivel alto (V)", "5"), ("Periodo (s)", "1m"), ("Ancho (s)", "0.5m"), ("Flancos (s)", "1u")]
            }
            PartKind::Idc => &[("Corriente (A)", "1m")],
            PartKind::Diode => &[("Is (A)", "1e-14"), ("n", "1"), ("Ruptura (V)", "0")],
            PartKind::Zener => &[("Is (A)", "1e-14"), ("n", "1"), ("Vz (V)", "5.1")],
            PartKind::Led => &[("Is (A)", "1e-18"), ("n", "2"), ("Ruptura (V)", "0")],
            PartKind::Npn | PartKind::Pnp => &[("Beta", "100"), ("Is (A)", "1e-14"), ("Beta inversa", "1")],
            PartKind::Vtri => &[("Amplitud (V)", "1"), ("Frecuencia (Hz)", "1k"), ("Continua (V)", "0")],
            PartKind::Switch => &[("Cerrado (1) o abierto (0)", "1")],
            PartKind::Pot => &[("Resistencia total (Ω)", "10k"), ("Cursor (%)", "50")],
            PartKind::Transformer => &[("L primario (H)", "100m"), ("L secundario (H)", "1m"), ("Acoplamiento", "0.999")],
            PartKind::Vcvs => &[("Ganancia (V/V)", "10")],
            PartKind::Vccs => &[("Transconductancia (A/V)", "1m")],
            PartKind::Nmos | PartKind::Pmos => &[("Kp (A/V²)", "2m"), ("Vt (V)", "1"), ("Lambda (1/V)", "0")],
            PartKind::OpAmp => &[("Ganancia", "100k"), ("Saturación (V)", "13"), ("GBW (Hz, 0 = ideal)", "0")],
        }
    }

    /// Width and height on the sheet, before turning.
    pub fn size(self) -> [f32; 2] {
        match self {
            PartKind::Ground => [40.0, 20.0],
            PartKind::Resistor | PartKind::Capacitor | PartKind::Inductor | PartKind::Diode | PartKind::Led | PartKind::Zener | PartKind::Switch => {
                [60.0, 20.0]
            }
            PartKind::Vdc | PartKind::Vsine | PartKind::Vpulse | PartKind::Vtri | PartKind::Idc => [40.0, 60.0],
            PartKind::Pot => [60.0, 40.0],
            PartKind::Transformer => [60.0, 80.0],
            PartKind::Vcvs | PartKind::Vccs => [80.0, 60.0],
            PartKind::Npn | PartKind::Pnp | PartKind::Nmos | PartKind::Pmos => [40.0, 60.0],
            PartKind::OpAmp => [80.0, 80.0],
            PartKind::Probe => [40.0, 20.0],
            PartKind::ProbeDiff => [40.0, 60.0],
            PartKind::Ammeter => [40.0, 40.0],
        }
    }

    pub fn pins(self) -> Vec<Pin> {
        let p = |name, x, y, dir| Pin { name, at: [x, y], dir };
        match self {
            PartKind::Ground => vec![p("", 20.0, 0.0, 3)],
            PartKind::Resistor | PartKind::Capacitor | PartKind::Inductor | PartKind::Switch => vec![p("1", 0.0, 10.0, 1), p("2", 60.0, 10.0, 0)],
            PartKind::Diode | PartKind::Led | PartKind::Zener => vec![p("A", 0.0, 10.0, 1), p("K", 60.0, 10.0, 0)],
            PartKind::Pot => vec![p("1", 0.0, 10.0, 1), p("2", 60.0, 10.0, 0), p("cursor", 30.0, 40.0, 2)],
            PartKind::Transformer => vec![p("P1", 0.0, 10.0, 1), p("P2", 0.0, 70.0, 1), p("S1", 60.0, 10.0, 0), p("S2", 60.0, 70.0, 0)],
            PartKind::Vcvs | PartKind::Vccs => vec![p("c+", 0.0, 10.0, 1), p("c-", 0.0, 50.0, 1), p("+", 80.0, 10.0, 0), p("-", 80.0, 50.0, 0)],
            PartKind::Vdc | PartKind::Vsine | PartKind::Vpulse | PartKind::Vtri | PartKind::Idc => vec![p("+", 20.0, 0.0, 3), p("-", 20.0, 60.0, 2)],
            PartKind::Npn | PartKind::Pnp => vec![p("C", 30.0, 0.0, 3), p("B", 0.0, 30.0, 1), p("E", 30.0, 60.0, 2)],
            PartKind::Nmos | PartKind::Pmos => vec![p("D", 30.0, 0.0, 3), p("G", 0.0, 30.0, 1), p("S", 30.0, 60.0, 2)],
            PartKind::OpAmp => vec![p("-", 0.0, 20.0, 1), p("+", 0.0, 60.0, 1), p("out", 80.0, 40.0, 0)],
            PartKind::Probe => vec![p("", 0.0, 10.0, 1)],
            PartKind::ProbeDiff => vec![p("+", 0.0, 10.0, 1), p("-", 0.0, 50.0, 1)],
            PartKind::Ammeter => vec![p("+", 0.0, 20.0, 1), p("-", 40.0, 20.0, 0)],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub id: u32,
    pub kind: PartKind,
    pub pos: [f32; 2],
    /// Quarter turns clockwise.
    #[serde(default)]
    pub rot: u8,
    pub label: String,
    #[serde(default)]
    pub params: Vec<String>,
    /// The library model its values were taken from, if any.
    #[serde(default)]
    pub model: String,
}

impl Part {
    /// Width and height as it is turned.
    pub fn size(&self) -> [f32; 2] {
        let [w, h] = self.kind.size();
        if self.rot % 2 == 1 { [h, w] } else { [w, h] }
    }
    /// A point of the part (given before turning) as it is turned, from the part's corner.
    pub fn turned(&self, p: [f32; 2]) -> [f32; 2] {
        let [w, h] = self.kind.size();
        match self.rot % 4 {
            0 => p,
            1 => [h - p[1], p[0]],
            2 => [w - p[0], h - p[1]],
            _ => [p[1], w - p[0]],
        }
    }
    /// A direction (0 right, 1 left, 2 down, 3 up) as the part is turned.
    pub fn turned_dir(&self, dir: u8) -> u8 {
        const CLOCKWISE: [u8; 4] = [2, 3, 1, 0];
        (0..self.rot % 4).fold(dir, |d, _| CLOCKWISE[d as usize])
    }
    fn value(&self, i: usize) -> Result<f64, String> {
        let (name, default) = self.kind.params().get(i).copied().unwrap_or(("", "0"));
        let text = self.params.get(i).map(String::as_str).filter(|s| !s.trim().is_empty()).unwrap_or(default);
        parse_value(text).ok_or_else(|| format!("{}: «{text}» no es un valor válido para {name}", self.label))
    }
    /// The main value as text, to draw next to the part.
    pub fn summary(&self) -> String {
        let get = |i: usize| self.params.get(i).cloned().unwrap_or_default();
        match self.kind {
            PartKind::Resistor | PartKind::Capacitor | PartKind::Inductor | PartKind::Vdc | PartKind::Idc => get(0),
            PartKind::Vsine | PartKind::Vtri => format!("{} / {}", get(0), get(1)),
            PartKind::Pot => format!("{} · {} %", get(0), get(1)),
            PartKind::Zener => format!("{} V", get(2)),
            PartKind::Switch => {
                if get(0).trim() == "0" {
                    "abierto".into()
                } else {
                    "cerrado".into()
                }
            }
            PartKind::Vcvs | PartKind::Vccs => format!("×{}", get(0)),
            PartKind::Vpulse => format!("{}-{} / {}", get(0), get(1), get(2)),
            PartKind::Npn | PartKind::Pnp if self.model.is_empty() => format!("β={}", get(0)),
            _ if !self.model.is_empty() => self.model.clone(),
            _ => String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// (part id, pin).
    pub a: (u32, u8),
    pub b: (u32, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AnKind {
    #[default]
    Op,
    Tran,
    Ac,
    Dc,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Analysis {
    pub kind: AnKind,
    /// Transient: how long.
    pub stop: String,
    /// Frequency response: from and to.
    pub f1: String,
    pub f2: String,
    /// DC sweep: the source and its range.
    pub source: String,
    pub from: String,
    pub to: String,
}

impl Default for Analysis {
    fn default() -> Self {
        Analysis { kind: AnKind::Op, stop: "5m".into(), f1: "10".into(), f2: "1Meg".into(), source: "V1".into(), from: "0".into(), to: "5".into() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Schematic {
    pub parts: Vec<Part>,
    pub wires: Vec<Link>,
    #[serde(default)]
    pub next_id: u32,
    #[serde(default)]
    pub analysis: Analysis,
}

/// One line of a plot.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub name: String,
    pub unit: &'static str,
    pub y: Vec<f64>,
}

/// What an analysis gives, ready to show.
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    /// Voltages and currents of the operating point, as (name, value with unit); and the
    /// voltage at each pin, to write on the drawing.
    Op {
        lines: Vec<(String, String)>,
        pins: Vec<((u32, u8), f64)>,
    },
    Plot {
        title: String,
        x_name: String,
        x_unit: &'static str,
        log_x: bool,
        x: Vec<f64>,
        traces: Vec<Trace>,
        phase: Vec<Trace>,
    },
}

/// A schematic turned into equations, with what is needed to read the results back.
pub struct Built {
    pub net: Netlist,
    pub pin_node: Vec<((u32, u8), usize)>,
    /// (name, node) of each voltage probe; (name, element) of each ammeter and source.
    /// Each voltage probe: its name, its node and the node it is measured against.
    pub probes: Vec<(String, usize, usize)>,
    pub meters: Vec<(String, usize)>,
    pub node_names: Vec<String>,
}

impl Schematic {
    pub fn add(&mut self, kind: PartKind, pos: [f32; 2]) -> u32 {
        self.next_id = self.next_id.max(self.parts.iter().map(|p| p.id).max().unwrap_or(0)) + 1;
        let label = if kind == PartKind::Ground {
            String::new()
        } else {
            (1..).map(|i| format!("{}{i}", kind.prefix())).find(|l| !self.parts.iter().any(|p| p.label == *l)).unwrap_or_default()
        };
        self.parts.push(Part {
            id: self.next_id,
            kind,
            pos,
            rot: 0,
            label,
            params: kind.params().iter().map(|p| p.1.to_string()).collect(),
            model: String::new(),
        });
        self.next_id
    }
    pub fn part(&self, id: u32) -> Option<&Part> {
        self.parts.iter().find(|p| p.id == id)
    }
    pub fn part_mut(&mut self, id: u32) -> Option<&mut Part> {
        self.parts.iter_mut().find(|p| p.id == id)
    }
    pub fn connect(&mut self, a: (u32, u8), b: (u32, u8)) {
        if a != b && !self.wires.iter().any(|w| (w.a, w.b) == (a, b) || (w.a, w.b) == (b, a)) {
            self.wires.push(Link { a, b });
        }
    }
    pub fn remove(&mut self, id: u32) {
        self.parts.retain(|p| p.id != id);
        self.wires.retain(|w| w.a.0 != id && w.b.0 != id);
    }
    /// Drops wires to pins that are not there.
    pub fn prune(&mut self) {
        let parts = &self.parts;
        let ok = |pin: (u32, u8)| parts.iter().find(|p| p.id == pin.0).is_some_and(|p| (pin.1 as usize) < p.kind.pins().len());
        self.wires.retain(|w| ok(w.a) && ok(w.b));
    }

    /// For each pin, the number of the net it is on (pins joined by wires share it).
    pub fn nets(&self) -> Vec<((u32, u8), usize)> {
        let pins: Vec<(u32, u8)> = self.parts.iter().flat_map(|p| (0..p.kind.pins().len()).map(move |i| (p.id, i as u8))).collect();
        let mut parent: Vec<usize> = (0..pins.len()).collect();
        fn find(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }
        for w in &self.wires {
            if let (Some(a), Some(b)) = (pins.iter().position(|p| *p == w.a), pins.iter().position(|p| *p == w.b)) {
                let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
                parent[ra] = rb;
            }
        }
        (0..pins.len()).map(|i| (pins[i], find(&mut parent, i))).collect()
    }

    pub fn build(&self) -> Result<Built, String> {
        if self.parts.is_empty() {
            return Err("el esquema está vacío".into());
        }
        let nets = self.nets();
        let net_of = |id: u32, pin: u8| nets.iter().find(|n| n.0 == (id, pin)).map(|n| n.1).unwrap_or(0);
        let grounds: Vec<usize> = self.parts.iter().filter(|p| p.kind == PartKind::Ground).map(|p| net_of(p.id, 0)).collect();
        if grounds.is_empty() {
            return Err("falta la toma de tierra: añade una «Tierra» y únela al circuito (es el punto de 0 V)".into());
        }
        // Nets become nodes: ground 0, the rest in order.
        let mut ids: Vec<usize> = Vec::new();
        let mut node_of_net = |net: usize| -> usize {
            if grounds.contains(&net) {
                return 0;
            }
            ids.iter().position(|n| *n == net).unwrap_or_else(|| {
                ids.push(net);
                ids.len() - 1
            }) + 1
        };
        let pin_node: Vec<((u32, u8), usize)> = nets.iter().map(|(pin, net)| (*pin, node_of_net(*net))).collect();
        let node = |id: u32, pin: u8| pin_node.iter().find(|n| n.0 == (id, pin)).map(|n| n.1).unwrap_or(0);
        let mut net = Netlist { nodes: ids.len() + 1, elems: Vec::new() };
        let mut node_names: Vec<String> = (0..net.nodes).map(|i| if i == 0 { "0".into() } else { format!("N{i}") }).collect();
        let (mut probes, mut meters) = (Vec::new(), Vec::new());
        for p in &self.parts {
            let n = |pin: u8| node(p.id, pin);
            let v = |i: usize| p.value(i);
            let positive = |i: usize| v(i).and_then(|x| if x > 0.0 { Ok(x) } else { Err(format!("{}: el valor debe ser mayor que cero", p.label)) });
            let elem = match p.kind {
                PartKind::Ground => continue,
                PartKind::Probe => {
                    probes.push((p.label.clone(), n(0), 0));
                    if n(0) != 0 {
                        node_names[n(0)] = p.label.clone();
                    }
                    continue;
                }
                PartKind::ProbeDiff => {
                    probes.push((p.label.clone(), n(0), n(1)));
                    continue;
                }
                PartKind::Resistor => Elem::R { a: n(0), b: n(1), r: positive(0)? },
                PartKind::Capacitor => Elem::C { a: n(0), b: n(1), c: positive(0)? },
                PartKind::Inductor => Elem::L { a: n(0), b: n(1), l: positive(0)? },
                PartKind::Switch => Elem::R { a: n(0), b: n(1), r: if v(0)? != 0.0 { 1e-3 } else { 1e12 } },
                PartKind::Pot => {
                    let (total, at) = (positive(0)?, (v(1)? / 100.0).clamp(0.0, 1.0));
                    net.elems.push((format!("{}a", p.label), Elem::R { a: n(0), b: n(2), r: (total * at).max(1e-3) }));
                    Elem::R { a: n(2), b: n(1), r: (total * (1.0 - at)).max(1e-3) }
                }
                PartKind::Transformer => Elem::Xfmr { p1: n(0), n1: n(1), p2: n(2), n2: n(3), l1: positive(0)?, l2: positive(1)?, k: v(2)? },
                PartKind::Vcvs => Elem::E { cp: n(0), cn: n(1), p: n(2), n: n(3), gain: v(0)? },
                PartKind::Vccs => Elem::G { cp: n(0), cn: n(1), p: n(2), n: n(3), gm: v(0)? },
                PartKind::Vdc => Elem::V { p: n(0), n: n(1), wave: Wave::Dc(v(0)?), ac: 0.0 },
                PartKind::Vsine => Elem::V { p: n(0), n: n(1), wave: Wave::Sine { amp: v(0)?, freq: v(1)?, offset: v(2)? }, ac: 1.0 },
                PartKind::Vtri => Elem::V { p: n(0), n: n(1), wave: Wave::Triangle { amp: v(0)?, freq: positive(1)?, offset: v(2)? }, ac: 1.0 },
                PartKind::Vpulse => {
                    let (period, width, edge) = (positive(2)?, positive(3)?, positive(4)?);
                    Elem::V {
                        p: n(0),
                        n: n(1),
                        wave: Wave::Pulse { v1: v(0)?, v2: v(1)?, delay: 0.0, rise: edge, fall: edge, width, period },
                        ac: 1.0,
                    }
                }
                PartKind::Idc => Elem::I { p: n(1), n: n(0), wave: Wave::Dc(v(0)?) },
                PartKind::Diode | PartKind::Led | PartKind::Zener => {
                    Elem::D { a: n(0), k: n(1), is: positive(0)?, n: positive(1)?, bv: v(2)?.max(0.0) }
                }
                PartKind::Npn | PartKind::Pnp => {
                    Elem::Bjt { c: n(0), b: n(1), e: n(2), pnp: p.kind == PartKind::Pnp, bf: positive(0)?, is: positive(1)?, br: positive(2)? }
                }
                PartKind::Nmos | PartKind::Pmos => {
                    Elem::Mos { d: n(0), g: n(1), s: n(2), pch: p.kind == PartKind::Pmos, kp: positive(0)?, vt: v(1)?, lambda: v(2)? }
                }
                PartKind::OpAmp => {
                    add_opamp(&mut net, &p.label, n(1), n(0), n(2), positive(0)?, positive(1)?, v(2)?);
                    node_names.resize(net.nodes, String::new());
                    continue;
                }
                PartKind::Ammeter => Elem::V { p: n(0), n: n(1), wave: Wave::Dc(0.0), ac: 0.0 },
            };
            if matches!(p.kind, PartKind::Ammeter) {
                meters.push((p.label.clone(), net.elems.len()));
            }
            net.elems.push((p.label.clone(), elem));
        }
        // With no sine or pulse source, the first source is the input of the frequency analysis.
        if !net.elems.iter().any(|(_, e)| matches!(e, Elem::V { ac, .. } if *ac != 0.0))
            && let Some((_, Elem::V { ac, .. })) =
                net.elems.iter_mut().find(|(name, e)| matches!(e, Elem::V { .. }) && !meters.iter().any(|m| m.0 == *name))
        {
            *ac = 1.0;
        }
        Ok(Built { net, pin_node, probes, meters, node_names })
    }

    /// Runs the analysis chosen.
    pub fn run(&self) -> Result<Output, String> {
        let b = self.build()?;
        let a = &self.analysis;
        let num = |text: &str, what: &str| parse_value(text).ok_or_else(|| format!("«{text}» no es un valor válido para {what}"));
        // What gets plotted: the probes and the ammeters; without probes, every node.
        let nodes: Vec<(String, usize, usize)> = if b.probes.is_empty() {
            (1..b.net.nodes).filter(|i| !b.node_names[*i].is_empty()).map(|i| (b.node_names[i].clone(), i, 0)).take(8).collect()
        } else {
            b.probes.clone()
        };
        let plot = |sweep: &crate::analog::Sweep| -> Vec<Trace> {
            let mut traces: Vec<Trace> = nodes
                .iter()
                .map(|(name, n, r)| Trace {
                    name: format!("V({name})"),
                    unit: "V",
                    y: sweep.sol.iter().map(|s| b.net.volt(s, *n) - b.net.volt(s, *r)).collect(),
                })
                .collect();
            for (name, e) in &b.meters {
                traces.push(Trace {
                    name: format!("I({name})"),
                    unit: "A",
                    y: sweep.sol.iter().map(|s| -b.net.current(s, *e).unwrap_or(0.0)).collect(),
                });
            }
            traces
        };
        match a.kind {
            AnKind::Op => {
                let x = b.net.op()?;
                let mut lines: Vec<(String, String)> =
                    nodes.iter().map(|(name, n, r)| (format!("V({name})"), format_value(b.net.volt(&x, *n) - b.net.volt(&x, *r), "V"))).collect();
                for (k, (name, e)) in b.net.elems.iter().enumerate() {
                    let meter = b.meters.iter().any(|m| m.1 == k);
                    if let Some(i) = b.net.current(&x, k).filter(|_| !matches!(e, Elem::I { .. }) && !name.contains('.')) {
                        // An ammeter reads the current that goes in by its + pin.
                        lines.push((format!("I({name})"), format_value(if meter { -i } else { i }, "A")));
                    }
                }
                let pins = b.pin_node.iter().map(|(pin, n)| (*pin, b.net.volt(&x, *n))).collect();
                Ok(Output::Op { lines, pins })
            }
            AnKind::Tran => {
                let sweep = b.net.tran(num(&a.stop, "el tiempo final")?, 1000)?;
                Ok(Output::Plot {
                    title: "Transitorio".into(),
                    x_name: "t".into(),
                    x_unit: "s",
                    log_x: false,
                    traces: plot(&sweep),
                    x: sweep.x,
                    phase: Vec::new(),
                })
            }
            AnKind::Dc => {
                let elem = b
                    .net
                    .elems
                    .iter()
                    .position(|(name, e)| name.eq_ignore_ascii_case(a.source.trim()) && matches!(e, Elem::V { .. } | Elem::I { .. }));
                let elem = elem.ok_or_else(|| format!("no hay ninguna fuente llamada «{}»", a.source.trim()))?;
                let sweep = b.net.dc_sweep(elem, num(&a.from, "el inicio del barrido")?, num(&a.to, "el final del barrido")?, 200)?;
                Ok(Output::Plot {
                    title: "Barrido en continua".into(),
                    x_name: a.source.trim().to_string(),
                    x_unit: "V",
                    log_x: false,
                    traces: plot(&sweep),
                    x: sweep.x,
                    phase: Vec::new(),
                })
            }
            AnKind::Ac => {
                let diff = |s: &[crate::analog::C64], n: usize, r: usize| {
                    let (a, c) = (b.net.volt_c(s, n), b.net.volt_c(s, r));
                    crate::analog::C64::new(a.re - c.re, a.im - c.im)
                };
                let ac = b.net.ac(num(&a.f1, "la frecuencia inicial")?, num(&a.f2, "la frecuencia final")?, 241)?;
                let traces = nodes
                    .iter()
                    .map(|(name, n, r)| Trace {
                        name: format!("V({name})"),
                        unit: "dB",
                        y: ac.sol.iter().map(|s| 20.0 * diff(s, *n, *r).abs().max(1e-12).log10()).collect(),
                    })
                    .collect();
                let phase = nodes
                    .iter()
                    .map(|(name, n, r)| Trace {
                        name: format!("V({name})"),
                        unit: "°",
                        y: unwrap_phase(ac.sol.iter().map(|s| diff(s, *n, *r).deg())),
                    })
                    .collect();
                Ok(Output::Plot {
                    title: "Respuesta en frecuencia (Bode)".into(),
                    x_name: "f".into(),
                    x_unit: "Hz",
                    log_x: true,
                    x: ac.f,
                    traces,
                    phase,
                })
            }
        }
    }
}

/// Adds an amplifier to a netlist. With a gain-bandwidth product it gets one pole: the gain
/// stage feeds an RC and a follower gives the output, on two nodes of its own.
#[allow(clippy::too_many_arguments)]
pub fn add_opamp(net: &mut Netlist, name: &str, p: usize, n: usize, out: usize, gain: f64, vsat: f64, gbw: f64) {
    if gbw <= 0.0 {
        net.elems.push((name.to_string(), Elem::OpAmp { p, n, out, gain, vsat }));
        return;
    }
    let (a, b) = (net.nodes, net.nodes + 1);
    net.nodes += 2;
    net.elems.push((name.to_string(), Elem::OpAmp { p, n, out: a, gain, vsat }));
    net.elems.push((format!("{name}.r"), Elem::R { a, b, r: 1e3 }));
    net.elems.push((format!("{name}.c"), Elem::C { a: b, b: 0, c: gain / (2.0 * std::f64::consts::PI * gbw * 1e3) }));
    net.elems.push((format!("{name}.s"), Elem::OpAmp { p: b, n: out, out, gain: 1e6, vsat: 1e6 }));
}

/// Phase without the jumps of 360° at ±180°.
pub fn unwrap_phase(deg: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    let mut shift = 0.0;
    for d in deg {
        if let Some(last) = out.last() {
            while d + shift - last > 180.0 {
                shift -= 360.0;
            }
            while d + shift - last < -180.0 {
                shift += 360.0;
            }
        }
        out.push(d + shift);
    }
    out
}

/// A builder for the examples: parts by name, wires by "part.pin".
struct Draw(Schematic);

impl Draw {
    fn part(&mut self, kind: PartKind, x: f32, y: f32, rot: u8, params: &[&str]) -> u32 {
        let id = self.0.add(kind, [x, y]);
        if let Some(p) = self.0.part_mut(id) {
            p.rot = rot;
            for (i, v) in params.iter().enumerate() {
                if i < p.params.len() {
                    p.params[i] = v.to_string();
                }
            }
        }
        id
    }
    fn probe(&mut self, name: &str, x: f32, y: f32, to: (u32, u8)) {
        let id = self.part(PartKind::Probe, x, y, 0, &[]);
        if let Some(p) = self.0.part_mut(id) {
            p.label = name.into();
        }
        self.0.connect(to, (id, 0));
    }
    fn wire(&mut self, a: (u32, u8), b: (u32, u8)) {
        self.0.connect(a, b);
    }
}

/// The worked analog examples.
pub fn examples() -> Vec<(&'static str, Schematic)> {
    use PartKind as K;
    let mut out = Vec::new();

    // Voltage divider.
    let mut d = Draw(Schematic::default());
    let v = d.part(K::Vdc, 60.0, 100.0, 0, &["10"]);
    let r1 = d.part(K::Resistor, 160.0, 60.0, 0, &["1k"]);
    let r2 = d.part(K::Resistor, 270.0, 120.0, 1, &["1k"]);
    let g = d.part(K::Ground, 160.0, 240.0, 0, &[]);
    d.wire((v, 0), (r1, 0));
    d.wire((r1, 1), (r2, 0));
    d.wire((r2, 1), (g, 0));
    d.wire((v, 1), (g, 0));
    d.probe("sal", 330.0, 60.0, (r1, 1));
    out.push(("Divisor de tensión", d.0));

    // RC low-pass: step and Bode.
    let mut d = Draw(Schematic::default());
    let v = d.part(K::Vpulse, 60.0, 100.0, 0, &["0", "5", "10m", "5m", "1u"]);
    let r = d.part(K::Resistor, 160.0, 60.0, 0, &["1k"]);
    let c = d.part(K::Capacitor, 270.0, 120.0, 1, &["1u"]);
    let g = d.part(K::Ground, 160.0, 240.0, 0, &[]);
    d.wire((v, 0), (r, 0));
    d.wire((r, 1), (c, 0));
    d.wire((c, 1), (g, 0));
    d.wire((v, 1), (g, 0));
    d.probe("ent", 100.0, 20.0, (v, 0));
    d.probe("sal", 330.0, 60.0, (r, 1));
    d.0.analysis = Analysis { kind: AnKind::Tran, stop: "20m".into(), f1: "1".into(), f2: "100k".into(), ..Default::default() };
    out.push(("Filtro RC paso bajo (escalón y Bode)", d.0));

    // Half-wave rectifier with a smoothing capacitor.
    let mut d = Draw(Schematic::default());
    let v = d.part(K::Vsine, 60.0, 100.0, 0, &["10", "50", "0"]);
    let di = d.part(K::Diode, 160.0, 60.0, 0, &[]);
    let c = d.part(K::Capacitor, 270.0, 120.0, 1, &["100u"]);
    let r = d.part(K::Resistor, 350.0, 120.0, 1, &["1k"]);
    let g = d.part(K::Ground, 200.0, 240.0, 0, &[]);
    d.wire((v, 0), (di, 0));
    d.wire((di, 1), (c, 0));
    d.wire((di, 1), (r, 0));
    d.wire((c, 1), (g, 0));
    d.wire((r, 1), (g, 0));
    d.wire((v, 1), (g, 0));
    d.probe("ent", 100.0, 20.0, (v, 0));
    d.probe("sal", 410.0, 60.0, (r, 0));
    d.0.analysis = Analysis { kind: AnKind::Tran, stop: "60m".into(), ..Default::default() };
    out.push(("Rectificador de media onda con filtro", d.0));

    // Common-emitter amplifier.
    let mut d = Draw(Schematic::default());
    let vcc = d.part(K::Vdc, 620.0, 120.0, 0, &["12"]);
    let vin = d.part(K::Vsine, 40.0, 220.0, 0, &["10m", "1k", "0"]);
    let cin = d.part(K::Capacitor, 120.0, 190.0, 0, &["10u"]);
    let r1 = d.part(K::Resistor, 250.0, 60.0, 1, &["47k"]);
    let r2 = d.part(K::Resistor, 250.0, 260.0, 1, &["10k"]);
    let q = d.part(K::Npn, 360.0, 170.0, 0, &["100", "1e-14"]);
    let rc = d.part(K::Resistor, 380.0, 60.0, 1, &["4.7k"]);
    let re = d.part(K::Resistor, 380.0, 280.0, 1, &["1k"]);
    let ce = d.part(K::Capacitor, 460.0, 280.0, 1, &["100u"]);
    let g = d.part(K::Ground, 370.0, 400.0, 0, &[]);
    for (a, b) in [
        ((vin, 0), (cin, 0)),
        ((cin, 1), (q, 1)),
        ((r1, 1), (q, 1)),
        ((r2, 0), (q, 1)),
        ((rc, 1), (q, 0)),
        ((q, 2), (re, 0)),
        ((q, 2), (ce, 0)),
        ((vcc, 0), (rc, 0)),
        ((rc, 0), (r1, 0)),
    ] {
        d.wire(a, b);
    }
    for pin in [(vin, 1), (r2, 1), (re, 1), (ce, 1), (vcc, 1)] {
        d.wire(pin, (g, 0));
    }
    d.probe("ent", 90.0, 130.0, (vin, 0));
    d.probe("sal", 470.0, 150.0, (q, 0));
    d.0.analysis = Analysis { kind: AnKind::Tran, stop: "3m".into(), f1: "10".into(), f2: "10Meg".into(), ..Default::default() };
    out.push(("Amplificador en emisor común", d.0));

    // Inverting amplifier with an op-amp.
    let mut d = Draw(Schematic::default());
    let vin = d.part(K::Vsine, 40.0, 160.0, 0, &["0.5", "1k", "0"]);
    let r1 = d.part(K::Resistor, 120.0, 130.0, 0, &["1k"]);
    let r2 = d.part(K::Resistor, 250.0, 60.0, 0, &["10k"]);
    let u = d.part(K::OpAmp, 240.0, 120.0, 0, &[]);
    let g = d.part(K::Ground, 150.0, 280.0, 0, &[]);
    d.wire((vin, 0), (r1, 0));
    d.wire((r1, 1), (u, 0));
    d.wire((r2, 0), (u, 0));
    d.wire((r2, 1), (u, 2));
    d.wire((u, 1), (g, 0));
    d.wire((vin, 1), (g, 0));
    d.probe("ent", 90.0, 90.0, (vin, 0));
    d.probe("sal", 380.0, 150.0, (u, 2));
    d.0.analysis = Analysis { kind: AnKind::Tran, stop: "3m".into(), ..Default::default() };
    out.push(("Amplificador inversor con operacional (ganancia −10)", d.0));

    // Series RLC, output on the resistor: a band-pass.
    let mut d = Draw(Schematic::default());
    let v = d.part(K::Vsine, 40.0, 100.0, 0, &["1", "1.59k", "0"]);
    let l = d.part(K::Inductor, 120.0, 60.0, 0, &["10m"]);
    let c = d.part(K::Capacitor, 220.0, 60.0, 0, &["1u"]);
    let r = d.part(K::Resistor, 330.0, 120.0, 1, &["10"]);
    let g = d.part(K::Ground, 180.0, 240.0, 0, &[]);
    d.wire((v, 0), (l, 0));
    d.wire((l, 1), (c, 0));
    d.wire((c, 1), (r, 0));
    d.wire((r, 1), (g, 0));
    d.wire((v, 1), (g, 0));
    d.probe("sal", 390.0, 60.0, (r, 0));
    d.0.analysis = Analysis { kind: AnKind::Ac, f1: "100".into(), f2: "100k".into(), ..Default::default() };
    out.push(("RLC serie: resonancia", d.0));

    // Zener regulator, swept: the output follows the input until the Zener takes over.
    let mut d = Draw(Schematic::default());
    let v = d.part(K::Vdc, 60.0, 100.0, 0, &["12"]);
    let r = d.part(K::Resistor, 160.0, 60.0, 0, &["470"]);
    let z = d.part(K::Zener, 270.0, 120.0, 3, &["1e-14", "1", "5.1"]);
    let rl = d.part(K::Resistor, 350.0, 120.0, 1, &["1k"]);
    let g = d.part(K::Ground, 200.0, 240.0, 0, &[]);
    for (a, b) in [((v, 0), (r, 0)), ((r, 1), (z, 1)), ((r, 1), (rl, 0)), ((z, 0), (g, 0)), ((rl, 1), (g, 0)), ((v, 1), (g, 0))] {
        d.wire(a, b);
    }
    d.probe("sal", 410.0, 60.0, (rl, 0));
    d.0.analysis = Analysis { kind: AnKind::Dc, source: "V1".into(), from: "0".into(), to: "15".into(), ..Default::default() };
    out.push(("Regulador con Zener (barrido)", d.0));

    // Mains transformer, rectifier and filter, with a differential probe on the secondary.
    let mut d = Draw(Schematic::default());
    let v = d.part(K::Vsine, 40.0, 110.0, 0, &["100", "50", "0"]);
    let t = d.part(K::Transformer, 140.0, 100.0, 0, &["1", "10m", "0.999"]);
    let di = d.part(K::Diode, 260.0, 100.0, 0, &[]);
    let c = d.part(K::Capacitor, 370.0, 130.0, 1, &["470u"]);
    let rl = d.part(K::Resistor, 450.0, 130.0, 1, &["1k"]);
    let g = d.part(K::Ground, 300.0, 260.0, 0, &[]);
    let g2 = d.part(K::Ground, 40.0, 260.0, 0, &[]);
    for (a, b) in [
        ((v, 0), (t, 0)),
        ((v, 1), (t, 1)),
        ((v, 1), (g2, 0)),
        ((t, 2), (di, 0)),
        ((di, 1), (c, 0)),
        ((di, 1), (rl, 0)),
        ((t, 3), (g, 0)),
        ((c, 1), (g, 0)),
        ((rl, 1), (g, 0)),
    ] {
        d.wire(a, b);
    }
    let diff = d.part(K::ProbeDiff, 260.0, 150.0, 0, &[]);
    if let Some(p) = d.0.part_mut(diff) {
        p.label = "sec".into();
    }
    d.wire((t, 2), (diff, 0));
    d.wire((t, 3), (diff, 1));
    d.probe("sal", 510.0, 100.0, (rl, 0));
    d.0.analysis = Analysis { kind: AnKind::Tran, stop: "80m".into(), ..Default::default() };
    out.push(("Transformador, rectificador y filtro", d.0));
    out
}
