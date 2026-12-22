//! JeraSim's engine: everything that is not drawing. Boolean minimisation and Karnaugh maps
//! (`logic`), Moore and Mealy machines down to their circuit (`fsm`) and the simulation of logic
//! circuits with memories (`circuit`). A project file (`.jsim`) holds one of each.

pub mod analog;
pub mod asc;
pub mod circuit;
pub mod exercise;
pub mod fsm;
pub mod ladder;
pub mod library;
pub mod logic;
pub mod pic;
pub mod schematic;
pub mod spice;
pub mod userlib;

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
    Ladder,
    Pic,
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
    /// Circuits kept to be used as parts of others.
    #[serde(default)]
    pub blocks: Vec<circuit::Block>,
    #[serde(default)]
    pub analog: schematic::Schematic,
    #[serde(default)]
    pub ladder: ladder::Ladder,
    #[serde(default)]
    pub pic: pic::Pic,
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
    // More of digital electronics, topic by topic.
    let mut c = Circuit::default();
    let (a, b, ci) = (c.add(P::Switch, [40.0, 40.0], "A"), c.add(P::Switch, [40.0, 130.0], "B"), c.add(P::Switch, [40.0, 240.0], "Cin"));
    let (x1, x2) = (c.add(P::Xor(2), [200.0, 60.0], ""), c.add(P::Xor(2), [380.0, 80.0], ""));
    let (a1, a2, o) = (c.add(P::And(2), [380.0, 180.0], ""), c.add(P::And(2), [200.0, 260.0], ""), c.add(P::Or(2), [540.0, 220.0], ""));
    let (s, co) = (c.add(P::Led, [680.0, 80.0], "S"), c.add(P::Led, [680.0, 220.0], "Cout"));
    for (from, to) in [
        ((a, 0), (x1, 0)),
        ((b, 0), (x1, 1)),
        ((x1, 0), (x2, 0)),
        ((ci, 0), (x2, 1)),
        ((x1, 0), (a1, 0)),
        ((ci, 0), (a1, 1)),
        ((a, 0), (a2, 0)),
        ((b, 0), (a2, 1)),
        ((a1, 0), (o, 0)),
        ((a2, 0), (o, 1)),
        ((x2, 0), (s, 0)),
        ((o, 0), (co, 0)),
    ] {
        c.connect(from, to);
    }
    out.push(("Circuitos combinacionales", Project { name: "Sumador completo".into(), tool: Tool::Circuit, circuit: c, ..Default::default() }));

    let mut c = Circuit::default();
    let mux = c.add(P::Mux(2), [260.0, 60.0], "");
    for (pin, name) in ["D0", "D1", "D2", "D3", "S1", "S0"].iter().enumerate() {
        let sw = c.add(P::Switch, [40.0 + if pin >= 4 { 80.0 } else { 0.0 }, 20.0 + 60.0 * pin as f32], name);
        c.connect((sw, 0), (mux, pin as u8));
    }
    let y = c.add(P::Led, [440.0, 110.0], "Y");
    c.connect((mux, 0), (y, 0));
    out.push(("Circuitos combinacionales", Project { name: "Multiplexor de 4 a 1".into(), tool: Tool::Circuit, circuit: c, ..Default::default() }));

    let mut c = Circuit::default();
    let (d, clk) = (c.add(P::Switch, [40.0, 60.0], "D"), c.add(P::Clock, [40.0, 220.0], "CLK"));
    let mut from = (d, 0);
    for k in 0..3 {
        let ff = c.add(P::FfD, [200.0 + 170.0 * k as f32, 50.0], &format!("Q{k}"));
        let led = c.add(P::Led, [280.0 + 170.0 * k as f32, 200.0], &format!("Q{k}"));
        c.connect(from, (ff, 0));
        c.connect((clk, 0), (ff, 1));
        c.connect((ff, 0), (led, 0));
        from = (ff, 0);
    }
    out.push((
        "Circuitos secuenciales",
        Project { name: "Registro de desplazamiento de 3 bits".into(), tool: Tool::Circuit, circuit: c, ..Default::default() },
    ));

    let mut c = Circuit::default();
    let ram = c.add(P::Ram { addr: 2, data: 4 }, [260.0, 40.0], "");
    for (pin, name) in ["A1", "A0", "DI3", "DI2", "DI1", "DI0", "WE", "CLK"].iter().enumerate() {
        let sw = c.add(P::Switch, [40.0 + if pin % 2 == 1 { 90.0 } else { 0.0 }, 10.0 + 50.0 * pin as f32], name);
        c.connect((sw, 0), (ram, pin as u8));
    }
    let seg = c.add(P::Seg7, [480.0, 60.0], "");
    for pin in 0..4 {
        c.connect((ram, pin), (seg, pin));
    }
    out.push(("Memorias", Project { name: "RAM: escribir y leer".into(), tool: Tool::Circuit, circuit: c, ..Default::default() }));

    // Buses: an accumulator (register + adder), with the number to add set by hand.
    let mut c = Circuit::default();
    let n = c.add(P::Number(4), [40.0, 60.0], "N");
    let clk = c.add(P::Clock, [40.0, 240.0], "CLK");
    let add = c.add(P::AddBus(4), [200.0, 50.0], "");
    let reg = c.add(P::RegBus(4), [380.0, 50.0], "");
    let hex = c.add(P::Hex(4), [560.0, 60.0], "ACC");
    let carry = c.add(P::Led, [380.0, 200.0], "Cout");
    if let Some(x) = c.comp_mut(n) {
        x.mem = vec![3];
    }
    for (from, to) in
        [((n, 0), (add, 0)), ((reg, 0), (add, 1)), ((add, 0), (reg, 0)), ((clk, 0), (reg, 1)), ((reg, 0), (hex, 0)), ((add, 1), (carry, 0))]
    {
        c.connect(from, to);
    }
    out.push((
        "Circuitos secuenciales",
        Project { name: "Acumulador de 4 bits (con buses)".into(), tool: Tool::Circuit, circuit: c, ..Default::default() },
    ));

    // A counter that loads, with a comparator that says when it reaches a number.
    let mut c = Circuit::default();
    let lim = c.add(P::Number(4), [40.0, 40.0], "LIM");
    let clk = c.add(P::Clock, [40.0, 280.0], "CLK");
    let ctr = c.add(P::CountBus(4), [220.0, 120.0], "");
    let cmp = c.add(P::Compare(4), [420.0, 40.0], "");
    let hex = c.add(P::Hex(4), [420.0, 200.0], "Q");
    let led = c.add(P::Led, [600.0, 50.0], "FIN");
    if let Some(x) = c.comp_mut(lim) {
        x.mem = vec![9];
    }
    // When the count equals the limit, the next clock clears it: a counter modulo LIM + 1.
    for (from, to) in
        [((clk, 0), (ctr, 5)), ((ctr, 0), (cmp, 0)), ((lim, 0), (cmp, 1)), ((ctr, 0), (hex, 0)), ((cmp, 1), (led, 0)), ((cmp, 1), (ctr, 4))]
    {
        c.connect(from, to);
    }
    out.push((
        "Circuitos secuenciales",
        Project { name: "Contador de módulo ajustable (comparador)".into(), tool: Tool::Circuit, circuit: c, ..Default::default() },
    ));

    // Instruments: a word generator plays a light that runs to and fro; the analyser draws it.
    let mut c = Circuit::default();
    let clk = c.add(P::Clock, [40.0, 60.0], "CLK");
    let gen_ = c.add(P::Words(4), [180.0, 40.0], "");
    let split = c.add(P::Split(4), [340.0, 30.0], "");
    let hex = c.add(P::Hex(4), [340.0, 160.0], "W");
    let al = c.add(P::Analyzer(8), [480.0, 20.0], "L");
    if let Some(x) = c.comp_mut(gen_) {
        x.mem[..6].copy_from_slice(&[1, 2, 4, 8, 4, 2]);
        x.period = 6;
    }
    c.add(P::Note, [180.0, 250.0], "Una luz que va y viene: 1, 2, 4, 8, 4, 2");
    c.connect((clk, 0), (gen_, 0));
    c.connect((gen_, 0), (split, 0));
    c.connect((gen_, 0), (hex, 0));
    for k in 0..4 {
        c.connect((split, k), (al, k));
    }
    out.push((
        "Circuitos secuenciales",
        Project { name: "Generador de palabras y analizador lógico".into(), tool: Tool::Circuit, circuit: c, ..Default::default() },
    ));

    // A circuit as a part: two full adders make a 2-bit adder.
    let full = out.iter().find(|e| e.1.name == "Sumador completo").map(|e| e.1.circuit.clone()).unwrap_or_default();
    let block = circuit::Block { name: "Sumador completo".into(), circuit: full };
    let mut c = Circuit::default();
    let sw: Vec<u32> = ["A1", "A0", "B1", "B0"].iter().enumerate().map(|(k, name)| c.add(P::Switch, [40.0, 30.0 + 80.0 * k as f32], name)).collect();
    let (low, high) = (c.add_block(&block, [260.0, 200.0]), c.add_block(&block, [460.0, 60.0]));
    let leds: Vec<u32> = ["S2", "S1", "S0"].iter().enumerate().map(|(k, name)| c.add(P::Led, [660.0, 50.0 + 90.0 * k as f32], name)).collect();
    // Block pins go by name: inputs A, B, Cin; outputs Cout, S.
    for (from, to) in [
        ((sw[1], 0), (low, 0)),
        ((sw[3], 0), (low, 1)),
        ((sw[0], 0), (high, 0)),
        ((sw[2], 0), (high, 1)),
        ((low, 0), (high, 2)),
        ((high, 0), (leds[0], 0)),
        ((high, 1), (leds[1], 0)),
        ((low, 1), (leds[2], 0)),
    ] {
        c.connect(from, to);
    }
    out.push((
        "Circuitos combinacionales",
        Project { name: "Sumador de 2 bits hecho con bloques".into(), tool: Tool::Circuit, circuit: c, blocks: vec![block], ..Default::default() },
    ));

    let mut k = KmapDoc::new(3);
    for m in [3, 5, 6, 7] {
        k.cells[m] = logic::Val::One;
    }
    out.push(("Karnaugh", Project { name: "Función mayoría de tres entradas".into(), tool: Tool::Kmap, kmap: k, ..Default::default() }));

    for (name, analog) in schematic::examples() {
        out.push(("Analógica", Project { name: name.into(), tool: Tool::Analog, analog, ..Default::default() }));
    }
    // A digital block on the analog sheet: two T flip-flops divide a clock by four, and an RC
    // rounds the edges of what comes out.
    {
        use schematic::PartKind as K;
        let mut div = Circuit::default();
        let (one, clk) = (div.add(P::One, [40.0, 40.0], ""), div.add(P::Switch, [40.0, 140.0], "CLK"));
        let (t1, t2, q) = (div.add(P::FfT, [200.0, 60.0], ""), div.add(P::FfT, [380.0, 60.0], ""), div.add(P::Led, [560.0, 70.0], "Q"));
        for (from, to) in [((one, 0), (t1, 0)), ((clk, 0), (t1, 1)), ((one, 0), (t2, 0)), ((t1, 0), (t2, 1)), ((t2, 0), (q, 0))] {
            div.connect(from, to);
        }
        let block = circuit::Block { name: "Divisor por 4".into(), circuit: div.clone() };
        let mut s = schematic::Schematic::default();
        let v = s.add(K::Vpulse, [40.0, 110.0]);
        let x = s.add_block(&block, [160.0, 60.0]);
        let (r, c, g) = (s.add(K::Resistor, [320.0, 70.0]), s.add(K::Capacitor, [430.0, 130.0]), s.add(K::Ground, [240.0, 250.0]));
        let (p1, p2, p3) = (s.add(K::Probe, [100.0, 30.0]), s.add(K::Probe, [300.0, 30.0]), s.add(K::Probe, [500.0, 70.0]));
        for (id, label) in [(p1, "reloj"), (p2, "q"), (p3, "filtrada")] {
            if let Some(p) = s.part_mut(id) {
                p.label = label.into();
            }
        }
        if let Some(p) = s.part_mut(v) {
            p.params = ["0", "5", "1m", "0.5m", "1u"].iter().map(|t| t.to_string()).collect();
        }
        if let Some(p) = s.part_mut(c) {
            p.rot = 1;
            p.params = vec!["220n".into()];
        }
        for (a, b) in [
            ((v, 0), (x, 0)),
            ((x, 1), (r, 0)),
            ((r, 1), (c, 0)),
            ((v, 1), (g, 0)),
            ((c, 1), (g, 0)),
            ((v, 0), (p1, 0)),
            ((x, 1), (p2, 0)),
            ((c, 0), (p3, 0)),
        ] {
            s.connect(a, b);
        }
        s.analysis.kind = schematic::AnKind::Tran;
        s.analysis.stop = "16m".into();
        out.push((
            "Analógica",
            Project {
                name: "Bloque digital en la hoja analógica: divisor por 4".into(),
                tool: Tool::Analog,
                analog: s,
                circuit: div,
                blocks: vec![block],
                ..Default::default()
            },
        ));
    }
    // Grouped by the subject whose guide each one follows.
    for e in &mut out {
        if let Some(g) = guide(&e.1.name) {
            e.0 = g.subject;
        }
    }
    // Automatización industrial: escalera (diagrama de contactos) y GRAFCET.
    use ladder::{Grafcet, Ladder, Mode, Out, Rung, Step, Trans};
    let rung = |cond: &str, out: Out| Rung { cond: cond.into(), out };
    let step = |id: u32, initial: bool, actions: &[&str], x: f32, y: f32| Step { id, initial, actions: names(actions), pos: [x, y] };
    let trans = |up: &[u32], down: &[u32], cond: &str, delay: u32| Trans { up: up.to_vec(), down: down.to_vec(), cond: cond.into(), delay };

    out.push((
        "Automatización industrial",
        Project {
            name: "Arranque directo con enclavamiento".into(),
            tool: Tool::Ladder,
            ladder: Ladder {
                mode: Mode::Contacts,
                inputs: names(&["m", "p"]),
                rungs: vec![rung("(m+K1)·!p", Out::Coil("K1".into())), rung("K1", Out::Coil("M".into()))],
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    out.push((
        "Automatización industrial",
        Project {
            name: "Inversión de giro con enclavamiento".into(),
            tool: Tool::Ladder,
            ladder: Ladder {
                mode: Mode::Contacts,
                inputs: names(&["d", "i", "p"]),
                rungs: vec![rung("(d+K1)·!p·!K2", Out::Coil("K1".into())), rung("(i+K2)·!p·!K1", Out::Coil("K2".into()))],
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    out.push((
        "Automatización industrial",
        Project {
            name: "Arranque estrella-triángulo".into(),
            tool: Tool::Ladder,
            ladder: Ladder {
                mode: Mode::Contacts,
                inputs: names(&["m", "p"]),
                rungs: vec![
                    rung("(m+K1)·!p", Out::Coil("K1".into())),
                    rung("K1", Out::TimerOn { name: "T1".into(), ms: 3000 }),
                    rung("K1·!T1", Out::Coil("Y".into())),
                    rung("K1·T1", Out::Coil("D".into())),
                ],
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    out.push((
        "Automatización industrial",
        Project {
            name: "Cinta con contador de piezas".into(),
            tool: Tool::Ladder,
            ladder: Ladder {
                mode: Mode::Contacts,
                inputs: names(&["s", "r"]),
                rungs: vec![rung("s", Out::Counter { name: "C1".into(), preset: 5, reset: "r".into() }), rung("C1", Out::Coil("L".into()))],
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    out.push((
        "Automatización industrial",
        Project {
            name: "GRAFCET de marcha y paro".into(),
            tool: Tool::Ladder,
            ladder: Ladder {
                mode: Mode::Grafcet,
                inputs: names(&["m", "p"]),
                grafcet: Grafcet {
                    steps: vec![step(0, true, &[], 160.0, 60.0), step(1, false, &["M"], 160.0, 200.0)],
                    trans: vec![trans(&[0], &[1], "m", 0), trans(&[1], &[0], "p", 0)],
                },
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    out.push((
        "Automatización industrial",
        Project {
            name: "GRAFCET temporizado".into(),
            tool: Tool::Ladder,
            ladder: Ladder {
                mode: Mode::Grafcet,
                inputs: names(&["m"]),
                grafcet: Grafcet {
                    steps: vec![step(0, true, &[], 160.0, 60.0), step(1, false, &["M"], 160.0, 200.0)],
                    trans: vec![trans(&[0], &[1], "m", 0), trans(&[1], &[0], "", 3000)],
                },
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    out.push((
        "Automatización industrial",
        Project {
            name: "GRAFCET de un ciclo con dos finales de carrera".into(),
            tool: Tool::Ladder,
            ladder: Ladder {
                mode: Mode::Grafcet,
                inputs: names(&["m", "a", "b"]),
                grafcet: Grafcet {
                    steps: vec![step(0, true, &[], 160.0, 60.0), step(1, false, &["A"], 160.0, 200.0), step(2, false, &["B"], 160.0, 340.0)],
                    trans: vec![trans(&[0], &[1], "m", 0), trans(&[1], &[2], "a", 0), trans(&[2], &[0], "b", 0)],
                },
                ..Default::default()
            },
            ..Default::default()
        },
    ));

    // Sistemas basados en microprocesador: programas para el PIC16F84A en la placa virtual.
    let pic =
        |name: &str, source: &str| Project { name: name.into(), tool: Tool::Pic, pic: pic::Pic { source: source.into() }, ..Default::default() };
    out.push((
        "Sistemas basados en microprocesador",
        pic(
            "Parpadeo de un LED (PIC)",
            "        org 0\n        bsf   STATUS,RP0\n        clrf  TRISB        ; PORTB salidas\n        bcf   STATUS,RP0\nbucle   movlw 0x01\n        xorwf PORTB,F      ; conmuta RB0\n        call  retardo\n        goto  bucle\nretardo movlw 0xFF\n        movwf 0x20\nespera  decfsz 0x20,F\n        goto  espera\n        return\n",
        ),
    ));
    out.push((
        "Sistemas basados en microprocesador",
        pic(
            "Copiar PORTA a PORTB (PIC)",
            "        org 0\n        bsf   STATUS,RP0\n        clrf  TRISB        ; PORTB salidas\n        movlw 0x1F\n        movwf TRISA        ; PORTA entradas\n        bcf   STATUS,RP0\nbucle   movf  PORTA,W      ; lee los interruptores\n        movwf PORTB        ; y los saca por los LEDs\n        goto  bucle\n",
        ),
    ));
    out.push((
        "Sistemas basados en microprocesador",
        pic(
            "Contador binario en PORTB (PIC)",
            "        org 0\n        bsf   STATUS,RP0\n        clrf  TRISB\n        bcf   STATUS,RP0\n        clrf  PORTB\nbucle   incf  PORTB,F\n        call  retardo\n        goto  bucle\nretardo movlw 0x80\n        movwf 0x20\nd1      decfsz 0x20,F\n        goto  d1\n        return\n",
        ),
    ));
    out.push((
        "Sistemas basados en microprocesador",
        pic(
            "Contar con TMR0 (PIC)",
            "        org 0\n        bsf   STATUS,RP0\n        clrf  TRISB\n        movlw 0x07         ; TMR0 interno, prescaler 1:256\n        movwf OPTION_REG\n        bcf   STATUS,RP0\nbucle   movf  TMR0,W\n        movwf PORTB        ; muestra TMR0 en los LEDs\n        goto  bucle\n",
        ),
    ));

    let order = |subject: &str| GUIDES.iter().position(|g| g.1 == subject).unwrap_or(usize::MAX);
    out.sort_by_key(|e| (order(e.0), GUIDES.iter().position(|g| e.1.name.starts_with(g.0)).unwrap_or(usize::MAX)));
    out
}

/// Where an example comes from: the subject, the topic of its guide and the page to read.
pub struct Guide {
    pub subject: &'static str,
    pub topic: &'static str,
    pub url: String,
}

/// Where the web version of the app lives: a link to it with `?ejemplo=NAME` opens that example.
pub const WEB_APP: &str = "https://helionacon-ui.github.io/jerasim/";

/// The link that opens an example in the web version.
pub fn example_link(name: &str) -> String {
    let mut out = format!("{WEB_APP}?ejemplo=");
    for b in name.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// For each page of the guides that has examples: where it goes (repository/page) and the box
/// to paste at the end of that page, «Pruébalo en JeraSim», with a link to each example.
pub fn guide_boxes() -> Vec<(String, String)> {
    let names: Vec<String> = examples().into_iter().map(|(_, p)| p.name).collect();
    // One example may belong to several guides, so iterate the table, not the examples:
    // each row adds its matching examples to its page (the same example can land on more
    // than one subject's page).
    let mut pages: Vec<(String, String, Vec<String>)> = Vec::new();
    for g in GUIDES {
        let matched: Vec<&String> = names.iter().filter(|n| n.starts_with(g.0)).collect();
        if matched.is_empty() {
            continue;
        }
        let key = format!("{}/{}", g.2, g.3);
        let page = match pages.iter_mut().find(|x| x.0 == key) {
            Some(page) => page,
            None => {
                pages.push((key.clone(), g.4.to_string(), Vec::new()));
                pages.iter_mut().find(|x| x.0 == key).unwrap()
            }
        };
        for m in matched {
            if !page.2.contains(m) {
                page.2.push(m.clone());
            }
        }
    }
    pages.sort();
    pages
        .into_iter()
        .map(|(key, topic, names)| {
            let mut html = format!(
                "<!-- JeraSim: ejemplos de «{topic}». Pegar al final del tema. -->\n<aside class=\"jerasim\" style=\"margin:2em 0;padding:1em 1.2em;border:2px solid #1f4fd1;border-radius:10px\">\n  <h3 style=\"margin:0 0 .5em;color:#1f4fd1\">Pruébalo en JeraSim</h3>\n  <p style=\"margin:0 0 .5em\">Estos circuitos del tema se abren ya montados en el simulador (pide la contraseña de los Apuntes):</p>\n  <ul style=\"margin:0\">\n"
            );
            for name in names {
                let shown = name.replace('&', "&amp;").replace('<', "&lt;");
                html.push_str(&format!("    <li><a href=\"{}\">{shown}</a></li>\n", example_link(&name)));
            }
            html.push_str("  </ul>\n</aside>\n");
            (key, html)
        })
        .collect()
}

/// For each example (by the start of its name): subject, repository of its guide, page, topic.
const GUIDES: &[(&str, &str, &str, &str, &str)] = &[
    ("Divisor de tensión", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-02.html", "T2 Circuitos de corriente continua"),
    ("Multímetro: resistencia equivalente", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-02.html", "T2 Circuitos de corriente continua"),
    ("Divisor de corriente", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-02.html", "T2 Circuitos de corriente continua"),
    ("Equivalente Thévenin", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-03.html", "T3 Teoremas fundamentales en continua"),
    ("Método de nudos", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-03.html", "T3 Teoremas fundamentales en continua"),
    ("RLC serie", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-05.html", "T5 R, L y C en alterna"),
    ("Potencia en alterna", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-06.html", "T6 Potencia en corriente alterna"),
    ("Laboratorio: filtro RC", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-08.html", "T8 Régimen transitorio"),
    ("Trifásica", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-09.html", "T9 Sistemas trifásicos equilibrados"),
    ("Potencia trifásica", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-10.html", "T10 Potencia en sistemas trifásicos"),
    ("Filtro RC", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-08.html", "T8 Régimen transitorio"),
    ("Circuito RL", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-08.html", "T8 Régimen transitorio"),
    ("Curva característica del diodo", "Análisis de circuitos", "An-lisis-de-circuitos", "tema-12.html", "T12 Elementos no lineales"),
    ("Transformador: relación", "Electrotecnia", "Electrotecnia", "tema-02.html", "T2 Circuitos magnéticos y transformadores"),
    (
        "Rectificador de media onda",
        "Fundamentos de electrónica industrial",
        "Fundamentos-de-electr-nica-industrial",
        "tema-02.html",
        "T2 El diodo rectificador",
    ),
    (
        "Rectificador en puente",
        "Fundamentos de electrónica industrial",
        "Fundamentos-de-electr-nica-industrial",
        "tema-02.html",
        "T2 El diodo rectificador",
    ),
    (
        "Regulador con Zener",
        "Fundamentos de electrónica industrial",
        "Fundamentos-de-electr-nica-industrial",
        "tema-03.html",
        "T3 Otros diodos: zener, LED y fotodiodos",
    ),
    (
        "LED con resistencia",
        "Fundamentos de electrónica industrial",
        "Fundamentos-de-electr-nica-industrial",
        "tema-03.html",
        "T3 Otros diodos: zener, LED y fotodiodos",
    ),
    (
        "Transistor en conmutación",
        "Fundamentos de electrónica industrial",
        "Fundamentos-de-electr-nica-industrial",
        "tema-04.html",
        "T4 El transistor: BJT y MOSFET",
    ),
    (
        "MOSFET como interruptor",
        "Fundamentos de electrónica industrial",
        "Fundamentos-de-electr-nica-industrial",
        "tema-04.html",
        "T4 El transistor: BJT y MOSFET",
    ),
    (
        "Amplificador inversor con operacional",
        "Fundamentos de electrónica industrial",
        "Fundamentos-de-electr-nica-industrial",
        "tema-05.html",
        "T5 Amplificadores operacionales",
    ),
    ("Amplificador no inversor", "Electrónica analógica", "Electr-nica-Anal-gica", "tema-02.html", "T2 El amplificador operacional ideal"),
    ("Sumador inversor", "Electrónica analógica", "Electr-nica-Anal-gica", "tema-03.html", "T3 Aplicaciones lineales del operacional"),
    ("Integrador", "Electrónica analógica", "Electr-nica-Anal-gica", "tema-03.html", "T3 Aplicaciones lineales del operacional"),
    ("Comparador con histéresis", "Electrónica analógica", "Electr-nica-Anal-gica", "tema-04.html", "T4 Aplicaciones no lineales"),
    ("Operacional real", "Electrónica analógica", "Electr-nica-Anal-gica", "tema-05.html", "T5 El amplificador operacional real"),
    ("Temporizador 555", "Electrónica analógica", "Electr-nica-Anal-gica", "tema-11.html", "T11 Circuitos osciladores"),
    ("Oscilador con inversor", "Electrónica analógica", "Electr-nica-Anal-gica", "tema-11.html", "T11 Circuitos osciladores"),
    ("Analizador de Bode", "Electrónica analógica", "Electr-nica-Anal-gica", "tema-06.html", "T6 Diagramas de Bode y filtros"),
    ("Filtro activo paso bajo", "Electrónica analógica", "Electr-nica-Anal-gica", "tema-06.html", "T6 Diagramas de Bode y filtros"),
    (
        "Amplificador en emisor común",
        "Electrónica analógica",
        "Electr-nica-Anal-gica",
        "tema-09.html",
        "T9 Modelo en pequeña señal del BJT y del FET",
    ),
    ("Etapa de salida en clase B", "Electrónica analógica", "Electr-nica-Anal-gica", "tema-12.html", "T12 Amplificadores de potencia"),
    (
        "Transformador, rectificador y filtro",
        "Diseño y simulación electrónica",
        "Dise-o-y-simulaci-n-electr-nica",
        "tema-02.html",
        "T2 Fuentes de alimentación lineales",
    ),
    ("Segmento", "Electrónica digital", "Electr-nica-digital", "tema-0-3.html", "T3 Álgebra de Boole y mapas de Karnaugh"),
    ("Función mayoría", "Electrónica digital", "Electr-nica-digital", "tema-0-3.html", "T3 Álgebra de Boole y mapas de Karnaugh"),
    ("Semisumador", "Electrónica digital", "Electr-nica-digital", "tema-4-5.html", "T5 Funciones de la lógica combinacional"),
    ("Sumador completo", "Electrónica digital", "Electr-nica-digital", "tema-4-5.html", "T5 Funciones de la lógica combinacional"),
    ("Multiplexor de 4 a 1", "Electrónica digital", "Electr-nica-digital", "tema-4-5.html", "T5 Funciones de la lógica combinacional"),
    ("Sumador de 2 bits hecho con bloques", "Electrónica digital", "Electr-nica-digital", "tema-4-5.html", "T5 Funciones de la lógica combinacional"),
    ("Generador de palabras", "Electrónica digital", "Electr-nica-digital", "tema-6-9.html", "T7 Memorias"),
    ("ROM con la tabla", "Electrónica digital", "Electr-nica-digital", "tema-6-9.html", "T7 Memorias"),
    ("RAM: escribir y leer", "Electrónica digital", "Electr-nica-digital", "tema-6-9.html", "T7 Memorias"),
    ("Contador síncrono", "Electrónica digital", "Electr-nica-digital", "tema-6-9.html", "T8 Contadores"),
    ("Registro de desplazamiento", "Electrónica digital", "Electr-nica-digital", "tema-6-9.html", "T9 Registros de desplazamiento"),
    ("Acumulador de 4 bits", "Electrónica digital", "Electr-nica-digital", "tema-6-9.html", "T9 Registros de desplazamiento"),
    ("Contador de módulo ajustable", "Electrónica digital", "Electr-nica-digital", "tema-6-9.html", "T8 Contadores"),
    ("Bloque digital en la hoja analógica", "Electrónica digital", "Electr-nica-digital", "tema-6-9.html", "T8 Contadores"),
    ("Divisor de frecuencia con biestable D", "Electrónica digital", "Electr-nica-digital", "tema-6-9.html", "T8 Contadores"),
    ("Contador con conversor R-2R", "Electrónica digital", "Electr-nica-digital", "tema-6-9.html", "T8 Contadores"),
    ("Detector de 101 (Mealy)", "Electrónica digital", "Electr-nica-digital", "tema-10-11.html", "T10 Circuitos secuenciales síncronos"),
    ("Detector de 101 (Moore)", "Electrónica digital", "Electr-nica-digital", "tema-10-11.html", "T10 Circuitos secuenciales síncronos"),
    ("Contador módulo 4", "Electrónica digital", "Electr-nica-digital", "tema-10-11.html", "T10 Circuitos secuenciales síncronos"),
    ("Sistema de segundo orden", "Regulación automática", "Regulaci-n-autom-tica", "tema-05.html", "T5 Análisis temporal: primer y segundo orden"),
    ("Red de adelanto de fase", "Regulación automática", "Regulaci-n-autom-tica", "tema-09.html", "T9 Compensadores de adelanto y atraso"),
    ("Cuantización", "Control por computador", "Control-por-computador-GIEIA", "tema-3.html", "T3 Muestreo y Fourier"),
    // Un mismo ejemplo también se enlaza desde otras asignaturas donde encaja: el simulador
    // abre cualquier ejemplo por su nombre, así que estas filas reutilizan los de arriba.
    ("Sistema de segundo orden", "Ingeniería de control", "Ingenieria-de-control", "tema-1.html", "T1 Sistemas controlados"),
    ("Red de adelanto de fase", "Ingeniería de control", "Ingenieria-de-control", "tema-4.html", "T4 Estructuras de control"),
    (
        "Sistema de segundo orden",
        "Modelado y Simulación de Sistemas",
        "Modelado-y-Simulaci-n-de-Sistemas",
        "tema-1-2.html",
        "T1–T2 De la física a la función de transferencia",
    ),
    ("Divisor de tensión", "Física II", "F-sica-II", "tema-04.html", "T4 Corriente continua y circuitos"),
    ("Divisor de corriente", "Física II", "F-sica-II", "tema-04.html", "T4 Corriente continua y circuitos"),
    ("Equivalente Thévenin", "Física II", "F-sica-II", "tema-04.html", "T4 Corriente continua y circuitos"),
    ("Método de nudos", "Física II", "F-sica-II", "tema-04.html", "T4 Corriente continua y circuitos"),
    ("Filtro RC", "Física II", "F-sica-II", "tema-04.html", "T4 Corriente continua y circuitos"),
    ("Circuito RL", "Física II", "F-sica-II", "tema-04.html", "T4 Corriente continua y circuitos"),
    ("RLC serie", "Física II", "F-sica-II", "tema-08.html", "T8 Corriente alterna"),
    ("Potencia en alterna", "Física II", "F-sica-II", "tema-08.html", "T8 Corriente alterna"),
    ("Trifásica", "Electrotecnia", "Electrotecnia", "tema-05.html", "T5 Máquinas de alterna y vectores espaciales"),
    ("Potencia trifásica", "Electrotecnia", "Electrotecnia", "tema-05.html", "T5 Máquinas de alterna y vectores espaciales"),
    (
        "Rectificador de media onda",
        "Diseño y simulación electrónica",
        "Dise-o-y-simulaci-n-electr-nica",
        "tema-02.html",
        "T2 Fuentes de alimentación lineales",
    ),
    (
        "Rectificador en puente",
        "Diseño y simulación electrónica",
        "Dise-o-y-simulaci-n-electr-nica",
        "tema-02.html",
        "T2 Fuentes de alimentación lineales",
    ),
    (
        "Regulador con Zener",
        "Diseño y simulación electrónica",
        "Dise-o-y-simulaci-n-electr-nica",
        "tema-03.html",
        "T3 Reguladores: zener, lineales y LDO",
    ),
    ("Filtro activo paso bajo", "Diseño y simulación electrónica", "Dise-o-y-simulaci-n-electr-nica", "tema-08.html", "T8 Filtros pasivos y activos"),
    ("Analizador de Bode", "Diseño y simulación electrónica", "Dise-o-y-simulaci-n-electr-nica", "tema-08.html", "T8 Filtros pasivos y activos"),
    ("Filtro RC", "Diseño y simulación electrónica", "Dise-o-y-simulaci-n-electr-nica", "tema-08.html", "T8 Filtros pasivos y activos"),
    (
        "Segmento",
        "Sistemas basados en microprocesador",
        "Sistemas-basados-en-microprocesador",
        "tema-07.html",
        "T7 Periféricos: displays, teclados y actuadores",
    ),
    (
        "LED con resistencia",
        "Sistemas basados en microprocesador",
        "Sistemas-basados-en-microprocesador",
        "tema-07.html",
        "T7 Periféricos: displays, teclados y actuadores",
    ),
    (
        "Divisor de frecuencia con biestable D",
        "Sistemas basados en microprocesador",
        "Sistemas-basados-en-microprocesador",
        "tema-05.html",
        "T5 El temporizador TMR0 y el divisor de frecuencias",
    ),
    (
        "Contador de módulo ajustable",
        "Sistemas basados en microprocesador",
        "Sistemas-basados-en-microprocesador",
        "tema-05.html",
        "T5 El temporizador TMR0 y el divisor de frecuencias",
    ),
    // Automatización industrial: escalera y GRAFCET.
    (
        "Arranque directo con enclavamiento",
        "Automatización industrial",
        "Automatizaci-n-industrial",
        "tema-04.html",
        "T4 Circuito de mando y circuito de potencia",
    ),
    (
        "Arranque directo con enclavamiento",
        "Automatización industrial",
        "Automatizaci-n-industrial",
        "tema-09.html",
        "T9 Del GRAFCET al diagrama de contactos",
    ),
    (
        "Inversión de giro con enclavamiento",
        "Automatización industrial",
        "Automatizaci-n-industrial",
        "tema-05.html",
        "T5 Arranque de motores e inversión de giro",
    ),
    (
        "Arranque estrella-triángulo",
        "Automatización industrial",
        "Automatizaci-n-industrial",
        "tema-05.html",
        "T5 Arranque de motores e inversión de giro",
    ),
    (
        "Cinta con contador de piezas",
        "Automatización industrial",
        "Automatizaci-n-industrial",
        "tema-07.html",
        "T7 Estructuras: alternativas, paralelas, contadores y saltos",
    ),
    (
        "GRAFCET de marcha y paro",
        "Automatización industrial",
        "Automatizaci-n-industrial",
        "tema-06.html",
        "T6 GRAFCET: etapas, transiciones y receptividades",
    ),
    (
        "GRAFCET temporizado",
        "Automatización industrial",
        "Automatizaci-n-industrial",
        "tema-06.html",
        "T6 GRAFCET: etapas, transiciones y receptividades",
    ),
    (
        "GRAFCET de un ciclo con dos finales de carrera",
        "Automatización industrial",
        "Automatizaci-n-industrial",
        "tema-07.html",
        "T7 Estructuras: alternativas, paralelas, contadores y saltos",
    ),
    // Programas PIC (placa virtual).
    (
        "Parpadeo de un LED (PIC)",
        "Sistemas basados en microprocesador",
        "Sistemas-basados-en-microprocesador",
        "tema-06.html",
        "T6 Puertas de entrada y salida",
    ),
    (
        "Copiar PORTA a PORTB (PIC)",
        "Sistemas basados en microprocesador",
        "Sistemas-basados-en-microprocesador",
        "tema-06.html",
        "T6 Puertas de entrada y salida",
    ),
    (
        "Contador binario en PORTB (PIC)",
        "Sistemas basados en microprocesador",
        "Sistemas-basados-en-microprocesador",
        "tema-06.html",
        "T6 Puertas de entrada y salida",
    ),
    (
        "Contar con TMR0 (PIC)",
        "Sistemas basados en microprocesador",
        "Sistemas-basados-en-microprocesador",
        "tema-05.html",
        "T5 El temporizador TMR0 y el divisor de frecuencias",
    ),
];

/// The guide an example follows, by its name.
pub fn guide(name: &str) -> Option<Guide> {
    GUIDES.iter().find(|g| name.starts_with(g.0)).map(|g| Guide {
        subject: g.1,
        topic: g.4,
        url: format!("https://helionacon-ui.github.io/{}/{}", g.2, g.3),
    })
}
