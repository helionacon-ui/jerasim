//! Logic circuits: gates, flip-flops, the usual medium-scale blocks, memories, buses (wires of
//! several bits) and circuits used as parts of others, wired pin to pin, and their simulation
//! step by step with a record of the signals (the timing diagram).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Switch,
    Clock,
    Zero,
    One,
    Led,
    Seg7,
    And(u8),
    Or(u8),
    Nand(u8),
    Nor(u8),
    Xor(u8),
    Xnor(u8),
    Not,
    Buf,
    FfD,
    FfJk,
    FfT,
    FfSr,
    LatchD,
    /// A multiplexer with this many select lines.
    Mux(u8),
    /// A decoder of this many address lines.
    Decoder(u8),
    /// An adder of this many bits, with carry in and out.
    Adder(u8),
    /// A binary counter of this many bits, with enable and synchronous clear.
    Counter(u8),
    /// A register of this many bits.
    Register(u8),
    Rom {
        addr: u8,
        data: u8,
    },
    Ram {
        addr: u8,
        data: u8,
    },
    /// A shift register: the serial input goes into Q0 and everything moves up.
    ShiftReg(u8),
    /// A counter that goes up or down.
    UpDown(u8),
    /// Bits into a bus, and a bus into bits.
    Join(u8),
    Split(u8),
    /// A number set by hand, out on a bus.
    Number(u8),
    /// Shows the number on a bus.
    Hex(u8),
    /// On buses: adder, comparator, 2-to-1 multiplexer, register with enable, and a counter
    /// that loads, counts up or down and clears.
    AddBus(u8),
    Compare(u8),
    MuxBus(u8),
    RegBus(u8),
    CountBus(u8),
    /// Word generator: on each clock edge it gives the next of its words (16 at most; `period`
    /// says how many are used) on a bus of this many bits.
    Words(u8),
    /// Logic analyser: this many one-bit inputs, each drawn in the timing diagram.
    Analyzer(u8),
    /// A note on the sheet: its name is the text. It has no pins.
    Note,
    /// A circuit used as a part: its switches are the inputs and its LEDs the outputs.
    Sub {
        ins: u8,
        outs: u8,
    },
}

fn bus(prefix: &str, n: u8) -> Vec<String> {
    (0..n).rev().map(|i| format!("{prefix}{i}")).collect()
}

fn names(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

impl Kind {
    /// The names of the input pins, top to bottom.
    pub fn inputs(&self) -> Vec<String> {
        match *self {
            Kind::Switch | Kind::Clock | Kind::Zero | Kind::One | Kind::Number(_) | Kind::Note => vec![],
            Kind::Led => names(&[""]),
            Kind::Seg7 => names(&["8", "4", "2", "1"]),
            Kind::And(n) | Kind::Or(n) | Kind::Nand(n) | Kind::Nor(n) | Kind::Xor(n) | Kind::Xnor(n) => vec![String::new(); n.max(2) as usize],
            Kind::Not | Kind::Buf => names(&[""]),
            Kind::FfD => names(&["D", "CLK"]),
            Kind::FfJk => names(&["J", "CLK", "K"]),
            Kind::FfT => names(&["T", "CLK"]),
            Kind::FfSr => names(&["S", "CLK", "R"]),
            Kind::LatchD => names(&["D", "EN"]),
            Kind::Mux(k) => {
                let mut v: Vec<String> = (0..1u32 << k).map(|i| format!("D{i}")).collect();
                v.extend(bus("S", k));
                v
            }
            Kind::Decoder(k) => bus("A", k),
            Kind::Adder(n) => {
                let mut v = bus("A", n);
                v.extend(bus("B", n));
                v.push("Cin".into());
                v
            }
            Kind::Counter(_) => names(&["CLK", "EN", "CLR"]),
            Kind::Register(n) => {
                let mut v = bus("D", n);
                v.push("CLK".into());
                v
            }
            Kind::Rom { addr, .. } => bus("A", addr),
            Kind::Ram { addr, data } => {
                let mut v = bus("A", addr);
                v.extend(bus("DI", data));
                v.push("WE".into());
                v.push("CLK".into());
                v
            }
            Kind::ShiftReg(_) => names(&["SI", "CLK"]),
            Kind::UpDown(_) => names(&["CLK", "UP", "EN", "CLR"]),
            Kind::Join(n) => bus("", n),
            Kind::Split(_) | Kind::Hex(_) => names(&[""]),
            Kind::AddBus(_) => names(&["A", "B", "Cin"]),
            Kind::Compare(_) => names(&["A", "B"]),
            Kind::MuxBus(_) => names(&["A", "B", "S"]),
            Kind::RegBus(_) => names(&["D", "CLK", "EN"]),
            Kind::CountBus(_) => names(&["D", "LOAD", "UP", "EN", "CLR", "CLK"]),
            Kind::Words(_) => names(&["CLK"]),
            Kind::Analyzer(n) => (0..n).map(|k| k.to_string()).collect(),
            Kind::Sub { ins, .. } => (0..ins).map(|i| format!("E{i}")).collect(),
        }
    }

    /// The names of the output pins, top to bottom.
    pub fn outputs(&self) -> Vec<String> {
        match *self {
            Kind::Switch | Kind::Clock | Kind::Zero | Kind::One | Kind::Number(_) => names(&[""]),
            Kind::Led | Kind::Seg7 | Kind::Hex(_) | Kind::Note => vec![],
            Kind::And(_) | Kind::Or(_) | Kind::Nand(_) | Kind::Nor(_) | Kind::Xor(_) | Kind::Xnor(_) | Kind::Not | Kind::Buf => names(&[""]),
            Kind::FfD | Kind::FfJk | Kind::FfT | Kind::FfSr | Kind::LatchD => names(&["Q", "Q'"]),
            Kind::Mux(_) => names(&["Y"]),
            Kind::Decoder(k) => (0..1u32 << k).map(|i| format!("Y{i}")).collect(),
            Kind::Adder(n) => {
                let mut v = bus("S", n);
                v.push("Cout".into());
                v
            }
            Kind::Counter(n) | Kind::Register(n) | Kind::ShiftReg(n) | Kind::UpDown(n) => bus("Q", n),
            Kind::Rom { data, .. } => bus("D", data),
            Kind::Ram { data, .. } => bus("DO", data),
            Kind::Join(_) => names(&[""]),
            Kind::Split(n) => bus("", n),
            Kind::AddBus(_) => names(&["S", "Cout"]),
            Kind::Compare(_) => names(&["A>B", "A=B", "A<B"]),
            Kind::MuxBus(_) => names(&["Y"]),
            Kind::RegBus(_) | Kind::CountBus(_) => names(&["Q"]),
            Kind::Words(_) => names(&["W"]),
            Kind::Analyzer(_) => vec![],
            Kind::Sub { outs, .. } => (0..outs).map(|i| format!("S{i}")).collect(),
        }
    }

    /// How many bits an input pin takes (1, or more for a bus).
    pub fn in_width(&self, pin: usize) -> u8 {
        match *self {
            Kind::Split(n) | Kind::Hex(n) | Kind::Compare(n) => n,
            Kind::AddBus(n) | Kind::MuxBus(n) if pin < 2 => n,
            Kind::RegBus(n) | Kind::CountBus(n) if pin == 0 => n,
            _ => 1,
        }
    }

    /// How many bits an output pin gives.
    pub fn out_width(&self, pin: usize) -> u8 {
        match *self {
            Kind::Join(n) | Kind::Number(n) | Kind::MuxBus(n) | Kind::RegBus(n) | Kind::CountBus(n) | Kind::Words(n) => n,
            Kind::AddBus(n) if pin == 0 => n,
            _ => 1,
        }
    }

    /// The name shown in the component list.
    pub fn title(&self) -> String {
        match *self {
            Kind::Switch => "Interruptor".into(),
            Kind::Clock => "Reloj".into(),
            Kind::Zero => "Constante 0".into(),
            Kind::One => "Constante 1".into(),
            Kind::Led => "LED".into(),
            Kind::Seg7 => "Display 7 segmentos".into(),
            Kind::And(n) => format!("AND {n}"),
            Kind::Or(n) => format!("OR {n}"),
            Kind::Nand(n) => format!("NAND {n}"),
            Kind::Nor(n) => format!("NOR {n}"),
            Kind::Xor(n) => format!("XOR {n}"),
            Kind::Xnor(n) => format!("XNOR {n}"),
            Kind::Not => "NOT".into(),
            Kind::Buf => "Buffer".into(),
            Kind::FfD => "Biestable D".into(),
            Kind::FfJk => "Biestable JK".into(),
            Kind::FfT => "Biestable T".into(),
            Kind::FfSr => "Biestable SR".into(),
            Kind::LatchD => "Latch D".into(),
            Kind::Mux(k) => format!("Multiplexor {}:1", 1u32 << k),
            Kind::Decoder(k) => format!("Decodificador {k}:{}", 1u32 << k),
            Kind::Adder(n) => format!("Sumador {n} bits"),
            Kind::Counter(n) => format!("Contador {n} bits"),
            Kind::Register(n) => format!("Registro {n} bits"),
            Kind::Rom { addr, data } => format!("ROM {}×{data}", 1u32 << addr),
            Kind::Ram { addr, data } => format!("RAM {}×{data}", 1u32 << addr),
            Kind::ShiftReg(n) => format!("Registro de desplazamiento {n} bits"),
            Kind::UpDown(n) => format!("Contador arriba/abajo {n} bits"),
            Kind::Join(n) => format!("Unir {n} bits en un bus"),
            Kind::Split(n) => format!("Separar un bus de {n} bits"),
            Kind::Number(n) => format!("Número de {n} bits"),
            Kind::Hex(n) => format!("Visor de {n} bits"),
            Kind::AddBus(n) => format!("Sumador de buses ({n} bits)"),
            Kind::Compare(n) => format!("Comparador ({n} bits)"),
            Kind::MuxBus(n) => format!("Multiplexor de buses ({n} bits)"),
            Kind::RegBus(n) => format!("Registro con bus ({n} bits)"),
            Kind::CountBus(n) => format!("Contador con carga ({n} bits)"),
            Kind::Words(n) => format!("Generador de palabras ({n} bits)"),
            Kind::Analyzer(n) => format!("Analizador lógico ({n} canales)"),
            Kind::Note => "Texto".into(),
            Kind::Sub { .. } => "Bloque".into(),
        }
    }

    /// The short text drawn inside the box of the component.
    pub fn short(&self) -> &'static str {
        match self {
            Kind::And(_) | Kind::Nand(_) => "&",
            Kind::Or(_) | Kind::Nor(_) => "≥1",
            Kind::Xor(_) | Kind::Xnor(_) => "=1",
            Kind::Not | Kind::Buf => "1",
            Kind::FfD => "D",
            Kind::FfJk => "JK",
            Kind::FfT => "T",
            Kind::FfSr => "SR",
            Kind::LatchD => "Latch",
            Kind::Mux(_) | Kind::MuxBus(_) => "MUX",
            Kind::Decoder(_) => "DEC",
            Kind::Adder(_) | Kind::AddBus(_) => "Σ",
            Kind::Counter(_) | Kind::UpDown(_) | Kind::CountBus(_) => "CTR",
            Kind::Words(_) => "GEN",
            Kind::Analyzer(_) => "AL",
            Kind::Register(_) | Kind::RegBus(_) => "REG",
            Kind::ShiftReg(_) => "SRG",
            Kind::Compare(_) => "COMP",
            Kind::Rom { .. } => "ROM",
            Kind::Ram { .. } => "RAM",
            _ => "",
        }
    }

    /// Whether the output is drawn with the little circle of negation.
    pub fn negated(&self) -> bool {
        matches!(self, Kind::Nand(_) | Kind::Nor(_) | Kind::Xnor(_) | Kind::Not)
    }

    /// The words of the memory, if it is one: (address bits, data bits).
    pub fn memory(&self) -> Option<(u8, u8)> {
        match *self {
            Kind::Rom { addr, data } | Kind::Ram { addr, data } => Some((addr, data)),
            Kind::Words(n) => Some((4, n)),
            _ => None,
        }
    }

    /// Whether it remembers (so a truth table makes no sense).
    fn remembers(&self) -> bool {
        matches!(
            self,
            Kind::FfD
                | Kind::FfJk
                | Kind::FfT
                | Kind::FfSr
                | Kind::LatchD
                | Kind::Counter(_)
                | Kind::Register(_)
                | Kind::Ram { .. }
                | Kind::Clock
                | Kind::ShiftReg(_)
                | Kind::UpDown(_)
                | Kind::RegBus(_)
                | Kind::CountBus(_)
                | Kind::Words(_)
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comp {
    pub id: u32,
    pub kind: Kind,
    pub pos: [f32; 2],
    #[serde(default)]
    pub label: String,
    /// A switch: closed (1) or open (0).
    #[serde(default)]
    pub on: bool,
    /// A clock: how many steps each half of its period lasts.
    #[serde(default)]
    pub period: u32,
    /// A memory: its words (a RAM starts from them). A number: its value, in the first.
    #[serde(default)]
    pub mem: Vec<u32>,
    /// A block: the circuit inside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<Box<Circuit>>,
}

impl Comp {
    /// The names of its pins: those of its kind, or for a block those of the circuit inside.
    pub fn pin_names(&self) -> (Vec<String>, Vec<String>) {
        match &self.sub {
            Some(inner) if matches!(self.kind, Kind::Sub { .. }) => {
                let (ins, outs) = inner.ports();
                (ins.into_iter().map(|p| p.0).collect(), outs.into_iter().map(|p| p.0).collect())
            }
            _ => (self.kind.inputs(), self.kind.outputs()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wire {
    /// (component id, output pin).
    pub from: (u32, u8),
    /// (component id, input pin).
    pub to: (u32, u8),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Circuit {
    pub comps: Vec<Comp>,
    pub wires: Vec<Wire>,
    #[serde(default)]
    pub next_id: u32,
}

/// A circuit kept to be used as a part of others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub name: String,
    pub circuit: Circuit,
}

/// The inputs or the outputs of a circuit: the name of each and which part it is.
pub type Ports = Vec<(String, usize)>;

impl Circuit {
    pub fn add(&mut self, kind: Kind, pos: [f32; 2], label: &str) -> u32 {
        self.next_id = self.next_id.max(self.comps.iter().map(|c| c.id).max().unwrap_or(0)) + 1;
        let mem = match kind {
            Kind::Number(_) => vec![0],
            _ => kind.memory().map(|(a, _)| vec![0; 1 << a]).unwrap_or_default(),
        };
        let period = if matches!(kind, Kind::Words(_)) { 16 } else { 1 };
        self.comps.push(Comp { id: self.next_id, kind, pos, label: label.into(), on: false, period, mem, sub: None });
        self.next_id
    }
    /// Adds a block: a part that holds a copy of `block`'s circuit.
    pub fn add_block(&mut self, block: &Block, pos: [f32; 2]) -> u32 {
        let (ins, outs) = block.circuit.ports();
        let id = self.add(Kind::Sub { ins: ins.len() as u8, outs: outs.len() as u8 }, pos, &block.name);
        if let Some(c) = self.comp_mut(id) {
            c.sub = Some(Box::new(block.circuit.clone()));
        }
        id
    }
    pub fn comp(&self, id: u32) -> Option<&Comp> {
        self.comps.iter().find(|c| c.id == id)
    }
    pub fn comp_mut(&mut self, id: u32) -> Option<&mut Comp> {
        self.comps.iter_mut().find(|c| c.id == id)
    }
    /// The circuit's inputs (its switches) and outputs (its LEDs), by name.
    pub fn ports(&self) -> (Ports, Ports) {
        let name = |x: &Comp, prefix: &str| if x.label.is_empty() { format!("{prefix}{}", x.id) } else { x.label.clone() };
        let mut ins: Ports = self.comps.iter().enumerate().filter(|(_, x)| x.kind == Kind::Switch).map(|(i, x)| (name(x, "S"), i)).collect();
        let mut outs: Ports = self.comps.iter().enumerate().filter(|(_, x)| x.kind == Kind::Led).map(|(i, x)| (name(x, "L"), i)).collect();
        ins.sort();
        outs.sort();
        (ins, outs)
    }
    /// The widths of an output and of the input it would go to: they must be the same to wire them.
    pub fn widths(&self, from: (u32, u8), to: (u32, u8)) -> Option<(u8, u8)> {
        Some((self.comp(from.0)?.kind.out_width(from.1 as usize), self.comp(to.0)?.kind.in_width(to.1 as usize)))
    }
    /// Wires an output to an input; an input keeps only its newest wire.
    pub fn connect(&mut self, from: (u32, u8), to: (u32, u8)) {
        self.wires.retain(|w| w.to != to);
        self.wires.push(Wire { from, to });
    }
    pub fn remove(&mut self, id: u32) {
        self.comps.retain(|c| c.id != id);
        self.wires.retain(|w| w.from.0 != id && w.to.0 != id);
    }
    /// These parts and the wires among them, to paste somewhere else.
    pub fn copy(&self, ids: &[u32]) -> Circuit {
        Circuit {
            comps: self.comps.iter().filter(|c| ids.contains(&c.id)).cloned().collect(),
            wires: self.wires.iter().filter(|w| ids.contains(&w.from.0) && ids.contains(&w.to.0)).copied().collect(),
            next_id: 0,
        }
    }

    /// Adds a copy of `clip`, moved by `offset`. Returns the new parts.
    pub fn paste(&mut self, clip: &Circuit, offset: [f32; 2]) -> Vec<u32> {
        let mut map: Vec<(u32, u32)> = Vec::new();
        for old in &clip.comps {
            // Names of switches and LEDs are how the truth table tells them apart: a copy gets its own.
            let taken = self.comps.iter().any(|c| c.label == old.label);
            let own_name = matches!(old.kind, Kind::Switch | Kind::Led | Kind::Clock);
            let label = if taken && own_name && !old.label.is_empty() {
                (2..).map(|k| format!("{}{k}", old.label)).find(|l| !self.comps.iter().any(|c| c.label == *l)).unwrap_or_default()
            } else {
                old.label.clone()
            };
            let id = self.add(old.kind, [old.pos[0] + offset[0], old.pos[1] + offset[1]], &label);
            if let Some(c) = self.comp_mut(id) {
                (c.on, c.period, c.mem, c.sub) = (old.on, old.period, old.mem.clone(), old.sub.clone());
            }
            map.push((old.id, id));
        }
        let new = |id: u32| map.iter().find(|m| m.0 == id).map(|m| m.1);
        for w in &clip.wires {
            if let (Some(a), Some(b)) = (new(w.from.0), new(w.to.0)) {
                self.connect((a, w.from.1), (b, w.to.1));
            }
        }
        map.into_iter().map(|m| m.1).collect()
    }

    /// Drops wires that point at pins that are no longer there.
    pub fn prune(&mut self) {
        let comps = &self.comps;
        self.wires.retain(|w| {
            let from = comps.iter().find(|c| c.id == w.from.0).is_some_and(|c| (w.from.1 as usize) < c.kind.outputs().len());
            let to = comps.iter().find(|c| c.id == w.to.0).is_some_and(|c| (w.to.1 as usize) < c.kind.inputs().len());
            from && to
        });
    }

    /// Whether anything in it (or in its blocks) remembers.
    pub fn sequential(&self) -> bool {
        self.comps.iter().any(|x| x.kind.remembers() || x.sub.as_ref().is_some_and(|s| s.sequential()))
    }
}

/// One recorded signal of the timing diagram.
#[derive(Clone, Debug)]
pub struct Trace {
    pub name: String,
    pub comp: usize,
    /// How many bits it has: 1 draws a level, more draws the number.
    pub bits: u8,
    /// Which input of the part it shows (an analyser has several).
    pub pin: usize,
    pub samples: Vec<u64>,
}

const TRACE_CAP: usize = 2000;

/// A clocked part taking its new value: (part, value, a RAM word to write as (address, data)).
type Update = (usize, u64, Option<(usize, u32)>);

/// A block running inside a simulation: its circuit, its own state and where its ports are.
#[derive(Clone, Debug)]
struct Inner {
    circuit: Circuit,
    sim: Box<Sim>,
    ins: Vec<usize>,
    outs: Vec<usize>,
}

/// A circuit run from outside as one part: give it its inputs, read its outputs. This is how
/// a digital block works among analog parts.
#[derive(Clone, Debug)]
pub struct Runner(Inner);

impl Runner {
    pub fn new(c: &Circuit) -> Runner {
        let (ins, outs) = c.ports();
        Runner(Inner {
            circuit: c.clone(),
            sim: Box::new(Sim::new(c)),
            ins: ins.into_iter().map(|p| p.1).collect(),
            outs: outs.into_iter().map(|p| p.1).collect(),
        })
    }
    /// Sets the inputs (in the order of `Circuit::ports`), lets the circuit answer (a clock
    /// input that rises moves its flip-flops) and gives the outputs.
    pub fn drive(&mut self, ins: &[bool]) -> Vec<bool> {
        let inner = &mut self.0;
        for (k, at) in inner.ins.iter().enumerate() {
            inner.circuit.comps[*at].on = ins.get(k).copied().unwrap_or(false);
        }
        inner.sim.propagate(&inner.circuit);
        inner.outs.iter().map(|led| inner.sim.input(*led, 0)).collect()
    }
}

/// The state of a running circuit. Made for one circuit; make a new one when its parts or wires
/// change (switches may be flipped freely while it runs).
#[derive(Clone, Debug)]
pub struct Sim {
    out_off: Vec<usize>,
    vals: Vec<u64>,
    /// For each component, for each input: the index in `vals` it reads, if wired.
    src: Vec<Vec<Option<usize>>>,
    state: Vec<u64>,
    ram: Vec<Vec<u32>>,
    prev_clk: Vec<bool>,
    inner: Vec<Option<Inner>>,
    pub time: u64,
    pub traces: Vec<Trace>,
    /// The circuit did not settle (a loop of gates that keeps changing).
    pub unstable: bool,
}

fn word(bits: &[u64]) -> u64 {
    bits.iter().fold(0, |acc, &b| acc << 1 | (b & 1))
}

fn mask(n: u8) -> u64 {
    if n >= 64 { u64::MAX } else { (1u64 << n) - 1 }
}

fn bits_of(v: u64, n: u8) -> Vec<u64> {
    (0..n).rev().map(|b| v >> b & 1).collect()
}

impl Sim {
    pub fn new(c: &Circuit) -> Sim {
        Sim::nested(c, 0)
    }

    fn nested(c: &Circuit, depth: u32) -> Sim {
        let mut out_off = Vec::with_capacity(c.comps.len());
        let mut total = 0;
        for comp in &c.comps {
            out_off.push(total);
            total += comp.kind.outputs().len();
        }
        let index = |id: u32| c.comps.iter().position(|x| x.id == id);
        let src = c
            .comps
            .iter()
            .map(|comp| {
                (0..comp.kind.inputs().len())
                    .map(|pin| {
                        let w = c.wires.iter().find(|w| w.to == (comp.id, pin as u8))?;
                        let from = index(w.from.0)?;
                        ((w.from.1 as usize) < c.comps[from].kind.outputs().len()).then(|| out_off[from] + w.from.1 as usize)
                    })
                    .collect()
            })
            .collect();
        let traces = c
            .comps
            .iter()
            .enumerate()
            .filter(|(_, x)| matches!(x.kind, Kind::Clock | Kind::Switch | Kind::Led | Kind::Number(_) | Kind::Hex(_) | Kind::Analyzer(_)))
            .flat_map(|(i, x)| {
                let name = if x.label.is_empty() { x.kind.title() } else { x.label.clone() };
                match x.kind {
                    // One line for each channel of an analyser that has a wire.
                    Kind::Analyzer(n) => (0..n as usize)
                        .filter(|k| c.wires.iter().any(|w| w.to == (x.id, *k as u8)))
                        .map(|k| Trace {
                            name: format!("{}{k}", if x.label.is_empty() { "AL" } else { x.label.as_str() }),
                            comp: i,
                            bits: 1,
                            pin: k,
                            samples: Vec::new(),
                        })
                        .collect::<Vec<_>>(),
                    Kind::Number(n) | Kind::Hex(n) => vec![Trace { name, comp: i, bits: n, pin: 0, samples: Vec::new() }],
                    _ => vec![Trace { name, comp: i, bits: 1, pin: 0, samples: Vec::new() }],
                }
            })
            .collect();
        // Blocks get a simulation of their own (a block inside itself would never end: 6 deep at most).
        let inner = c
            .comps
            .iter()
            .map(|x| {
                let sub = x.sub.as_ref().filter(|_| matches!(x.kind, Kind::Sub { .. }) && depth < 6)?;
                let (ins, outs) = sub.ports();
                Some(Inner {
                    circuit: (**sub).clone(),
                    sim: Box::new(Sim::nested(sub, depth + 1)),
                    ins: ins.into_iter().map(|p| p.1).collect(),
                    outs: outs.into_iter().map(|p| p.1).collect(),
                })
            })
            .collect();
        let mut sim = Sim {
            out_off,
            vals: vec![0; total],
            src,
            state: vec![0; c.comps.len()],
            ram: c.comps.iter().map(|x| if matches!(x.kind, Kind::Ram { .. }) { x.mem.clone() } else { Vec::new() }).collect(),
            prev_clk: vec![false; c.comps.len()],
            inner,
            time: 0,
            traces,
            unstable: false,
        };
        sim.propagate(c);
        sim.record(c);
        sim
    }

    fn pin(&self, comp: usize, pin: usize, default: u64) -> u64 {
        match self.src.get(comp).and_then(|s| s.get(pin)).copied().flatten() {
            Some(i) => self.vals[i],
            None => default,
        }
    }
    /// The value at an input pin (an input left unwired reads 0).
    pub fn input(&self, comp: usize, pin: usize) -> bool {
        self.pin(comp, pin, 0) & 1 == 1
    }
    /// The number at an input pin (a bus).
    pub fn input_word(&self, comp: usize, pin: usize) -> u64 {
        self.pin(comp, pin, 0)
    }
    pub fn output(&self, comp: usize, pin: usize) -> bool {
        self.output_word(comp, pin) & 1 == 1
    }
    pub fn output_word(&self, comp: usize, pin: usize) -> u64 {
        self.out_off.get(comp).and_then(|o| self.vals.get(o + pin)).copied().unwrap_or(0)
    }
    /// What a flip-flop, counter or register holds.
    pub fn state(&self, comp: usize) -> u64 {
        self.state.get(comp).copied().unwrap_or(0)
    }
    /// The words of a RAM as they are now.
    pub fn ram_words(&self, comp: usize) -> &[u32] {
        self.ram.get(comp).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Every combinational output once; true when something changed.
    fn pass(&mut self, c: &Circuit) -> bool {
        let mut changed = false;
        for (i, comp) in c.comps.iter().enumerate() {
            let ins: Vec<u64> = (0..self.src[i].len()).map(|p| self.pin(i, p, 0)).collect();
            let bit = |p: usize| ins.get(p).copied().unwrap_or(0) & 1 == 1;
            // Gates work with the inputs that are wired.
            let wired: Vec<bool> = (0..ins.len()).filter(|&p| self.src[i][p].is_some()).map(bit).collect();
            let q = self.state[i];
            let b = |v: bool| v as u64;
            let outs: Vec<u64> = match comp.kind {
                Kind::Switch => vec![b(comp.on)],
                Kind::Clock => vec![(self.time / comp.period.max(1) as u64) % 2],
                Kind::Zero => vec![0],
                Kind::One => vec![1],
                Kind::Led | Kind::Seg7 | Kind::Hex(_) | Kind::Note => vec![],
                Kind::And(_) => vec![b(!wired.is_empty() && wired.iter().all(|&x| x))],
                Kind::Nand(_) => vec![b(!(!wired.is_empty() && wired.iter().all(|&x| x)))],
                Kind::Or(_) => vec![b(wired.iter().any(|&x| x))],
                Kind::Nor(_) => vec![b(!wired.iter().any(|&x| x))],
                Kind::Xor(_) => vec![b(wired.iter().filter(|&&x| x).count() % 2 == 1)],
                Kind::Xnor(_) => vec![b(wired.iter().filter(|&&x| x).count() % 2 == 0)],
                Kind::Not => vec![b(!bit(0))],
                Kind::Buf => vec![b(bit(0))],
                Kind::FfD | Kind::FfJk | Kind::FfT | Kind::FfSr => vec![q & 1, (q & 1) ^ 1],
                Kind::LatchD => {
                    if bit(1) {
                        self.state[i] = ins[0] & 1;
                    }
                    let q = self.state[i];
                    vec![q & 1, (q & 1) ^ 1]
                }
                Kind::Mux(k) => {
                    let data = 1usize << k;
                    vec![ins[word(&ins[data..]) as usize] & 1]
                }
                Kind::Decoder(k) => {
                    let a = word(&ins);
                    (0..1u64 << k).map(|y| b(y == a)).collect()
                }
                Kind::Adder(n) => {
                    let n = n as usize;
                    let sum = word(&ins[..n]) + word(&ins[n..2 * n]) + (ins[2 * n] & 1);
                    let mut v = bits_of(sum, n as u8);
                    v.push(sum >> n & 1);
                    v
                }
                Kind::Counter(n) | Kind::Register(n) | Kind::ShiftReg(n) | Kind::UpDown(n) => bits_of(q, n),
                Kind::Rom { data, .. } => bits_of(comp.mem.get(word(&ins) as usize).copied().unwrap_or(0) as u64, data),
                Kind::Ram { addr, data } => bits_of(self.ram[i].get(word(&ins[..addr as usize]) as usize).copied().unwrap_or(0) as u64, data),
                Kind::Join(_) => vec![word(&ins)],
                Kind::Split(n) => bits_of(ins[0], n),
                Kind::Number(n) => vec![comp.mem.first().copied().unwrap_or(0) as u64 & mask(n)],
                Kind::AddBus(n) => {
                    let sum = (ins[0] & mask(n)) as u128 + (ins[1] & mask(n)) as u128 + (ins[2] & 1) as u128;
                    vec![sum as u64 & mask(n), (sum >> n) as u64 & 1]
                }
                Kind::Compare(n) => {
                    let (x, y) = (ins[0] & mask(n), ins[1] & mask(n));
                    vec![b(x > y), b(x == y), b(x < y)]
                }
                Kind::MuxBus(n) => vec![(if bit(2) { ins[1] } else { ins[0] }) & mask(n)],
                Kind::RegBus(_) | Kind::CountBus(_) => vec![q],
                Kind::Words(n) => vec![comp.mem.get(q as usize).copied().unwrap_or(0) as u64 & mask(n)],
                Kind::Analyzer(_) => vec![],
                Kind::Sub { outs, .. } => match &mut self.inner[i] {
                    Some(inner) => {
                        for (k, at) in inner.ins.iter().enumerate() {
                            inner.circuit.comps[*at].on = ins.get(k).copied().unwrap_or(0) & 1 == 1;
                        }
                        inner.sim.propagate(&inner.circuit);
                        (0..outs as usize).map(|k| inner.outs.get(k).map_or(0, |led| b(inner.sim.input(*led, 0)))).collect()
                    }
                    None => vec![0; outs as usize],
                },
            };
            for (p, v) in outs.into_iter().enumerate() {
                let slot = &mut self.vals[self.out_off[i] + p];
                if *slot != v {
                    *slot = v;
                    changed = true;
                }
            }
        }
        changed
    }

    fn settle(&mut self, c: &Circuit) {
        for _ in 0..200 {
            if !self.pass(c) {
                return;
            }
        }
        self.unstable = true;
    }

    /// Settles the gates, then lets every flip-flop that sees its clock rise take its new value
    /// (all at once, from what was at their inputs), and again while more clocks rise.
    pub fn propagate(&mut self, c: &Circuit) {
        self.unstable = false;
        for _ in 0..64 {
            self.settle(c);
            let mut updates: Vec<Update> = Vec::new();
            for (i, comp) in c.comps.iter().enumerate() {
                let clk_pin = match comp.kind {
                    Kind::FfD | Kind::FfJk | Kind::FfT | Kind::FfSr | Kind::ShiftReg(_) | Kind::RegBus(_) => 1,
                    Kind::Counter(_) | Kind::UpDown(_) | Kind::Words(_) => 0,
                    Kind::Register(n) => n as usize,
                    Kind::Ram { addr, data } => (addr + data) as usize + 1,
                    Kind::CountBus(_) => 5,
                    _ => continue,
                };
                let clk = self.input(i, clk_pin);
                let rising = clk && !self.prev_clk[i];
                self.prev_clk[i] = clk;
                if !rising {
                    continue;
                }
                let q = self.state[i];
                let ins: Vec<u64> = (0..self.src[i].len()).map(|p| self.pin(i, p, 0)).collect();
                let bit = |p: usize| ins[p] & 1 == 1;
                // An enable (or the «up» of a counter) left unwired counts as 1.
                let on = |p: usize| self.pin(i, p, 1) & 1 == 1;
                let mut write = None;
                let next = match comp.kind {
                    Kind::FfD => ins[0] & 1,
                    Kind::FfT => q ^ (ins[0] & 1),
                    Kind::FfJk | Kind::FfSr => match (bit(0), bit(2)) {
                        (true, false) => 1,
                        (false, true) => 0,
                        (true, true) if comp.kind == Kind::FfJk => q ^ 1,
                        _ => q,
                    },
                    Kind::Counter(n) => {
                        if bit(2) {
                            0
                        } else if on(1) {
                            (q + 1) & mask(n)
                        } else {
                            q
                        }
                    }
                    Kind::UpDown(n) => {
                        if bit(3) {
                            0
                        } else if !on(2) {
                            q
                        } else if on(1) {
                            q.wrapping_add(1) & mask(n)
                        } else {
                            q.wrapping_sub(1) & mask(n)
                        }
                    }
                    Kind::ShiftReg(n) => (q << 1 | (ins[0] & 1)) & mask(n),
                    Kind::Register(n) => word(&ins[..n as usize]),
                    Kind::Words(_) => (q + 1) % comp.period.clamp(1, 16) as u64,
                    Kind::RegBus(n) => {
                        if on(2) {
                            ins[0] & mask(n)
                        } else {
                            q
                        }
                    }
                    Kind::CountBus(n) => {
                        if bit(4) {
                            0
                        } else if bit(1) {
                            ins[0] & mask(n)
                        } else if !on(3) {
                            q
                        } else if on(2) {
                            q.wrapping_add(1) & mask(n)
                        } else {
                            q.wrapping_sub(1) & mask(n)
                        }
                    }
                    Kind::Ram { addr, data } => {
                        let (a, d) = (addr as usize, data as usize);
                        if bit(a + d) {
                            write = Some((word(&ins[..a]) as usize, word(&ins[a..a + d]) as u32));
                        }
                        q
                    }
                    _ => q,
                };
                updates.push((i, next, write));
            }
            if updates.is_empty() {
                return;
            }
            for (i, next, write) in updates {
                self.state[i] = next;
                if let Some((a, d)) = write
                    && let Some(w) = self.ram[i].get_mut(a)
                {
                    *w = d;
                }
            }
        }
        self.unstable = true;
    }

    fn record(&mut self, c: &Circuit) {
        for t in 0..self.traces.len() {
            let comp = self.traces[t].comp;
            let v = if matches!(c.comps[comp].kind, Kind::Led | Kind::Hex(_) | Kind::Analyzer(_)) {
                self.pin(comp, self.traces[t].pin, 0)
            } else {
                self.output_word(comp, 0)
            };
            let tr = &mut self.traces[t];
            if tr.samples.len() >= TRACE_CAP {
                tr.samples.remove(0);
            }
            tr.samples.push(v);
        }
    }

    /// One step of time: clocks move, the circuit reacts and the signals are recorded.
    pub fn step(&mut self, c: &Circuit) {
        self.time += 1;
        self.propagate(c);
        self.record(c);
    }
}

/// The truth table of a combinational circuit: its switches are the inputs, its LEDs the outputs.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    /// For each combination of inputs (the first switch is the most significant bit), each LED.
    pub rows: Vec<Vec<bool>>,
}

pub fn truth_table(c: &Circuit) -> Result<Table, String> {
    if c.sequential() {
        return Err("la tabla de verdad es para circuitos combinacionales (sin biestables ni reloj)".into());
    }
    let (ins, outs) = c.ports();
    if ins.is_empty() || outs.is_empty() {
        return Err("hacen falta al menos un interruptor y un LED".into());
    }
    if ins.len() > 8 {
        return Err("demasiados interruptores (máximo 8)".into());
    }
    let mut work = c.clone();
    let n = ins.len();
    let mut rows = Vec::new();
    for m in 0..1u32 << n {
        for (k, (_, i)) in ins.iter().enumerate() {
            work.comps[*i].on = m >> (n - 1 - k) & 1 == 1;
        }
        let sim = Sim::new(&work);
        if sim.unstable {
            return Err("el circuito no se estabiliza (hay un lazo de puertas)".into());
        }
        rows.push(outs.iter().map(|(_, i)| sim.input(*i, 0)).collect());
    }
    Ok(Table { inputs: ins.into_iter().map(|x| x.0).collect(), outputs: outs.into_iter().map(|x| x.0).collect(), rows })
}
