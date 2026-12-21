//! JeraSim's engine: everything that is not drawing. Boolean minimisation and Karnaugh maps
//! (`logic`), Moore and Mealy machines down to their circuit (`fsm`) and the simulation of logic
//! circuits with memories (`circuit`). A project file (`.jsim`) holds one of each.

pub mod analog;
pub mod asc;
pub mod circuit;
pub mod fsm;
pub mod library;
pub mod logic;
pub mod schematic;
pub mod spice;

use serde::{Deserialize, Serialize};

pub const FILE_EXTENSION: &str = "jsim";

/// Which of the three tools a project is mainly about (the one shown when it is opened).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Tool {
    #[default]
    Circuit,
    Fsm,
    Kmap,
    Analog,
}

/// A Karnaugh map being worked on: its variables (the first is the most significant bit) and
/// one value per minterm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KmapDoc {
    pub vars: Vec<String>,
    pub cells: Vec<logic::Val>,
}

impl Default for KmapDoc {
    fn default() -> Self {
        KmapDoc::new(4)
    }
}

impl KmapDoc {
    pub fn new(n: usize) -> Self {
        let n = n.clamp(2, 6);
        KmapDoc { vars: (0..n).map(|i| ((b'A' + i as u8) as char).to_string()).collect(), cells: vec![logic::Val::Zero; 1 << n] }
    }
    /// Keeps the table in step with the number of variables.
    pub fn fix(&mut self) {
        if self.vars.len() < 2 || self.vars.len() > 6 {
            *self = KmapDoc::new(self.vars.len());
        }
        self.cells.resize(1 << self.vars.len(), logic::Val::Zero);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Project {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tool: Tool,
    #[serde(default)]
    pub circuit: circuit::Circuit,
    #[serde(default)]
    pub fsm: fsm::Fsm,
    #[serde(default)]
    pub kmap: KmapDoc,
    #[serde(default)]
    pub analog: schematic::Schematic,
    /// The circuit written as a list of connections, for those who prefer it to the drawing.
    #[serde(default)]
    pub netlist: String,
}

impl Project {
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
    /// Reads a project. The text may start with a byte-order mark (files saved on Windows).
    pub fn from_json(text: &str) -> Result<Project, String> {
        let mut p: Project =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("el archivo no es un proyecto de JeraSim ({e})"))?;
        p.kmap.fix();
        p.circuit.prune();
        p.analog.prune();
        let n = p.fsm.states.len();
        p.fsm.transitions.retain(|t| t.from < n && t.to < n);
        p.fsm.initial = p.fsm.initial.min(n.saturating_sub(1));
        Ok(p)
    }
}

/// Bytes as text: UTF-8, UTF-16 (as some Windows programs save), or the one-byte encoding
/// older programs use; without `\r`.
pub fn decode_text(bytes: &[u8]) -> String {
    let wide = |b: &[u8], big: bool| -> String {
        let units: Vec<u16> =
            b.as_chunks::<2>().0.iter().map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&units)
    };
    let text = if bytes.starts_with(&[0xFF, 0xFE]) {
        wide(&bytes[2..], false)
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        wide(&bytes[2..], true)
    } else if bytes.len() >= 4 && bytes.iter().skip(1).step_by(2).take(64).all(|b| *b == 0) {
        // No mark, but every other byte is zero: plain text in UTF-16.
        wide(bytes, false)
    } else {
        match std::str::from_utf8(bytes) {
            Ok(s) => s.to_string(),
            Err(_) => bytes.iter().map(|&b| b as char).collect(),
        }
    };
    text.replace("\r\n", "\n")
}

/// The worked examples, by subject.
pub fn examples() -> Vec<(&'static str, Project)> {
    use circuit::{Circuit, Kind as P};
    use fsm::{Fsm, Kind, State, Transition};
    let st = |name: &str, output: &str, x: f32, y: f32| State { name: name.into(), output: output.into(), pos: [x, y] };
    let tr = |from: usize, to: usize, input: &str, output: &str| Transition { from, to, input: input.into(), output: output.into() };
    let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut out = Vec::new();

    let mealy = Fsm {
        kind: Kind::Mealy,
        inputs: names(&["X"]),
        outputs: names(&["Z"]),
        states: vec![st("S0", "", 120.0, 200.0), st("S1", "", 330.0, 90.0), st("S2", "", 540.0, 200.0)],
        transitions: vec![tr(0, 0, "0", "0"), tr(0, 1, "1", "0"), tr(1, 1, "1", "0"), tr(1, 2, "0", "0"), tr(2, 0, "0", "0"), tr(2, 1, "1", "1")],
        initial: 0,
    };
    out.push(("Máquinas de estados", Project { name: "Detector de 101 (Mealy)".into(), tool: Tool::Fsm, fsm: mealy, ..Default::default() }));

    let moore = Fsm {
        kind: Kind::Moore,
        inputs: names(&["X"]),
        outputs: names(&["Z"]),
        states: vec![st("S0", "0", 110.0, 210.0), st("S1", "0", 300.0, 90.0), st("S2", "0", 490.0, 210.0), st("S3", "1", 300.0, 330.0)],
        transitions: vec![
            tr(0, 0, "0", ""),
            tr(0, 1, "1", ""),
            tr(1, 1, "1", ""),
            tr(1, 2, "0", ""),
            tr(2, 0, "0", ""),
            tr(2, 3, "1", ""),
            tr(3, 2, "0", ""),
            tr(3, 1, "1", ""),
        ],
        initial: 0,
    };
    out.push(("Máquinas de estados", Project { name: "Detector de 101 (Moore)".into(), tool: Tool::Fsm, fsm: moore, ..Default::default() }));

    let counter = Fsm {
        kind: Kind::Moore,
        inputs: names(&["U"]),
        outputs: names(&["Y1", "Y0"]),
        states: vec![st("C0", "00", 150.0, 110.0), st("C1", "01", 430.0, 110.0), st("C2", "10", 430.0, 320.0), st("C3", "11", 150.0, 320.0)],
        transitions: (0..4).flat_map(|s| [tr(s, (s + 1) % 4, "1", ""), tr(s, (s + 3) % 4, "0", "")]).collect(),
        initial: 0,
    };
    out.push(("Máquinas de estados", Project { name: "Contador módulo 4 arriba/abajo".into(), tool: Tool::Fsm, fsm: counter, ..Default::default() }));

    let mut c = Circuit::default();
    let (a, b) = (c.add(P::Switch, [40.0, 60.0], "A"), c.add(P::Switch, [40.0, 180.0], "B"));
    let (x, n) = (c.add(P::Xor(2), [240.0, 70.0], ""), c.add(P::And(2), [240.0, 190.0], ""));
    let (s, co) = (c.add(P::Led, [440.0, 82.0], "S"), c.add(P::Led, [440.0, 202.0], "C"));
    for (from, to) in [((a, 0), (x, 0)), ((b, 0), (x, 1)), ((a, 0), (n, 0)), ((b, 0), (n, 1)), ((x, 0), (s, 0)), ((n, 0), (co, 0))] {
        c.connect(from, to);
    }
    out.push(("Circuitos combinacionales", Project { name: "Semisumador".into(), tool: Tool::Circuit, circuit: c, ..Default::default() }));

    let mut c = Circuit::default();
    let (a1, a0) = (c.add(P::Switch, [40.0, 60.0], "A1"), c.add(P::Switch, [40.0, 150.0], "A0"));
    let rom = c.add(P::Rom { addr: 2, data: 4 }, [230.0, 60.0], "x²");
    if let Some(r) = c.comp_mut(rom) {
        r.mem = vec![0, 1, 4, 9];
    }
    let seg = c.add(P::Seg7, [460.0, 50.0], "");
    c.connect((a1, 0), (rom, 0));
    c.connect((a0, 0), (rom, 1));
    for pin in 0..4 {
        c.connect((rom, pin), (seg, pin));
    }
    out.push(("Memorias", Project { name: "ROM con la tabla de cuadrados".into(), tool: Tool::Circuit, circuit: c, ..Default::default() }));

    let mut c = Circuit::default();
    let clk = c.add(P::Clock, [40.0, 200.0], "CLK");
    let one = c.add(P::One, [40.0, 60.0], "");
    let (f0, f1) = (c.add(P::FfT, [220.0, 60.0], "Q0"), c.add(P::FfT, [440.0, 60.0], "Q1"));
    let (l0, l1) = (c.add(P::Led, [640.0, 190.0], "Q0"), c.add(P::Led, [640.0, 70.0], "Q1"));
    for (from, to) in [((one, 0), (f0, 0)), ((clk, 0), (f0, 1)), ((clk, 0), (f1, 1)), ((f0, 0), (f1, 0)), ((f0, 0), (l0, 0)), ((f1, 0), (l1, 0))] {
        c.connect(from, to);
    }
    out.push((
        "Circuitos secuenciales",
        Project { name: "Contador síncrono de 2 bits (biestables T)".into(), tool: Tool::Circuit, circuit: c, ..Default::default() },
    ));

    let mut k = KmapDoc::new(4);
    for m in [0, 2, 3, 5, 6, 7, 8, 9] {
        k.cells[m] = logic::Val::One;
    }
    k.cells[10..16].fill(logic::Val::X);
    out.push((
        "Karnaugh",
        Project { name: "Segmento «a» del display BCD (con indiferencias)".into(), tool: Tool::Kmap, kmap: k, ..Default::default() },
    ));
    for (name, analog) in schematic::examples() {
        out.push(("Analógica", Project { name: name.into(), tool: Tool::Analog, analog, ..Default::default() }));
    }
    out
}
