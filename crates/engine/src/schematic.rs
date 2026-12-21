//! The analog schematic as the user draws it (parts with pins, wires from pin to pin), the
//! analysis asked for, and the way from there to a netlist and to results ready to show.

use crate::analog::{Elem, Logic, Netlist, Wave, format_value, parse_value};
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
    /// Names a node: every label with the same name is the same node, with no wire between.
    Label,
    /// Marks a node to measure and plot its voltage.
    Probe,
    /// Measures and plots the voltage between two nodes.
    ProbeDiff,
    /// Measures and plots the current through it.
    Ammeter,
    /// Function generator: a source that gives a sine, a square or a triangle.
    Generator,
    /// Multimeter: voltage, current or resistance between its two leads, as one number.
    Multimeter,
    /// Oscilloscope with two channels, each against ground.
    Scope,
    /// Bode analyser: the gain and phase from its input lead to its output lead.
    BodeMeter,
    /// Wattmeter: the power that goes through, from a voltage and a current.
    Wattmeter,
    /// Sources driven by the current that goes through their two sensing pins.
    Cccs,
    Ccvs,
    /// A three-phase supply in star: phases R, S and T, each 120° after the one before, and
    /// the neutral.
    Vthree,
    /// Digital parts that live among the analog ones: they read voltages as 0 or 1.
    GateNot,
    GateAnd,
    GateOr,
    GateNand,
    GateNor,
    GateXor,
    Schmitt,
    FlipD,
    Counter4,
    Timer555,
    FlipJk,
    Comparator,
    Adc4,
    Dac4,
    /// A note on the sheet: its name is the text. It has no pins.
    Text,
    /// A digital circuit (a block of the project) as one part, with this many inputs and outputs.
    Block {
        ins: u8,
        outs: u8,
    },
    /// A part of the user's library: a subcircuit written as text, with this many pins.
    Custom {
        pins: u8,
    },
}

/// A pin of a part: where it is on the part (in sheet units, before turning it) and the way a
/// wire leaves it (0 right, 1 left, 2 down, 3 up).
pub struct Pin {
    pub name: &'static str,
    pub at: [f32; 2],
    pub dir: u8,
}

impl PartKind {
    pub const ALL: [(&'static str, &'static [PartKind]); 8] = [
        (
            "Básicos",
            &[
                PartKind::Ground,
                PartKind::Label,
                PartKind::Text,
                PartKind::Resistor,
                PartKind::Capacitor,
                PartKind::Inductor,
                PartKind::Pot,
                PartKind::Switch,
                PartKind::Transformer,
            ],
        ),
        ("Fuentes", &[PartKind::Vdc, PartKind::Vsine, PartKind::Vthree, PartKind::Vpulse, PartKind::Vtri, PartKind::Idc]),
        ("Fuentes controladas", &[PartKind::Vcvs, PartKind::Vccs, PartKind::Cccs, PartKind::Ccvs]),
        ("Diodos", &[PartKind::Diode, PartKind::Zener, PartKind::Led]),
        ("Transistores y amplificadores", &[PartKind::Npn, PartKind::Pnp, PartKind::Nmos, PartKind::Pmos, PartKind::OpAmp]),
        ("Medida", &[PartKind::Probe, PartKind::ProbeDiff, PartKind::Ammeter]),
        ("Instrumentos", &[PartKind::Generator, PartKind::Multimeter, PartKind::Scope, PartKind::BodeMeter, PartKind::Wattmeter]),
        (
            "Digital (mixto)",
            &[
                PartKind::GateNot,
                PartKind::GateAnd,
                PartKind::GateOr,
                PartKind::GateNand,
                PartKind::GateNor,
                PartKind::GateXor,
                PartKind::Schmitt,
                PartKind::FlipD,
                PartKind::FlipJk,
                PartKind::Counter4,
                PartKind::Comparator,
                PartKind::Adc4,
                PartKind::Dac4,
                PartKind::Timer555,
            ],
        ),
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
            PartKind::Label => "Etiqueta de nudo",
            PartKind::Probe => "Sonda de tensión",
            PartKind::ProbeDiff => "Sonda diferencial (entre dos puntos)",
            PartKind::Ammeter => "Amperímetro",
            PartKind::Generator => "Generador de funciones",
            PartKind::Multimeter => "Multímetro",
            PartKind::Scope => "Osciloscopio",
            PartKind::BodeMeter => "Analizador de Bode",
            PartKind::Wattmeter => "Vatímetro",
            PartKind::Cccs => "Fuente de corriente controlada por corriente",
            PartKind::Ccvs => "Fuente de tensión controlada por corriente",
            PartKind::Vthree => "Fuente trifásica",
            PartKind::GateNot => "Puerta NOT",
            PartKind::GateAnd => "Puerta AND",
            PartKind::GateOr => "Puerta OR",
            PartKind::GateNand => "Puerta NAND",
            PartKind::GateNor => "Puerta NOR",
            PartKind::GateXor => "Puerta XOR",
            PartKind::Schmitt => "Inversor con histéresis",
            PartKind::FlipD => "Biestable D",
            PartKind::Counter4 => "Contador de 4 bits",
            PartKind::Timer555 => "Temporizador 555",
            PartKind::FlipJk => "Biestable JK",
            PartKind::Comparator => "Comparador (salida digital)",
            PartKind::Adc4 => "Conversor A/D de 4 bits",
            PartKind::Dac4 => "Conversor D/A de 4 bits",
            PartKind::Text => "Texto",
            PartKind::Block { .. } => "Bloque digital",
            PartKind::Custom { .. } => "Elemento de mi biblioteca",
        }
    }

    /// The letter its names start with (R1, C2…).
    pub fn prefix(self) -> &'static str {
        match self {
            PartKind::Ground => "",
            PartKind::Resistor => "R",
            PartKind::Capacitor => "C",
            PartKind::Inductor => "L",
            PartKind::Vdc | PartKind::Vsine | PartKind::Vpulse | PartKind::Vtri | PartKind::Vthree => "V",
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
            PartKind::Label => "N",
            PartKind::Probe | PartKind::ProbeDiff => "S",
            PartKind::Ammeter => "A",
            PartKind::Generator => "GF",
            PartKind::Multimeter => "MM",
            PartKind::Scope => "OSC",
            PartKind::BodeMeter => "AB",
            PartKind::Wattmeter => "W",
            PartKind::Cccs => "F",
            PartKind::Text => "Texto ",
            PartKind::Block { .. } | PartKind::Custom { .. } => "X",
            PartKind::Ccvs => "H",
            _ => "U",
        }
    }

    /// Its parameters: name and value to start with.
    pub fn params(self) -> &'static [(&'static str, &'static str)] {
        match self {
            PartKind::Ground
            | PartKind::Label
            | PartKind::Probe
            | PartKind::ProbeDiff
            | PartKind::Ammeter
            | PartKind::BodeMeter
            | PartKind::Wattmeter => &[],
            PartKind::Generator => &[
                ("Forma (1 seno, 2 cuadrada, 3 triangular)", "1"),
                ("Amplitud (V)", "1"),
                ("Frecuencia (Hz)", "1k"),
                ("Continua (V)", "0"),
                ("Ciclo de trabajo (%)", "50"),
            ],
            PartKind::Timer555 => &[],
            PartKind::GateNot
            | PartKind::GateAnd
            | PartKind::GateOr
            | PartKind::GateNand
            | PartKind::GateNor
            | PartKind::GateXor
            | PartKind::Schmitt
            | PartKind::FlipD
            | PartKind::FlipJk
            | PartKind::Comparator
            | PartKind::Block { .. }
            | PartKind::Counter4 => &[("Tensión del 1 (V)", "5")],
            PartKind::Adc4 | PartKind::Dac4 => &[("Fondo de escala (V)", "5")],
            PartKind::Text | PartKind::Custom { .. } => &[],
            PartKind::Multimeter => &[("Modo (1 V continua, 2 V alterna, 3 A continua, 4 A alterna, 5 ohmios)", "1")],
            PartKind::Scope => &[
                ("Tiempo por división (s, 0 = automático)", "0"),
                ("V/div canal A (0 = automático)", "0"),
                ("V/div canal B (0 = automático)", "0"),
                ("Disparo (0 no, 1 subida, 2 bajada)", "1"),
                ("Nivel de disparo (V)", "0"),
                ("Modo XY (0 no, 1 sí)", "0"),
            ],
            PartKind::Resistor => &[("Resistencia (Ω)", "1k")],
            PartKind::Capacitor => &[("Capacidad (F)", "1u")],
            PartKind::Inductor => &[("Inductancia (H)", "10m")],
            PartKind::Vdc => &[("Tensión (V)", "5")],
            PartKind::Vsine => &[("Amplitud (V)", "1"), ("Frecuencia (Hz)", "1k"), ("Continua (V)", "0"), ("Fase (°)", "0")],
            PartKind::Vthree => &[("Tensión de fase eficaz (V)", "230"), ("Frecuencia (Hz)", "50")],
            PartKind::Vpulse => {
                &[("Nivel bajo (V)", "0"), ("Nivel alto (V)", "5"), ("Periodo (s)", "1m"), ("Ancho (s)", "0.5m"), ("Flancos (s)", "1u")]
            }
            PartKind::Idc => &[("Corriente (A)", "1m")],
            PartKind::Cccs => &[("Ganancia (A/A)", "10")],
            PartKind::Ccvs => &[("Transresistencia (V/A)", "1k")],
            PartKind::Diode => &[("Is (A)", "1e-14"), ("n", "1"), ("Ruptura (V)", "0"), ("Capacidad (F)", "0")],
            PartKind::Zener => &[("Is (A)", "1e-14"), ("n", "1"), ("Vz (V)", "5.1"), ("Capacidad (F)", "0")],
            PartKind::Led => &[("Is (A)", "1e-18"), ("n", "2"), ("Ruptura (V)", "0"), ("Capacidad (F)", "0")],
            PartKind::Npn | PartKind::Pnp => &[("Beta", "100"), ("Is (A)", "1e-14"), ("Beta inversa", "1"), ("Cbe (F)", "0"), ("Cbc (F)", "0")],
            PartKind::Vtri => &[("Amplitud (V)", "1"), ("Frecuencia (Hz)", "1k"), ("Continua (V)", "0")],
            PartKind::Switch => &[("Cerrado (1) o abierto (0)", "1")],
            PartKind::Pot => &[("Resistencia total (Ω)", "10k"), ("Cursor (%)", "50")],
            PartKind::Transformer => &[("L primario (H)", "100m"), ("L secundario (H)", "1m"), ("Acoplamiento", "0.999")],
            PartKind::Vcvs => &[("Ganancia (V/V)", "10")],
            PartKind::Vccs => &[("Transconductancia (A/V)", "1m")],
            PartKind::Nmos | PartKind::Pmos => &[("Kp (A/V²)", "2m"), ("Vt (V)", "1"), ("Lambda (1/V)", "0"), ("Cgs (F)", "0"), ("Cgd (F)", "0")],
            PartKind::OpAmp => &[
                ("Ganancia", "100k"),
                ("Saturación (V)", "13"),
                ("GBW (Hz, 0 = ideal)", "0"),
                ("Offset (V)", "0"),
                ("Corriente de polarización (A)", "0"),
                ("Slew rate (V/s, 0 = sin límite)", "0"),
            ],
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
            PartKind::Vthree => [60.0, 80.0],
            PartKind::Transformer => [60.0, 80.0],
            PartKind::Vcvs | PartKind::Vccs | PartKind::Cccs | PartKind::Ccvs => [80.0, 60.0],
            PartKind::Npn | PartKind::Pnp | PartKind::Nmos | PartKind::Pmos => [40.0, 60.0],
            PartKind::OpAmp => [80.0, 80.0],
            PartKind::Probe | PartKind::Label => [40.0, 20.0],
            PartKind::ProbeDiff => [40.0, 60.0],
            PartKind::Ammeter => [40.0, 40.0],
            PartKind::Generator | PartKind::Multimeter => [60.0, 60.0],
            PartKind::Scope | PartKind::BodeMeter | PartKind::Wattmeter => [80.0, 60.0],
            PartKind::GateNot | PartKind::Schmitt => [60.0, 20.0],
            PartKind::GateAnd | PartKind::GateOr | PartKind::GateNand | PartKind::GateNor | PartKind::GateXor => [60.0, 40.0],
            PartKind::FlipD | PartKind::Comparator => [60.0, 60.0],
            PartKind::FlipJk => [60.0, 80.0],
            PartKind::Adc4 | PartKind::Dac4 => [80.0, 130.0],
            PartKind::Text => [120.0, 20.0],
            PartKind::Block { ins, outs } => [100.0, (ins.max(outs).min(8) as f32 * 20.0 + 20.0).max(60.0)],
            PartKind::Custom { pins } => [100.0, (pins.min(16).div_ceil(2) as f32 * 20.0 + 20.0).max(60.0)],
            PartKind::Counter4 => [80.0, 130.0],
            PartKind::Timer555 => [100.0, 120.0],
        }
    }

    pub fn pins(self) -> Vec<Pin> {
        let p = |name, x, y, dir| Pin { name, at: [x, y], dir };
        match self {
            PartKind::Ground => vec![p("", 20.0, 0.0, 3)],
            PartKind::Resistor | PartKind::Capacitor | PartKind::Inductor | PartKind::Switch => vec![p("1", 0.0, 10.0, 1), p("2", 60.0, 10.0, 0)],
            PartKind::Diode | PartKind::Led | PartKind::Zener => vec![p("A", 0.0, 10.0, 1), p("K", 60.0, 10.0, 0)],
            PartKind::Vthree => vec![p("R", 60.0, 10.0, 0), p("S", 60.0, 30.0, 0), p("T", 60.0, 50.0, 0), p("N", 60.0, 70.0, 0)],
            PartKind::Pot => vec![p("1", 0.0, 10.0, 1), p("2", 60.0, 10.0, 0), p("cursor", 30.0, 40.0, 2)],
            PartKind::Transformer => vec![p("P1", 0.0, 10.0, 1), p("P2", 0.0, 70.0, 1), p("S1", 60.0, 10.0, 0), p("S2", 60.0, 70.0, 0)],
            PartKind::Vcvs | PartKind::Vccs | PartKind::Cccs | PartKind::Ccvs => {
                vec![p("c+", 0.0, 10.0, 1), p("c-", 0.0, 50.0, 1), p("+", 80.0, 10.0, 0), p("-", 80.0, 50.0, 0)]
            }
            PartKind::Vdc | PartKind::Vsine | PartKind::Vpulse | PartKind::Vtri | PartKind::Idc => vec![p("+", 20.0, 0.0, 3), p("-", 20.0, 60.0, 2)],
            PartKind::Npn | PartKind::Pnp => vec![p("C", 30.0, 0.0, 3), p("B", 0.0, 30.0, 1), p("E", 30.0, 60.0, 2)],
            PartKind::Nmos | PartKind::Pmos => vec![p("D", 30.0, 0.0, 3), p("G", 0.0, 30.0, 1), p("S", 30.0, 60.0, 2)],
            PartKind::OpAmp => vec![p("-", 0.0, 20.0, 1), p("+", 0.0, 60.0, 1), p("out", 80.0, 40.0, 0)],
            PartKind::Probe | PartKind::Label => vec![p("", 0.0, 10.0, 1)],
            PartKind::ProbeDiff => vec![p("+", 0.0, 10.0, 1), p("-", 0.0, 50.0, 1)],
            PartKind::Ammeter => vec![p("+", 0.0, 20.0, 1), p("-", 40.0, 20.0, 0)],
            PartKind::Generator => vec![p("+", 30.0, 0.0, 3), p("-", 30.0, 60.0, 2)],
            PartKind::Multimeter => vec![p("+", 10.0, 60.0, 2), p("-", 50.0, 60.0, 2)],
            PartKind::Scope => vec![p("A", 0.0, 20.0, 1), p("B", 0.0, 40.0, 1)],
            PartKind::BodeMeter => vec![p("ent", 0.0, 20.0, 1), p("sal", 0.0, 40.0, 1)],
            PartKind::GateNot | PartKind::Schmitt => vec![p("A", 0.0, 10.0, 1), p("Y", 60.0, 10.0, 0)],
            PartKind::GateAnd | PartKind::GateOr | PartKind::GateNand | PartKind::GateNor | PartKind::GateXor => {
                vec![p("A", 0.0, 10.0, 1), p("B", 0.0, 30.0, 1), p("Y", 60.0, 20.0, 0)]
            }
            PartKind::FlipD => vec![p("D", 0.0, 10.0, 1), p("CLK", 0.0, 50.0, 1), p("Q", 60.0, 10.0, 0), p("Q'", 60.0, 50.0, 0)],
            PartKind::FlipJk => {
                vec![p("J", 0.0, 10.0, 1), p("K", 0.0, 70.0, 1), p("CLK", 0.0, 40.0, 1), p("Q", 60.0, 10.0, 0), p("Q'", 60.0, 70.0, 0)]
            }
            PartKind::Comparator => vec![p("+", 0.0, 10.0, 1), p("-", 0.0, 50.0, 1), p("Y", 60.0, 30.0, 0)],
            PartKind::Adc4 => {
                vec![p("ENT", 0.0, 20.0, 1), p("D0", 80.0, 20.0, 0), p("D1", 80.0, 50.0, 0), p("D2", 80.0, 80.0, 0), p("D3", 80.0, 110.0, 0)]
            }
            PartKind::Dac4 => {
                vec![p("D0", 0.0, 20.0, 1), p("D1", 0.0, 50.0, 1), p("D2", 0.0, 80.0, 1), p("D3", 0.0, 110.0, 1), p("SAL", 80.0, 20.0, 0)]
            }
            PartKind::Text => Vec::new(),
            PartKind::Custom { pins } => {
                // The first half down the left side, the rest down the right.
                const NAMES: [&str; 16] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16"];
                let n = pins.min(16) as usize;
                let left = n.div_ceil(2);
                (0..n)
                    .map(
                        |k| {
                            if k < left {
                                p(NAMES[k], 0.0, 20.0 + 20.0 * k as f32, 1)
                            } else {
                                p(NAMES[k], 100.0, 20.0 + 20.0 * (k - left) as f32, 0)
                            }
                        },
                    )
                    .collect()
            }
            PartKind::Block { ins, outs } => {
                const INS: [&str; 8] = ["E0", "E1", "E2", "E3", "E4", "E5", "E6", "E7"];
                const OUTS: [&str; 8] = ["S0", "S1", "S2", "S3", "S4", "S5", "S6", "S7"];
                let mut pins: Vec<Pin> = (0..ins.min(8) as usize).map(|k| p(INS[k], 0.0, 20.0 + 20.0 * k as f32, 1)).collect();
                pins.extend((0..outs.min(8) as usize).map(|k| p(OUTS[k], 100.0, 20.0 + 20.0 * k as f32, 0)));
                pins
            }
            PartKind::Counter4 => vec![
                p("CLK", 0.0, 20.0, 1),
                p("RST", 0.0, 110.0, 1),
                p("Q0", 80.0, 20.0, 0),
                p("Q1", 80.0, 50.0, 0),
                p("Q2", 80.0, 80.0, 0),
                p("Q3", 80.0, 110.0, 0),
            ],
            PartKind::Timer555 => vec![
                p("VCC", 50.0, 0.0, 3),
                p("GND", 50.0, 120.0, 2),
                p("TRIG", 0.0, 90.0, 1),
                p("THR", 0.0, 60.0, 1),
                p("DIS", 0.0, 30.0, 1),
                p("OUT", 100.0, 40.0, 0),
                p("CTRL", 100.0, 80.0, 0),
            ],
            PartKind::Wattmeter => vec![p("V+", 20.0, 60.0, 2), p("V-", 60.0, 60.0, 2), p("I+", 0.0, 20.0, 1), p("I-", 80.0, 20.0, 0)],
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
    /// A digital block: the circuit it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<Box<crate::circuit::Circuit>>,
    /// A part of the user's library: its subcircuit, as text. The part carries it, so that the
    /// project opens anywhere.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Drawn as in a mirror (left for right), before turning it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip: bool,
}

impl Part {
    /// The name of a pin: for a digital block, that of the switch or LED inside it.
    pub fn pin_name(&self, pin: usize) -> String {
        if let (PartKind::Block { ins, .. }, Some(sub)) = (self.kind, &self.sub) {
            let (i, o) = sub.ports();
            let name = if pin < ins.min(8) as usize { i.get(pin) } else { o.get(pin - ins.min(8) as usize) };
            if let Some(name) = name {
                return name.0.clone();
            }
        }
        if let PartKind::Custom { .. } = self.kind
            && let Some(part) = crate::userlib::UserLib::parse(&self.text).parts.first()
            && let Some(name) = part.pins.get(pin)
        {
            return name.clone();
        }
        self.kind.pins().get(pin).map(|p| p.name.to_string()).unwrap_or_default()
    }
    /// Width and height as it is turned.
    pub fn size(&self) -> [f32; 2] {
        let [w, h] = self.kind.size();
        if self.rot % 2 == 1 { [h, w] } else { [w, h] }
    }
    /// A point of the part (given before turning) as it is turned, from the part's corner.
    pub fn turned(&self, p: [f32; 2]) -> [f32; 2] {
        let [w, h] = self.kind.size();
        let p = if self.flip { [w - p[0], p[1]] } else { p };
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
        // In a mirror, right and left change places.
        let dir = if self.flip && dir < 2 { dir ^ 1 } else { dir };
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
            PartKind::Vthree => format!("{} V / {} Hz", get(0), get(1)),
            PartKind::Pot => format!("{} · {} %", get(0), get(1)),
            PartKind::Zener => format!("{} V", get(2)),
            PartKind::Switch => {
                if get(0).trim() == "0" {
                    "abierto".into()
                } else {
                    "cerrado".into()
                }
            }
            PartKind::Vcvs | PartKind::Vccs | PartKind::Cccs | PartKind::Ccvs => format!("×{}", get(0)),
            PartKind::Timer555 => "555".into(),
            PartKind::Generator => {
                let shape = match get(0).trim() {
                    "2" => "cuadrada",
                    "3" => "triangular",
                    _ => "seno",
                };
                format!("{shape} {} / {}", get(1), get(2))
            }
            PartKind::Multimeter => match get(0).trim() {
                "2" => "V alterna",
                "3" => "A continua",
                "4" => "A alterna",
                "5" => "ohmios",
                _ => "V continua",
            }
            .into(),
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
    /// Temperature in °C; empty for the 27 °C the models are given at.
    #[serde(default)]
    pub temp: String,
    /// Parametric: the part whose value is tried at each of `step_values` (apart by spaces).
    #[serde(default)]
    pub step_part: String,
    #[serde(default)]
    pub step_values: String,
}

impl Default for Analysis {
    fn default() -> Self {
        Analysis {
            kind: AnKind::Op,
            stop: "5m".into(),
            f1: "10".into(),
            f2: "1Meg".into(),
            source: "V1".into(),
            from: "0".into(),
            to: "5".into(),
            temp: String::new(),
            step_part: String::new(),
            step_values: String::new(),
        }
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
    /// Bode analysers: name, input node and output node.
    pub ratios: Vec<(String, usize, usize)>,
    /// Wattmeters: name, the two nodes of the voltage and the element with the current.
    pub watts: Vec<(String, usize, usize, usize)>,
}

impl Schematic {
    pub fn add(&mut self, kind: PartKind, pos: [f32; 2]) -> u32 {
        self.next_id = self.next_id.max(self.parts.iter().map(|p| p.id).max().unwrap_or(0)) + 1;
        let label = if kind == PartKind::Text {
            "Texto".to_string()
        } else if kind == PartKind::Ground {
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
            sub: None,
            text: String::new(),
            flip: false,
        });
        self.next_id
    }
    /// Adds a part of the user's library to this sheet.
    pub fn add_custom(&mut self, part: &crate::userlib::UserPart, pos: [f32; 2]) -> u32 {
        let id = self.add(PartKind::Custom { pins: part.pins.len().min(16) as u8 }, pos);
        if let Some(p) = self.part_mut(id) {
            p.text = part.text.clone();
            p.model = part.name.clone();
        }
        id
    }
    /// Adds a digital block of the project as a part of this sheet.
    pub fn add_block(&mut self, block: &crate::circuit::Block, pos: [f32; 2]) -> u32 {
        let (ins, outs) = block.circuit.ports();
        let id = self.add(PartKind::Block { ins: ins.len().min(8) as u8, outs: outs.len().min(8) as u8 }, pos);
        if let Some(p) = self.part_mut(id) {
            p.sub = Some(Box::new(block.circuit.clone()));
            // Its name shows beside it, where other parts show their model.
            p.model = block.name.clone();
        }
        id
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
    /// These parts and the wires among them, to paste somewhere else.
    pub fn copy(&self, ids: &[u32]) -> Schematic {
        Schematic {
            parts: self.parts.iter().filter(|p| ids.contains(&p.id)).cloned().collect(),
            wires: self.wires.iter().filter(|w| ids.contains(&w.a.0) && ids.contains(&w.b.0)).copied().collect(),
            ..Default::default()
        }
    }

    /// Adds a copy of `clip`, moved by `offset`, with names of its own (labels of nodes keep
    /// theirs: that is what joins them). Returns the new parts.
    pub fn paste(&mut self, clip: &Schematic, offset: [f32; 2]) -> Vec<u32> {
        let mut map: Vec<(u32, u32)> = Vec::new();
        for old in &clip.parts {
            let id = self.add(old.kind, [old.pos[0] + offset[0], old.pos[1] + offset[1]]);
            if let Some(p) = self.part_mut(id) {
                (p.rot, p.params, p.model) = (old.rot, old.params.clone(), old.model.clone());
                if old.kind == PartKind::Label {
                    p.label = old.label.clone();
                }
            }
            map.push((old.id, id));
        }
        let new = |id: u32| map.iter().find(|m| m.0 == id).map(|m| m.1);
        for w in &clip.wires {
            if let (Some(a), Some(b)) = (new(w.a.0), new(w.b.0)) {
                self.connect((a, w.a.1), (b, w.b.1));
            }
        }
        map.into_iter().map(|m| m.1).collect()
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
        // Labels with the same name are one node.
        let labels: Vec<(usize, &str)> = self
            .parts
            .iter()
            .filter(|p| p.kind == PartKind::Label)
            .filter_map(|p| pins.iter().position(|q| *q == (p.id, 0)).map(|i| (i, p.label.trim())))
            .collect();
        for (k, (i, name)) in labels.iter().enumerate() {
            if let Some((j, _)) = labels[..k].iter().find(|(_, other)| other == name && !name.is_empty()) {
                let (ri, rj) = (find(&mut parent, *i), find(&mut parent, *j));
                parent[ri] = rj;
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
        let temp = match self.analysis.temp.trim() {
            "" => 27.0,
            text => {
                parse_value(text).filter(|t| (-200.0..=500.0).contains(t)).ok_or_else(|| format!("«{text}» no es una temperatura válida (en °C)"))?
            }
        };
        let mut net = Netlist { nodes: ids.len() + 1, elems: Vec::new(), temp, blocks: Vec::new() };
        let mut node_names: Vec<String> = (0..net.nodes).map(|i| if i == 0 { "0".into() } else { format!("N{i}") }).collect();
        let (mut probes, mut meters, mut ratios, mut watts) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let wired = |id: u32, pin: u8| self.wires.iter().any(|w| w.a == (id, pin) || w.b == (id, pin));
        for p in &self.parts {
            let n = |pin: u8| node(p.id, pin);
            let v = |i: usize| p.value(i);
            let positive = |i: usize| v(i).and_then(|x| if x > 0.0 { Ok(x) } else { Err(format!("{}: el valor debe ser mayor que cero", p.label)) });
            let elem = match p.kind {
                PartKind::Ground | PartKind::Text => continue,
                PartKind::Probe => {
                    probes.push((p.label.clone(), n(0), 0));
                    if n(0) != 0 {
                        node_names[n(0)] = p.label.clone();
                    }
                    continue;
                }
                PartKind::Label => {
                    if n(0) != 0 && !p.label.trim().is_empty() {
                        node_names[n(0)] = p.label.trim().to_string();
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
                PartKind::Cccs | PartKind::Ccvs => {
                    // The sensing pins are a wire that measures: the current goes in by c+.
                    let ctrl = net.elems.len();
                    net.elems.push((format!("{}.s", p.label), Elem::V { p: n(0), n: n(1), wave: Wave::Dc(0.0), ac: 0.0 }));
                    if p.kind == PartKind::Cccs {
                        Elem::F { p: n(2), n: n(3), ctrl, gain: v(0)? }
                    } else {
                        Elem::H { p: n(2), n: n(3), ctrl, gain: v(0)? }
                    }
                }
                PartKind::Vdc => Elem::V { p: n(0), n: n(1), wave: Wave::Dc(v(0)?), ac: 0.0 },
                PartKind::Vsine => {
                    let deg = v(3)?;
                    let wave = if deg == 0.0 {
                        Wave::Sine { amp: v(0)?, freq: v(1)?, offset: v(2)? }
                    } else {
                        Wave::Phased { amp: v(0)?, freq: v(1)?, offset: v(2)?, deg }
                    };
                    Elem::V { p: n(0), n: n(1), wave, ac: 1.0 }
                }
                PartKind::Vthree => {
                    // Three sources from the neutral, each a third of a turn after the one before.
                    let (amp, freq) = (positive(0)? * std::f64::consts::SQRT_2, positive(1)?);
                    for (pin, name, deg) in [(0, "r", 0.0), (1, "s", -120.0)] {
                        net.elems.push((
                            format!("{}.{name}", p.label),
                            Elem::V { p: n(pin), n: n(3), wave: Wave::Phased { offset: 0.0, amp, freq, deg }, ac: 0.0 },
                        ));
                    }
                    Elem::V { p: n(2), n: n(3), wave: Wave::Phased { offset: 0.0, amp, freq, deg: 120.0 }, ac: 0.0 }
                }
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
                    cap(&mut net, &p.label, "cj", n(0), n(1), v(3)?);
                    Elem::D { a: n(0), k: n(1), is: positive(0)?, n: positive(1)?, bv: v(2)?.max(0.0) }
                }
                PartKind::Npn | PartKind::Pnp => {
                    cap(&mut net, &p.label, "cbe", n(1), n(2), v(3)?);
                    cap(&mut net, &p.label, "cbc", n(1), n(0), v(4)?);
                    Elem::Bjt { c: n(0), b: n(1), e: n(2), pnp: p.kind == PartKind::Pnp, bf: positive(0)?, is: positive(1)?, br: positive(2)? }
                }
                PartKind::Nmos | PartKind::Pmos => {
                    cap(&mut net, &p.label, "cgs", n(1), n(2), v(3)?);
                    cap(&mut net, &p.label, "cgd", n(1), n(0), v(4)?);
                    Elem::Mos { d: n(0), g: n(1), s: n(2), pch: p.kind == PartKind::Pmos, kp: positive(0)?, vt: v(1)?, lambda: v(2)? }
                }
                PartKind::OpAmp => {
                    add_opamp(&mut net, &p.label, n(1), n(0), n(2), positive(0)?, positive(1)?, v(2)?);
                    real_opamp(&mut net, &p.label, n(1), n(0), v(3)?, v(4)?, v(5)?);
                    node_names.resize(net.nodes, String::new());
                    continue;
                }
                PartKind::Ammeter => Elem::V { p: n(0), n: n(1), wave: Wave::Dc(0.0), ac: 0.0 },
                PartKind::Generator => {
                    let (amp, freq, offset) = (v(1)?, positive(2)?, v(3)?);
                    let wave = match v(0)? as i64 {
                        2 => {
                            let duty = (v(4)? / 100.0).clamp(0.01, 0.99);
                            let (period, edge) = (1.0 / freq, 1e-3 / freq);
                            Wave::Pulse {
                                v1: offset - amp,
                                v2: offset + amp,
                                delay: 0.0,
                                rise: edge,
                                fall: edge,
                                width: duty * period - edge,
                                period,
                            }
                        }
                        3 => Wave::Triangle { amp, freq, offset },
                        _ => Wave::Sine { amp, freq, offset },
                    };
                    Elem::V { p: n(0), n: n(1), wave, ac: 1.0 }
                }
                PartKind::Multimeter => match v(0)? as i64 {
                    3 | 4 => Elem::V { p: n(0), n: n(1), wave: Wave::Dc(0.0), ac: 0.0 },
                    mode => {
                        probes.push((p.label.clone(), n(0), n(1)));
                        if mode != 5 {
                            continue;
                        }
                        // An ohmmeter pushes a known current and reads the voltage it makes.
                        Elem::I { p: n(1), n: n(0), wave: Wave::Dc(OHM_TEST) }
                    }
                },
                PartKind::Scope => {
                    for (pin, channel) in [(0, "A"), (1, "B")] {
                        if wired(p.id, pin) {
                            probes.push((format!("{}.{channel}", p.label), n(pin), 0));
                        }
                    }
                    continue;
                }
                PartKind::BodeMeter => {
                    ratios.push((p.label.clone(), n(0), n(1)));
                    continue;
                }
                PartKind::GateNot
                | PartKind::GateAnd
                | PartKind::GateOr
                | PartKind::GateNand
                | PartKind::GateNor
                | PartKind::GateXor
                | PartKind::Schmitt
                | PartKind::FlipD
                | PartKind::FlipJk
                | PartKind::Comparator
                | PartKind::Adc4
                | PartKind::Dac4
                | PartKind::Counter4 => {
                    let (kind, ins, outs) = match p.kind {
                        PartKind::FlipJk => (Logic::FlipJk, 3, 2),
                        PartKind::Comparator => (Logic::Compare, 2, 1),
                        PartKind::Adc4 => (Logic::Adc, 1, 4),
                        PartKind::Dac4 => (Logic::Dac, 4, 1),
                        PartKind::GateNot => (Logic::Not, 1, 1),
                        PartKind::Schmitt => (Logic::Schmitt, 1, 1),
                        PartKind::GateAnd => (Logic::And, 2, 1),
                        PartKind::GateOr => (Logic::Or, 2, 1),
                        PartKind::GateNand => (Logic::Nand, 2, 1),
                        PartKind::GateNor => (Logic::Nor, 2, 1),
                        PartKind::GateXor => (Logic::Xor, 2, 1),
                        PartKind::FlipD => (Logic::FlipD, 2, 2),
                        _ => (Logic::Counter, 2, 4),
                    };
                    let (mut i, mut o) = ([0; 8], [0; 8]);
                    for (k, node) in i.iter_mut().enumerate().take(ins) {
                        *node = n(k as u8);
                    }
                    for (k, node) in o.iter_mut().enumerate().take(outs) {
                        *node = n((ins + k) as u8);
                    }
                    Elem::Logic { kind, ins: i, outs: o, vh: positive(0)? }
                }
                PartKind::Timer555 => {
                    // Its divider is real: three resistors of 5k from VCC to GND, CTRL at two thirds.
                    net.elems.push((format!("{}.ra", p.label), Elem::R { a: n(0), b: n(6), r: 5e3 }));
                    net.elems.push((format!("{}.rb", p.label), Elem::R { a: n(6), b: n(1), r: 10e3 }));
                    Elem::Logic { kind: Logic::Timer, ins: [n(2), n(3), n(6), n(1), n(0), 0, 0, 0], outs: [n(5), n(4), 0, 0, 0, 0, 0, 0], vh: 0.0 }
                }
                PartKind::Custom { pins } => {
                    // Its subcircuit is read on its own and then put in: its pins on the nodes
                    // of the sheet, and its inner nodes as new ones.
                    let inner = crate::spice::expand(&p.text, &p.model, pins as usize).map_err(|e| format!("{} ({}): {e}", p.label, p.model))?;
                    let base = net.nodes;
                    let outer: Vec<usize> = (0..pins).map(&n).collect();
                    let place = |node: usize| -> usize {
                        match inner.nodes.get(node).and_then(|name| name.strip_prefix("jsp")).and_then(|k| k.parse::<usize>().ok()) {
                            Some(k) => outer.get(k).copied().unwrap_or(0),
                            None if node == 0 => 0,
                            None => base + node,
                        }
                    };
                    net.nodes += inner.nodes.len();
                    node_names.resize(net.nodes, String::new());
                    let first = net.elems.len();
                    for (name, mut e) in inner.net.elems {
                        e.map_nodes(&place);
                        if let Elem::F { ctrl, .. } | Elem::H { ctrl, .. } = &mut e {
                            *ctrl += first;
                        }
                        net.elems.push((format!("{}.{}", p.label, name.to_lowercase()), e));
                    }
                    continue;
                }
                PartKind::Block { ins, outs } => {
                    let Some(sub) = &p.sub else { return Err(format!("{}: al bloque le falta su circuito", p.label)) };
                    let (mut i, mut o) = ([0; 8], [0; 8]);
                    for (k, node) in i.iter_mut().enumerate().take(ins.min(8) as usize) {
                        *node = n(k as u8);
                    }
                    for (k, node) in o.iter_mut().enumerate().take(outs.min(8) as usize) {
                        *node = n(ins.min(8) + k as u8);
                    }
                    net.blocks.push((**sub).clone());
                    Elem::Logic { kind: Logic::Block(net.blocks.len() - 1), ins: i, outs: o, vh: positive(0)? }
                }
                PartKind::Wattmeter => {
                    watts.push((p.label.clone(), n(0), n(1), net.elems.len()));
                    Elem::V { p: n(2), n: n(3), wave: Wave::Dc(0.0), ac: 0.0 }
                }
            };
            if matches!(p.kind, PartKind::Ammeter | PartKind::Multimeter) && matches!(elem, Elem::V { .. }) {
                meters.push((p.label.clone(), net.elems.len()));
            }
            net.elems.push((p.label.clone(), elem));
        }
        // With no sine or pulse source, the first source is the input of the frequency analysis.
        if !net.elems.iter().any(|(_, e)| matches!(e, Elem::V { ac, .. } if *ac != 0.0))
            && let Some((_, Elem::V { ac, .. })) = net.elems.iter_mut().find(|(name, e)| {
                matches!(e, Elem::V { .. }) && !name.contains('.') && !meters.iter().any(|m| m.0 == *name) && !watts.iter().any(|w| w.0 == *name)
            })
        {
            *ac = 1.0;
        }
        Ok(Built { net, pin_node, probes, meters, node_names, ratios, watts })
    }

    /// Runs the analysis chosen; with a part and values to try, once for each value, with all
    /// the results together.
    pub fn run(&self) -> Result<Output, String> {
        let (part, values) = (self.analysis.step_part.trim(), self.analysis.step_values.replace([',', ';'], " "));
        let values: Vec<&str> = values.split_whitespace().collect();
        if part.is_empty() || values.is_empty() {
            return self.run_once();
        }
        let at = self
            .parts
            .iter()
            .position(|p| p.label.eq_ignore_ascii_case(part))
            .ok_or_else(|| format!("no hay ninguna pieza llamada «{part}» para el análisis paramétrico"))?;
        if self.parts[at].kind.params().is_empty() {
            return Err(format!("«{part}» no tiene un valor que cambiar"));
        }
        let mut all: Option<Output> = None;
        for value in values.iter().take(12) {
            let mut one = self.clone();
            let count = one.parts[at].params.len().max(1);
            one.parts[at].params.resize(count, String::new());
            one.parts[at].params[0] = value.to_string();
            let tag = format!(" [{}={value}]", self.parts[at].label);
            let mut out = one.run_once().map_err(|e| format!("con {}={value}: {e}", self.parts[at].label))?;
            match &mut out {
                Output::Op { lines, .. } => lines.iter_mut().for_each(|l| l.0.push_str(&tag)),
                Output::Plot { traces, phase, .. } => traces.iter_mut().chain(phase.iter_mut()).for_each(|t| t.name.push_str(&tag)),
            }
            all = Some(match (all, out) {
                (Some(Output::Op { mut lines, pins }), Output::Op { lines: more, .. }) => {
                    lines.extend(more);
                    Output::Op { lines, pins }
                }
                (
                    Some(Output::Plot { title, x_name, x_unit, log_x, x, mut traces, mut phase }),
                    Output::Plot { traces: more, phase: more_phase, .. },
                ) => {
                    traces.extend(more);
                    phase.extend(more_phase);
                    Output::Plot { title, x_name, x_unit, log_x, x, traces, phase }
                }
                (_, out) => out,
            });
        }
        all.ok_or_else(|| "faltan los valores del análisis paramétrico".into())
    }

    fn run_once(&self) -> Result<Output, String> {
        let b = self.build()?;
        let a = &self.analysis;
        let num = |text: &str, what: &str| parse_value(text).ok_or_else(|| format!("«{text}» no es un valor válido para {what}"));
        // What gets plotted: the probes and the ammeters; without probes, every node.
        // A Bode analyser on its own is enough to say what to plot.
        let nodes: Vec<(String, usize, usize)> = if b.probes.is_empty() && !(a.kind == AnKind::Ac && !b.ratios.is_empty()) {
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
            for (name, p, n, e) in &b.watts {
                let volts: Vec<f64> = sweep.sol.iter().map(|s| b.net.volt(s, *p) - b.net.volt(s, *n)).collect();
                let amps: Vec<f64> = sweep.sol.iter().map(|s| -b.net.current(s, *e).unwrap_or(0.0)).collect();
                traces.push(Trace { name: format!("P({name})"), unit: "W", y: volts.iter().zip(&amps).map(|(v, i)| v * i).collect() });
                traces.push(Trace { name: format!("V({name})"), unit: "V", y: volts });
                traces.push(Trace { name: format!("I({name})"), unit: "A", y: amps });
            }
            traces
        };
        match a.kind {
            AnKind::Op => {
                let x = b.net.op()?;
                let mut lines: Vec<(String, String)> =
                    nodes.iter().map(|(name, n, r)| (format!("V({name})"), format_value(b.net.volt(&x, *n) - b.net.volt(&x, *r), "V"))).collect();
                for (k, (name, e)) in b.net.elems.iter().enumerate() {
                    let meter = b.meters.iter().any(|m| m.1 == k) || b.watts.iter().any(|w| w.3 == k);
                    if let Some(i) = b.net.current(&x, k).filter(|_| !matches!(e, Elem::I { .. }) && !name.contains('.')) {
                        // An ammeter reads the current that goes in by its + pin.
                        lines.push((format!("I({name})"), format_value(if meter { -i } else { i }, "A")));
                    }
                }
                // What each resistor and diode turns into heat, and what each source gives.
                for (k, (name, e)) in b.net.elems.iter().enumerate() {
                    let (nodes, sign) = match *e {
                        Elem::R { a, b, .. } => ((a, b), 1.0),
                        Elem::D { a, k, .. } => ((a, k), 1.0),
                        Elem::V { p, n, .. } => ((p, n), 1.0),
                        _ => continue,
                    };
                    let skip = name.contains('.') || b.meters.iter().any(|m| m.1 == k) || b.watts.iter().any(|w| w.3 == k);
                    if let Some(i) = b.net.current(&x, k).filter(|_| !skip) {
                        let power = (b.net.volt(&x, nodes.0) - b.net.volt(&x, nodes.1)) * i * sign;
                        lines.push((format!("P({name})"), format_value(power, "W")));
                    }
                }
                for (name, p, n, e) in &b.watts {
                    let power = (b.net.volt(&x, *p) - b.net.volt(&x, *n)) * -b.net.current(&x, *e).unwrap_or(0.0);
                    lines.push((format!("P({name})"), format_value(power, "W")));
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
                let mut traces: Vec<Trace> = nodes
                    .iter()
                    .map(|(name, n, r)| Trace {
                        name: format!("V({name})"),
                        unit: "dB",
                        y: ac.sol.iter().map(|s| 20.0 * diff(s, *n, *r).abs().max(1e-12).log10()).collect(),
                    })
                    .collect();
                let mut phase: Vec<Trace> = nodes
                    .iter()
                    .map(|(name, n, r)| Trace {
                        name: format!("V({name})"),
                        unit: "°",
                        y: unwrap_phase(ac.sol.iter().map(|s| diff(s, *n, *r).deg())),
                    })
                    .collect();
                // A Bode analyser gives the output over the input, whatever the source is.
                for (name, input, output) in &b.ratios {
                    let (num, den) = (|s: &[crate::analog::C64]| diff(s, *output, 0), |s: &[crate::analog::C64]| diff(s, *input, 0));
                    traces.push(Trace {
                        name: format!("{name} (sal/ent)"),
                        unit: "dB",
                        y: ac.sol.iter().map(|s| 20.0 * (num(s).abs().max(1e-12) / den(s).abs().max(1e-12)).log10()).collect(),
                    });
                    phase.push(Trace {
                        name: format!("{name} (sal/ent)"),
                        unit: "°",
                        y: unwrap_phase(ac.sol.iter().map(|s| num(s).deg() - den(s).deg())),
                    });
                }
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

/// An inner capacitance of a diode or transistor, as one more part with a name of its own.
pub fn cap(net: &mut Netlist, label: &str, which: &str, a: usize, b: usize, c: f64) {
    if c > 0.0 {
        net.elems.push((format!("{label}.{which}"), Elem::C { a, b, c }));
    }
}

/// The number in a text made by `format_value` («4.7 kΩ»).
fn unformat(text: &str) -> Option<f64> {
    let (number, unit) = text.split_once(' ')?;
    let scale = match unit.chars().next() {
        Some('G') => 1e9,
        Some('M') => 1e6,
        Some('k') => 1e3,
        Some('m') => 1e-3,
        Some('µ') => 1e-6,
        Some('n') => 1e-9,
        Some('p') => 1e-12,
        _ => 1.0,
    };
    number.parse::<f64>().ok().map(|v| v * scale)
}

/// The part of a signal an instrument reads: the second half of what was simulated, so the
/// start-up has passed, cut to whole periods when the signal repeats.
fn settled<'a>(x: &'a [f64], y: &'a [f64]) -> (&'a [f64], &'a [f64]) {
    if x.len() < 8 || x.len() != y.len() {
        return (x, y);
    }
    let from = x.partition_point(|t| *t < (x[0] + x[x.len() - 1]) / 2.0).min(x.len() - 4);
    let (x, y) = (&x[from..], &y[from..]);
    let span = x[x.len() - 1] - x[0];
    match crate::analog::measure(x, y).and_then(|m| m.freq) {
        Some(f) if (span * f).floor() >= 1.0 => {
            let to = x.partition_point(|t| *t <= x[0] + (span * f + 1e-6).floor() / f).max(4);
            (&x[..to], &y[..to])
        }
        _ => (x, y),
    }
}

impl Schematic {
    /// The Thévenin voltage and resistance seen between two pins, in DC.
    pub fn thevenin_values(&self, plus: (u32, u8), minus: (u32, u8)) -> Result<(f64, f64), String> {
        let b = self.build()?;
        let node = |pin: (u32, u8)| b.pin_node.iter().find(|n| n.0 == pin).map(|n| n.1).ok_or("ese terminal no está en el circuito");
        let (a, c) = (node(plus)?, node(minus)?);
        if a == c {
            return Err("los dos terminales están en el mismo nudo".into());
        }
        let open = b.net.op()?;
        let vth = b.net.volt(&open, a) - b.net.volt(&open, c);
        let mut pushed = b.net.clone();
        pushed.elems.push(("prueba".into(), Elem::I { p: c, n: a, wave: Wave::Dc(OHM_TEST) }));
        let x = pushed.op()?;
        Ok((vth, (pushed.volt(&x, a) - pushed.volt(&x, c) - vth) / OHM_TEST))
    }

    /// The Thévenin and Norton equivalents seen between two nodes of the circuit as it is (in
    /// DC): the open-circuit voltage, the resistance found by pushing 1 mA in, and their ratio.
    /// `between` are two pins: (part, pin).
    pub fn thevenin(&self, plus: (u32, u8), minus: (u32, u8)) -> Result<Vec<String>, String> {
        let b = self.build()?;
        let node = |pin: (u32, u8)| b.pin_node.iter().find(|n| n.0 == pin).map(|n| n.1).ok_or("ese terminal no está en el circuito");
        let (a, c) = (node(plus)?, node(minus)?);
        if a == c {
            return Err("los dos terminales están en el mismo nudo".into());
        }
        let (vth, rth) = self.thevenin_values(plus, minus)?;
        let mut out = vec![
            format!("1. Tensión en vacío entre los dos puntos: Vth = {}", format_value(vth, "V")),
            format!("2. Se inyecta 1 mA y la tensión cambia {}: Rth = {}", format_value(rth * OHM_TEST, "V"), format_value(rth, "Ω")),
        ];
        if rth.abs() > 1e-9 {
            out.push(format!("3. Norton: In = Vth / Rth = {}, con la misma resistencia en paralelo", format_value(vth / rth, "A")));
        }
        if !b.net.elems.iter().all(|(_, e)| {
            matches!(e, Elem::R { .. } | Elem::V { .. } | Elem::I { .. } | Elem::E { .. } | Elem::G { .. } | Elem::F { .. } | Elem::H { .. })
        }) {
            out.push("Aviso: el circuito no es solo de resistencias y fuentes; el equivalente vale alrededor de este punto de trabajo.".into());
        }
        Ok(out)
    }

    /// The equations of the operating point written out, for a circuit of resistors and DC
    /// sources: each line of the system and then the solution. None for any other circuit.
    pub fn steps(&self) -> Option<Vec<String>> {
        let b = self.build().ok()?;
        let (rows, rhs, names) = b.net.equations(&b.node_names)?;
        if names.is_empty() || names.len() > 8 {
            return None;
        }
        let x = b.net.op().ok()?;
        let nodes = b.net.nodes - 1;
        let num = |v: f64| {
            let t = format!("{v:.4}");
            let t = t.trim_end_matches('0').trim_end_matches('.').to_string();
            if t == "-0" { "0".to_string() } else { t }
        };
        let mut out = vec![format!(
            "Incógnitas: {}. Conductancias en mS y corrientes en mA; la corriente de una fuente de tensión es la que entra por su +.",
            names.join(", ")
        )];
        for (r, row) in rows.iter().enumerate() {
            // Node rows are currents (shown in mA with conductances in mS); source rows are volts.
            let node_row = r < nodes;
            let mut terms = Vec::new();
            for (c, v) in row.iter().enumerate() {
                if *v == 0.0 {
                    continue;
                }
                let k = if node_row && c < nodes { v * 1e3 } else { *v };
                let sign = if k < 0.0 {
                    "-"
                } else if terms.is_empty() {
                    ""
                } else {
                    "+"
                };
                let coef = if (k.abs() - 1.0).abs() < 1e-12 { String::new() } else { format!("{}·", num(k.abs())) };
                terms.push(format!("{sign} {coef}{}", names[c]).trim().to_string());
            }
            let right = if node_row { format!("{} mA", num(rhs[r] * 1e3)) } else { format!("{} V", num(rhs[r])) };
            let what = if node_row {
                format!("Nudo {}", names[r].trim_start_matches("V(").trim_end_matches(')'))
            } else {
                format!("Fuente {}", names[r].trim_start_matches("I(").trim_end_matches(')'))
            };
            out.push(format!("{what}:  {} = {right}", terms.join(" ")));
        }
        let solved: Vec<String> =
            names.iter().enumerate().map(|(k, n)| format!("{n} = {}", format_value(x[k], if k < nodes { "V" } else { "A" }))).collect();
        out.push(format!("Solución: {}", solved.join(",  ")));
        Some(out)
    }
}

/// The current an ohmmeter pushes through what it measures.
pub const OHM_TEST: f64 = 1e-3;

/// What an instrument shows after a simulation.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub part: u32,
    /// The big number, and smaller lines under it.
    pub main: String,
    pub more: Vec<String>,
}

impl Schematic {
    /// What each multimeter and wattmeter reads in a result. Over time, «continua» is the
    /// mean and «alterna» the RMS value of what is left without it, both over the settled part.
    pub fn readings(&self, out: &Output) -> Vec<Reading> {
        let mut all = Vec::new();
        for p in &self.parts {
            let value = |name: String| -> Option<(f64, f64)> {
                match out {
                    Output::Op { lines, .. } => lines.iter().find(|l| l.0 == name).and_then(|l| unformat(&l.1)).map(|v| (v, 0.0)),
                    Output::Plot { x, traces, x_unit: "s", .. } => {
                        let (x, y) = settled(x, &traces.iter().find(|t| t.name == name)?.y);
                        let m = crate::analog::measure(x, y)?;
                        Some((m.mean, (m.rms * m.rms - m.mean * m.mean).max(0.0).sqrt()))
                    }
                    _ => None,
                }
            };
            let reading = match p.kind {
                PartKind::Multimeter => {
                    let mode = p.params.first().and_then(|t| parse_value(t)).unwrap_or(1.0) as i64;
                    let name = if matches!(mode, 3 | 4) { format!("I({})", p.label) } else { format!("V({})", p.label) };
                    value(name).map(|(dc, ac)| match mode {
                        2 => format_value(ac, "V"),
                        3 => format_value(dc, "A"),
                        4 => format_value(ac, "A"),
                        5 => format_value(dc / OHM_TEST, "Ω"),
                        _ => format_value(dc, "V"),
                    })
                }
                .map(|main| Reading { part: p.id, main, more: Vec::new() }),
                PartKind::Wattmeter => value(format!("P({})", p.label)).map(|(power, _)| {
                    let mut more = Vec::new();
                    if let (Some((vdc, vac)), Some((idc, iac))) = (value(format!("V({})", p.label)), value(format!("I({})", p.label))) {
                        let apparent = (vdc * vdc + vac * vac).sqrt() * (idc * idc + iac * iac).sqrt();
                        if matches!(out, Output::Plot { .. }) && apparent > 1e-15 {
                            more.push(format!("S = {}", format_value(apparent, "VA")));
                            more.push(format!("fp = {:.3}", (power / apparent).clamp(-1.0, 1.0)));
                        }
                    }
                    Reading { part: p.id, main: format_value(power, "W"), more }
                }),
                _ => None,
            };
            all.extend(reading);
        }
        all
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

/// What makes an amplifier already in the netlist a real one: an offset voltage in series with
/// its + input, a bias current into each input, and a slew rate. The offset and the slew rate
/// rebuild its input stage, so this goes right after `add_opamp`.
pub fn real_opamp(net: &mut Netlist, name: &str, p: usize, n: usize, offset: f64, bias: f64, slew: f64) {
    if bias != 0.0 {
        net.elems.push((format!("{name}.ib+"), Elem::I { p, n: 0, wave: Wave::Dc(bias) }));
        net.elems.push((format!("{name}.ib-"), Elem::I { p: n, n: 0, wave: Wave::Dc(bias) }));
    }
    // The first stage is the element that carries the amplifier's own name.
    let Some(at) = net.elems.iter().position(|(e, x)| e == name && matches!(x, Elem::OpAmp { .. })) else { return };
    let mut plus = p;
    if offset != 0.0 {
        plus = net.nodes;
        net.nodes += 1;
        net.elems.push((format!("{name}.vos"), Elem::V { p: plus, n: p, wave: Wave::Dc(offset), ac: 0.0 }));
        if let Elem::OpAmp { p: input, .. } = &mut net.elems[at].1 {
            *input = plus;
        }
    }
    if slew <= 0.0 {
        return;
    }
    // With a slew rate the first stage gives a current, limited, into the capacitor that
    // makes the pole: its voltage cannot change faster than imax / c.
    let Elem::OpAmp { out: a, gain, vsat, .. } = net.elems[at].1 else { return };
    let cap = net.elems.iter().position(|(e, _)| *e == format!("{name}.c"));
    let (c, gbw, b) = match cap.map(|k| &net.elems[k].1) {
        Some(Elem::C { a: b, c, .. }) => (*c, gain / (2.0 * std::f64::consts::PI * c * 1e3), *b),
        // An ideal amplifier gets a pole to slew on: 1 MHz.
        _ => (1e-9, 1e6, usize::MAX),
    };
    if b == usize::MAX {
        // No pole yet: make the two inner nodes and the follower, as `add_opamp` would.
        let Elem::OpAmp { out, .. } = net.elems[at].1 else { return };
        let (inner, follow) = (net.nodes, net.nodes);
        net.nodes += 1;
        let gm = 2.0 * std::f64::consts::PI * gbw * c;
        net.elems[at].1 = Elem::Gt { p: 0, n: inner, cp: plus, cn: n, gm, imax: slew * c };
        net.elems.push((format!("{name}.r"), Elem::R { a: inner, b: 0, r: gain / gm }));
        net.elems.push((format!("{name}.c"), Elem::C { a: inner, b: 0, c }));
        net.elems.push((format!("{name}.s"), Elem::OpAmp { p: follow, n: out, out, gain: 1e6, vsat }));
        return;
    }
    let gm = 2.0 * std::f64::consts::PI * gbw * c;
    net.elems[at].1 = Elem::Gt { p: 0, n: b, cp: plus, cn: n, gm, imax: slew * c };
    // The resistor that went from the first stage to the capacitor now sets the DC gain, and
    // the follower is what saturates.
    for (e, x) in net.elems.iter_mut() {
        if *e == format!("{name}.r") {
            *x = Elem::R { a: b, b: 0, r: gain / gm };
        } else if *e == format!("{name}.s")
            && let Elem::OpAmp { vsat: limit, .. } = x
        {
            *limit = vsat;
        }
    }
    let _ = a;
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

/// A pin of a part: (part id, pin).
type PinRef = (u32, u8);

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
    out.extend(more_examples());
    out
}

impl Draw {
    fn new() -> Draw {
        Draw(Schematic::default())
    }
    /// A ground joined to these pins.
    fn ground(&mut self, x: f32, y: f32, pins: &[(u32, u8)]) {
        let g = self.part(PartKind::Ground, x, y, 0, &[]);
        for p in pins {
            self.wire(*p, (g, 0));
        }
    }
    fn wires(&mut self, list: &[(PinRef, PinRef)]) {
        for (a, b) in list {
            self.wire(*a, *b);
        }
    }
    fn model(&mut self, id: u32, name: &str) {
        if let Some(p) = self.0.part_mut(id) {
            p.model = name.into();
        }
    }
    fn done(mut self, kind: AnKind, set: impl FnOnce(&mut Analysis)) -> Schematic {
        self.0.analysis.kind = kind;
        set(&mut self.0.analysis);
        self.0
    }
}

/// Examples that follow the subjects' guides, topic by topic.
fn more_examples() -> Vec<(&'static str, Schematic)> {
    use PartKind as K;
    let mut out = Vec::new();

    // Quantising: a sine through a 4-bit A/D and back through a D/A comes out in steps of 5/16 V.
    let mut d = Draw::new();
    let v = d.part(K::Vsine, 40.0, 110.0, 0, &["2", "100", "2.5"]);
    let adc = d.part(K::Adc4, 150.0, 40.0, 0, &["5"]);
    let dac = d.part(K::Dac4, 300.0, 40.0, 0, &["5"]);
    d.wire((v, 0), (adc, 0));
    for k in 0..4u8 {
        d.wire((adc, 1 + k), (dac, k));
    }
    d.ground(60.0, 220.0, &[(v, 1)]);
    d.probe("ent", 90.0, 20.0, (v, 0));
    d.probe("sal", 430.0, 50.0, (dac, 4));
    let note = d.part(K::Text, 150.0, 200.0, 0, &[]);
    if let Some(p) = d.0.part_mut(note) {
        p.label = "16 niveles: escalones de 5/16 V".into();
    }
    out.push(("Cuantización: conversor A/D seguido de D/A", d.done(AnKind::Tran, |a| a.stop = "20m".into())));

    // Three phases on a balanced star of 100 Ω: 230 V a phase, 398 V between lines, 2.3 A in
    // each, and nothing in the neutral.
    let mut d = Draw::new();
    let v = d.part(K::Vthree, 40.0, 80.0, 0, &["230", "50"]);
    let rr = d.part(K::Resistor, 260.0, 40.0, 0, &["100"]);
    let rs = d.part(K::Resistor, 260.0, 120.0, 0, &["100"]);
    let rt = d.part(K::Resistor, 260.0, 200.0, 0, &["100"]);
    let an = d.part(K::Ammeter, 200.0, 270.0, 0, &[]);
    let mm = d.part(K::Multimeter, 150.0, -40.0, 0, &["2"]);
    d.wires(&[
        ((v, 0), (rr, 0)),
        ((v, 1), (rs, 0)),
        ((v, 2), (rt, 0)),
        ((rr, 1), (rs, 1)),
        ((rs, 1), (rt, 1)),
        ((rt, 1), (an, 1)),
        ((an, 0), (v, 3)),
        ((mm, 0), (rr, 0)),
        ((mm, 1), (rs, 0)),
    ]);
    d.ground(120.0, 330.0, &[(v, 3)]);
    d.probe("R", 420.0, 40.0, (rr, 0));
    d.probe("S", 420.0, 120.0, (rs, 0));
    d.probe("T", 420.0, 200.0, (rt, 0));
    out.push(("Trifásica: carga en estrella equilibrada", d.done(AnKind::Tran, |a| a.stop = "80m".into())));

    // Power in three phases: each branch is 100 Ω + j100 Ω, so one wattmeter reads 264.5 W
    // and the three phases together take three times that.
    let mut d = Draw::new();
    let v = d.part(K::Vthree, 40.0, 100.0, 0, &["230", "50"]);
    let w = d.part(K::Wattmeter, 150.0, 20.0, 0, &[]);
    let mut star = Vec::new();
    for k in 0..3u8 {
        let r = d.part(K::Resistor, 290.0, 30.0 + 90.0 * k as f32, 0, &["100"]);
        let l = d.part(K::Inductor, 390.0, 30.0 + 90.0 * k as f32, 0, &["318.31m"]);
        d.wire((r, 1), (l, 0));
        if k == 0 {
            d.wires(&[((v, 0), (w, 2)), ((w, 3), (r, 0)), ((w, 0), (w, 2))]);
        } else {
            d.wire((v, k), (r, 0));
        }
        star.push((l, 1));
    }
    d.wires(&[(star[0], star[1]), (star[1], star[2]), (star[2], (v, 3)), ((w, 1), (v, 3))]);
    d.ground(120.0, 330.0, &[(v, 3)]);
    let note = d.part(K::Text, 200.0, 320.0, 0, &[]);
    if let Some(p) = d.0.part_mut(note) {
        p.label = "Potencia total = 3 veces la de una fase".into();
    }
    out.push(("Potencia trifásica: carga RL en estrella", d.done(AnKind::Tran, |a| a.stop = "200m".into())));

    // Thévenin of a bridge, seen from its two middle points: 4.167 V behind 1.417 kΩ.
    let mut d = Draw::new();
    let v = d.part(K::Vdc, 40.0, 120.0, 0, &["10"]);
    let r1 = d.part(K::Resistor, 150.0, 40.0, 1, &["1k"]);
    let r2 = d.part(K::Resistor, 150.0, 170.0, 1, &["2k"]);
    let r3 = d.part(K::Resistor, 360.0, 40.0, 1, &["3k"]);
    let r4 = d.part(K::Resistor, 360.0, 170.0, 1, &["1k"]);
    let ab = d.part(K::ProbeDiff, 240.0, 110.0, 0, &[]);
    if let Some(p) = d.0.part_mut(ab) {
        p.label = "ab".into();
    }
    d.wires(&[((v, 0), (r1, 0)), ((v, 0), (r3, 0)), ((r1, 1), (r2, 0)), ((r3, 1), (r4, 0)), ((ab, 0), (r1, 1)), ((ab, 1), (r3, 1))]);
    d.ground(260.0, 290.0, &[(v, 1), (r2, 1), (r4, 1)]);
    let note = d.part(K::Text, 60.0, 330.0, 0, &[]);
    if let Some(p) = d.0.part_mut(note) {
        p.label = "Toca la sonda «ab» y pulsa Thévenin".into();
    }
    out.push(("Equivalente Thévenin de un puente", d.done(AnKind::Op, |_| {})));

    // Parametric: the same RC with three capacitors, the three answers together.
    let mut d = Draw::new();
    let v = d.part(K::Vpulse, 40.0, 100.0, 0, &["0", "5", "4m", "2m", "1u"]);
    let r = d.part(K::Resistor, 130.0, 50.0, 0, &["1k"]);
    let c = d.part(K::Capacitor, 240.0, 120.0, 1, &["100n"]);
    d.wires(&[((v, 0), (r, 0)), ((r, 1), (c, 0))]);
    d.ground(150.0, 240.0, &[(v, 1), (c, 1)]);
    d.probe("sal", 300.0, 50.0, (c, 0));
    out.push((
        "Filtro RC: tres condensadores a la vez (paramétrico)",
        d.done(AnKind::Tran, |a| {
            a.stop = "4m".into();
            a.step_part = "C1".into();
            a.step_values = "100n 220n 470n".into();
        }),
    ));

    // The timer as an oscillator: f = 1.44 / ((Ra + 2·Rb)·C) = 5.84 kHz, high 59.5 % of the time.
    let mut d = Draw::new();
    let v = d.part(K::Vdc, 40.0, 130.0, 0, &["5"]);
    let ra = d.part(K::Resistor, 150.0, 30.0, 1, &["4.7k"]);
    let rb = d.part(K::Resistor, 150.0, 120.0, 1, &["10k"]);
    let c = d.part(K::Capacitor, 150.0, 210.0, 1, &["10n"]);
    let t = d.part(K::Timer555, 260.0, 80.0, 0, &[]);
    d.wires(&[((v, 0), (ra, 0)), ((ra, 0), (t, 0)), ((ra, 1), (t, 4)), ((ra, 1), (rb, 0)), ((rb, 1), (t, 3)), ((t, 3), (t, 2)), ((rb, 1), (c, 0))]);
    d.ground(220.0, 310.0, &[(v, 1), (c, 1), (t, 1)]);
    d.probe("sal", 430.0, 120.0, (t, 5));
    d.probe("vc", 200.0, 220.0, (c, 0));
    out.push(("Temporizador 555 astable", d.done(AnKind::Tran, |a| a.stop = "1m".into())));

    // The timer as a one-shot: a short low pulse at TRIG gives one of 1.1·R·C = 1.1 ms at OUT.
    let mut d = Draw::new();
    let v = d.part(K::Vdc, 40.0, 130.0, 0, &["5"]);
    let r = d.part(K::Resistor, 150.0, 30.0, 1, &["10k"]);
    let c = d.part(K::Capacitor, 150.0, 140.0, 1, &["100n"]);
    let t = d.part(K::Timer555, 260.0, 80.0, 0, &[]);
    let trig = d.part(K::Vpulse, 130.0, 260.0, 0, &["5", "0", "5m", "0.1m", "1u"]);
    d.wires(&[((v, 0), (r, 0)), ((r, 0), (t, 0)), ((r, 1), (t, 4)), ((r, 1), (t, 3)), ((r, 1), (c, 0)), ((trig, 0), (t, 2))]);
    d.ground(260.0, 360.0, &[(v, 1), (c, 1), (t, 1), (trig, 1)]);
    d.probe("sal", 430.0, 120.0, (t, 5));
    d.probe("vc", 60.0, 60.0, (c, 0));
    d.probe("disparo", 220.0, 250.0, (trig, 0));
    out.push(("Temporizador 555 monoestable", d.done(AnKind::Tran, |a| a.stop = "10m".into())));

    // An inverter with hysteresis, R and C: it swings between 1/3 and 2/3, f = 1/(2·ln2·R·C) = 721 Hz.
    let mut d = Draw::new();
    let u = d.part(K::Schmitt, 200.0, 120.0, 0, &["5"]);
    let r = d.part(K::Resistor, 200.0, 50.0, 0, &["10k"]);
    let c = d.part(K::Capacitor, 130.0, 170.0, 1, &["100n"]);
    d.wires(&[((r, 0), (u, 0)), ((r, 1), (u, 1)), ((c, 0), (u, 0))]);
    d.ground(120.0, 260.0, &[(c, 1)]);
    d.probe("sal", 320.0, 120.0, (u, 1));
    d.probe("vc", 60.0, 120.0, (u, 0));
    out.push(("Oscilador con inversor de histéresis", d.done(AnKind::Tran, |a| a.stop = "10m".into())));

    // Digital into analog: a counter and an R-2R ladder make a staircase of 5/16 V a step.
    let mut d = Draw::new();
    let v = d.part(K::Vpulse, 30.0, 130.0, 0, &["0", "5", "1m", "0.5m", "1u"]);
    let ct = d.part(K::Counter4, 120.0, 80.0, 0, &["5"]);
    d.wire((v, 0), (ct, 0));
    let mut rows = Vec::new();
    for k in 0..4u8 {
        // Q3, the bit that weighs most, on the top row.
        let r = d.part(K::Resistor, 280.0, 30.0 + 60.0 * k as f32, 0, &["20k"]);
        d.wire((ct, 5 - k), (r, 0));
        rows.push(r);
    }
    let mut top = rows[0];
    for k in 0..3 {
        let r = d.part(K::Resistor, 400.0, 40.0 + 60.0 * k as f32, 1, &["10k"]);
        d.wires(&[((rows[k], 1), (r, 0)), ((r, 1), (rows[k + 1], 1))]);
        if k == 0 {
            top = r;
        }
    }
    let end = d.part(K::Resistor, 400.0, 220.0, 1, &["20k"]);
    d.wire((rows[3], 1), (end, 0));
    d.ground(230.0, 350.0, &[(v, 1), (ct, 1), (end, 1)]);
    d.probe("reloj", 60.0, 60.0, (v, 0));
    d.probe("sal", 480.0, 30.0, (top, 0));
    out.push(("Contador con conversor R-2R: escalera", d.done(AnKind::Tran, |a| a.stop = "16m".into())));

    // A flip-flop that takes its own Q' halves the frequency of the clock.
    let mut d = Draw::new();
    let v = d.part(K::Vpulse, 40.0, 130.0, 0, &["0", "5", "1m", "0.5m", "1u"]);
    let ff = d.part(K::FlipD, 180.0, 80.0, 0, &["5"]);
    d.wires(&[((v, 0), (ff, 1)), ((ff, 3), (ff, 0))]);
    d.ground(60.0, 240.0, &[(v, 1)]);
    d.probe("reloj", 100.0, 60.0, (v, 0));
    d.probe("Q", 300.0, 80.0, (ff, 2));
    out.push(("Divisor de frecuencia con biestable D", d.done(AnKind::Tran, |a| a.stop = "8m".into())));

    // The bench of the lab: a square wave into an RC, both sides on the oscilloscope.
    let mut d = Draw::new();
    let fg = d.part(K::Generator, 40.0, 110.0, 0, &["2", "1", "1k", "0", "50"]);
    let r = d.part(K::Resistor, 150.0, 50.0, 0, &["1k"]);
    let c = d.part(K::Capacitor, 270.0, 130.0, 1, &["100n"]);
    let osc = d.part(K::Scope, 380.0, 120.0, 0, &[]);
    d.wires(&[((fg, 0), (r, 0)), ((r, 1), (c, 0)), ((osc, 0), (fg, 0)), ((osc, 1), (c, 0))]);
    d.ground(160.0, 260.0, &[(fg, 1), (c, 1)]);
    out.push(("Laboratorio: filtro RC con generador y osciloscopio", d.done(AnKind::Tran, |a| a.stop = "3m".into())));

    // Equivalent resistance with the ohmmeter: 1k + (2k || 2k) = 2k.
    let mut d = Draw::new();
    let mm = d.part(K::Multimeter, 40.0, 40.0, 0, &["5"]);
    let r1 = d.part(K::Resistor, 150.0, 130.0, 0, &["1k"]);
    let r2 = d.part(K::Resistor, 260.0, 190.0, 1, &["2k"]);
    let r3 = d.part(K::Resistor, 340.0, 190.0, 1, &["2k"]);
    d.wires(&[((mm, 0), (r1, 0)), ((r1, 1), (r2, 0)), ((r1, 1), (r3, 0))]);
    d.ground(200.0, 300.0, &[(mm, 1), (r2, 1), (r3, 1)]);
    out.push(("Multímetro: resistencia equivalente", d.done(AnKind::Op, |_| {})));

    // Power in AC: 230 V on 100 Ω + j100 Ω. P = 264.5 W, S = 374 VA, power factor 0.707.
    let mut d = Draw::new();
    let v = d.part(K::Vsine, 40.0, 130.0, 0, &["325.27", "50", "0"]);
    let w = d.part(K::Wattmeter, 130.0, 40.0, 0, &[]);
    let r = d.part(K::Resistor, 270.0, 50.0, 0, &["100"]);
    let l = d.part(K::Inductor, 390.0, 130.0, 1, &["318.31m"]);
    let mm = d.part(K::Multimeter, 470.0, 110.0, 0, &["2"]);
    d.wires(&[((v, 0), (w, 2)), ((w, 3), (r, 0)), ((r, 1), (l, 0)), ((w, 0), (w, 2)), ((mm, 0), (l, 0))]);
    d.ground(250.0, 280.0, &[(v, 1), (l, 1), (w, 1), (mm, 1)]);
    out.push(("Potencia en alterna: vatímetro en una carga RL", d.done(AnKind::Tran, |a| a.stop = "200m".into())));

    // The Bode analyser on a low-pass: the corner is at 1/(2·pi·R·C) = 1.59 kHz.
    let mut d = Draw::new();
    let fg = d.part(K::Generator, 40.0, 110.0, 0, &["1", "5", "1k", "0", "50"]);
    let r = d.part(K::Resistor, 150.0, 50.0, 0, &["1k"]);
    let c = d.part(K::Capacitor, 270.0, 130.0, 1, &["100n"]);
    let ab = d.part(K::BodeMeter, 380.0, 120.0, 0, &[]);
    d.wires(&[((fg, 0), (r, 0)), ((r, 1), (c, 0)), ((ab, 0), (fg, 0)), ((ab, 1), (c, 0))]);
    d.ground(160.0, 260.0, &[(fg, 1), (c, 1)]);
    out.push((
        "Analizador de Bode: paso bajo RC",
        d.done(AnKind::Ac, |a| {
            a.f1 = "10".into();
            a.f2 = "1Meg".into();
        }),
    ));

    // Current divider: 6 mA between 1k and 2k.
    let mut d = Draw::new();
    let i = d.part(K::Idc, 40.0, 100.0, 0, &["6m"]);
    let a1 = d.part(K::Ammeter, 150.0, 40.0, 0, &[]);
    let r1 = d.part(K::Resistor, 220.0, 120.0, 1, &["1k"]);
    let a2 = d.part(K::Ammeter, 310.0, 40.0, 0, &[]);
    let r2 = d.part(K::Resistor, 380.0, 120.0, 1, &["2k"]);
    d.wires(&[((i, 0), (a1, 0)), ((i, 0), (a2, 0)), ((a1, 1), (r1, 0)), ((a2, 1), (r2, 0))]);
    d.ground(210.0, 250.0, &[(i, 1), (r1, 1), (r2, 1)]);
    d.probe("n", 100.0, 10.0, (i, 0));
    out.push(("Divisor de corriente", d.done(AnKind::Op, |_| {})));

    // Node voltages with two sources: Va = 5.5 V, Vb = 3.75 V.
    let mut d = Draw::new();
    let v = d.part(K::Vdc, 40.0, 110.0, 0, &["10"]);
    let r1 = d.part(K::Resistor, 120.0, 60.0, 0, &["1k"]);
    let r2 = d.part(K::Resistor, 210.0, 130.0, 1, &["2k"]);
    let r3 = d.part(K::Resistor, 270.0, 60.0, 0, &["1k"]);
    let r4 = d.part(K::Resistor, 360.0, 130.0, 1, &["1k"]);
    let i = d.part(K::Idc, 440.0, 130.0, 0, &["2m"]);
    d.wires(&[((v, 0), (r1, 0)), ((r1, 1), (r2, 0)), ((r1, 1), (r3, 0)), ((r3, 1), (r4, 0)), ((r3, 1), (i, 0))]);
    d.ground(250.0, 260.0, &[(v, 1), (r2, 1), (r4, 1), (i, 1)]);
    d.probe("a", 230.0, 10.0, (r1, 1));
    d.probe("b", 380.0, 10.0, (r3, 1));
    out.push(("Método de nudos con dos fuentes", d.done(AnKind::Op, |_| {})));

    // RL: the current grows with L/R = 0.1 ms.
    let mut d = Draw::new();
    let v = d.part(K::Vpulse, 40.0, 100.0, 0, &["0", "10", "2m", "1m", "1u"]);
    let r = d.part(K::Resistor, 120.0, 60.0, 0, &["100"]);
    let a = d.part(K::Ammeter, 220.0, 50.0, 0, &[]);
    let l = d.part(K::Inductor, 310.0, 120.0, 1, &["10m"]);
    d.wires(&[((v, 0), (r, 0)), ((r, 1), (a, 0)), ((a, 1), (l, 0))]);
    d.ground(190.0, 250.0, &[(v, 1), (l, 1)]);
    d.probe("vL", 370.0, 60.0, (l, 0));
    out.push(("Circuito RL: transitorio", d.done(AnKind::Tran, |a| a.stop = "2m".into())));

    // Second order: an underdamped RLC answers a step with overshoot.
    let mut d = Draw::new();
    let v = d.part(K::Vpulse, 40.0, 100.0, 0, &["0", "1", "20m", "10m", "1u"]);
    let r = d.part(K::Resistor, 120.0, 60.0, 0, &["20"]);
    let l = d.part(K::Inductor, 220.0, 60.0, 0, &["10m"]);
    let c = d.part(K::Capacitor, 330.0, 120.0, 1, &["1u"]);
    d.wires(&[((v, 0), (r, 0)), ((r, 1), (l, 0)), ((l, 1), (c, 0))]);
    d.ground(190.0, 250.0, &[(v, 1), (c, 1)]);
    d.probe("ent", 100.0, 20.0, (v, 0));
    d.probe("sal", 390.0, 60.0, (c, 0));
    out.push(("Sistema de segundo orden (RLC) al escalón", d.done(AnKind::Tran, |a| a.stop = "5m".into())));

    // The curve of a diode: current against voltage.
    let mut d = Draw::new();
    let v = d.part(K::Vdc, 40.0, 100.0, 0, &["1"]);
    let r = d.part(K::Resistor, 120.0, 60.0, 0, &["10"]);
    let a = d.part(K::Ammeter, 220.0, 50.0, 0, &[]);
    let di = d.part(K::Diode, 310.0, 120.0, 1, &["2.5e-9", "1.75", "100"]);
    d.model(di, "1N4148");
    d.wires(&[((v, 0), (r, 0)), ((r, 1), (a, 0)), ((a, 1), (di, 0))]);
    d.ground(190.0, 250.0, &[(v, 1), (di, 1)]);
    d.probe("d", 370.0, 60.0, (di, 0));
    out.push((
        "Curva característica del diodo (barrido)",
        d.done(AnKind::Dc, |a| {
            a.source = "V1".into();
            a.from = "0".into();
            a.to = "2".into();
        }),
    ));

    // Full-wave bridge with a filter.
    let mut d = Draw::new();
    let v = d.part(K::Vsine, 40.0, 110.0, 0, &["10", "50", "0"]);
    let d1 = d.part(K::Diode, 170.0, 40.0, 0, &[]);
    let d2 = d.part(K::Diode, 170.0, 90.0, 0, &[]);
    let d3 = d.part(K::Diode, 170.0, 190.0, 2, &[]);
    let d4 = d.part(K::Diode, 170.0, 240.0, 2, &[]);
    let c = d.part(K::Capacitor, 330.0, 120.0, 1, &["100u"]);
    let r = d.part(K::Resistor, 410.0, 120.0, 1, &["1k"]);
    // Top of the source to D1 and D3, bottom to D2 and D4; cathodes of D1, D2 are the + rail.
    d.wires(&[
        ((v, 0), (d1, 0)),
        ((v, 0), (d3, 1)),
        ((v, 1), (d2, 0)),
        ((v, 1), (d4, 1)),
        ((d1, 1), (d2, 1)),
        ((d1, 1), (c, 0)),
        ((c, 0), (r, 0)),
        ((d3, 0), (d4, 0)),
    ]);
    d.ground(360.0, 290.0, &[(d4, 0), (c, 1), (r, 1)]);
    d.probe("sal", 470.0, 60.0, (r, 0));
    let diff = d.part(K::ProbeDiff, 100.0, 220.0, 0, &[]);
    if let Some(p) = d.0.part_mut(diff) {
        p.label = "ent".into();
    }
    d.wires(&[((v, 0), (diff, 0)), ((v, 1), (diff, 1))]);
    out.push(("Rectificador en puente con filtro", d.done(AnKind::Tran, |a| a.stop = "60m".into())));

    // A LED and its resistor: about 10 mA from 5 V.
    let mut d = Draw::new();
    let v = d.part(K::Vdc, 40.0, 100.0, 0, &["5"]);
    let r = d.part(K::Resistor, 120.0, 60.0, 0, &["330"]);
    let a = d.part(K::Ammeter, 220.0, 50.0, 0, &[]);
    let led = d.part(K::Led, 310.0, 120.0, 1, &["1e-18", "1.9", "0"]);
    d.model(led, "LED-ROJO");
    d.wires(&[((v, 0), (r, 0)), ((r, 1), (a, 0)), ((a, 1), (led, 0))]);
    d.ground(190.0, 250.0, &[(v, 1), (led, 1)]);
    d.probe("led", 370.0, 60.0, (led, 0));
    out.push(("LED con resistencia limitadora", d.done(AnKind::Op, |_| {})));

    // A transistor as a switch, bipolar and MOSFET.
    for mos in [false, true] {
        let mut d = Draw::new();
        let vin = d.part(K::Vpulse, 40.0, 200.0, 0, &["0", "5", "1m", "0.5m", "1u"]);
        let rb = d.part(K::Resistor, 160.0, 190.0, 0, &[if mos { "100" } else { "10k" }]);
        let q = if mos { d.part(K::Nmos, 300.0, 170.0, 0, &["0.09", "2.1", "0"]) } else { d.part(K::Npn, 300.0, 170.0, 0, &["100", "1e-14", "1"]) };
        let load = d.part(K::Resistor, 320.0, 20.0, 1, &[if mos { "100" } else { "220" }]);
        let vcc = d.part(K::Vdc, 440.0, 80.0, 0, &[if mos { "12" } else { "5" }]);
        d.wires(&[((vin, 0), (rb, 0)), ((rb, 1), (q, 1)), ((vcc, 0), (load, 0))]);
        if mos {
            d.model(q, "2N7000");
            d.wire((load, 1), (q, 0));
        } else {
            let led = d.part(K::Led, 320.0, 95.0, 1, &["1e-18", "1.9", "0"]);
            d.model(led, "LED-ROJO");
            d.wires(&[((load, 1), (led, 0)), ((led, 1), (q, 0))]);
        }
        d.ground(320.0, 300.0, &[(q, 2), (vin, 1), (vcc, 1)]);
        d.probe("ent", 100.0, 140.0, (vin, 0));
        d.probe("sal", 400.0, 180.0, (q, 0));
        out.push((
            if mos { "MOSFET como interruptor" } else { "Transistor en conmutación (con LED)" },
            d.done(AnKind::Tran, |a| a.stop = "3m".into()),
        ));
    }

    // Non-inverting amplifier, ideal and with a real amplifier's bandwidth.
    for real in [false, true] {
        let mut d = Draw::new();
        let vin = d.part(K::Vsine, 40.0, 170.0, 0, &["0.5", "1k", "0"]);
        let u = d.part(K::OpAmp, 250.0, 100.0, 0, if real { &["2e5", "13.5", "3e6"] } else { &["100k", "13", "0"] });
        let r1 = d.part(K::Resistor, 150.0, 110.0, 0, &["1k"]);
        let r2 = d.part(K::Resistor, 260.0, 40.0, 0, &["10k"]);
        if real {
            d.model(u, "TL081");
        }
        d.wires(&[((vin, 0), (u, 1)), ((r2, 0), (u, 0)), ((r2, 1), (u, 2)), ((r1, 1), (u, 0))]);
        d.ground(40.0, 290.0, &[(vin, 1)]);
        // R1 goes from the inverting input to ground.
        d.ground(90.0, 150.0, &[(r1, 0)]);
        d.probe("ent", 100.0, 210.0, (vin, 0));
        d.probe("sal", 390.0, 130.0, (u, 2));
        if real {
            out.push((
                "Operacional real: ganancia y ancho de banda",
                d.done(AnKind::Ac, |a| {
                    a.f1 = "100".into();
                    a.f2 = "10Meg".into();
                }),
            ));
        } else {
            out.push(("Amplificador no inversor (ganancia 11)", d.done(AnKind::Tran, |a| a.stop = "3m".into())));
        }
    }

    // Inverting summer: −(v1 + v2).
    let mut d = Draw::new();
    let v1 = d.part(K::Vsine, 40.0, 30.0, 0, &["1", "1k", "0"]);
    let v2 = d.part(K::Vdc, 40.0, 170.0, 0, &["1"]);
    let r1 = d.part(K::Resistor, 150.0, 70.0, 0, &["10k"]);
    let r2 = d.part(K::Resistor, 150.0, 130.0, 0, &["10k"]);
    let u = d.part(K::OpAmp, 310.0, 100.0, 0, &[]);
    let rf = d.part(K::Resistor, 320.0, 40.0, 0, &["10k"]);
    d.wires(&[((v1, 0), (r1, 0)), ((v2, 0), (r2, 0)), ((r1, 1), (u, 0)), ((r2, 1), (u, 0)), ((rf, 0), (u, 0)), ((rf, 1), (u, 2))]);
    d.ground(200.0, 290.0, &[(v1, 1), (v2, 1), (u, 1)]);
    d.probe("sal", 450.0, 130.0, (u, 2));
    out.push(("Sumador inversor", d.done(AnKind::Tran, |a| a.stop = "3m".into())));

    // Integrator: a square wave in, a triangle out.
    let mut d = Draw::new();
    let vin = d.part(K::Vpulse, 40.0, 150.0, 0, &["-1", "1", "1m", "0.5m", "1u"]);
    let r = d.part(K::Resistor, 140.0, 110.0, 0, &["10k"]);
    let u = d.part(K::OpAmp, 290.0, 100.0, 0, &[]);
    let c = d.part(K::Capacitor, 300.0, 40.0, 0, &["10n"]);
    let rp = d.part(K::Resistor, 300.0, -10.0, 0, &["1Meg"]);
    d.wires(&[((vin, 0), (r, 0)), ((r, 1), (u, 0)), ((c, 0), (u, 0)), ((c, 1), (u, 2)), ((rp, 0), (c, 0)), ((rp, 1), (c, 1))]);
    d.ground(200.0, 290.0, &[(vin, 1), (u, 1)]);
    d.probe("ent", 100.0, 80.0, (vin, 0));
    d.probe("sal", 430.0, 130.0, (u, 2));
    out.push(("Integrador (de cuadrada a triangular)", d.done(AnKind::Tran, |a| a.stop = "10m".into())));

    // Comparator with hysteresis: thresholds at ±13·10k/110k = ±1.18 V.
    let mut d = Draw::new();
    let vin = d.part(K::Vtri, 40.0, 110.0, 0, &["5", "100", "0"]);
    let u = d.part(K::OpAmp, 250.0, 100.0, 0, &[]);
    let r1 = d.part(K::Resistor, 190.0, 190.0, 1, &["10k"]);
    let r2 = d.part(K::Resistor, 270.0, 210.0, 0, &["100k"]);
    d.wires(&[((vin, 0), (u, 0)), ((r1, 0), (u, 1)), ((r2, 0), (u, 1)), ((r2, 1), (u, 2))]);
    d.ground(130.0, 300.0, &[(vin, 1), (r1, 1)]);
    d.probe("ent", 100.0, 60.0, (vin, 0));
    d.probe("sal", 390.0, 130.0, (u, 2));
    out.push(("Comparador con histéresis (Schmitt)", d.done(AnKind::Tran, |a| a.stop = "20m".into())));

    // First-order active low-pass: corner at 1/(2π·10k·10n) = 1.59 kHz.
    let mut d = Draw::new();
    let vin = d.part(K::Vsine, 40.0, 150.0, 0, &["1", "1k", "0"]);
    let r = d.part(K::Resistor, 140.0, 110.0, 0, &["10k"]);
    let u = d.part(K::OpAmp, 290.0, 100.0, 0, &[]);
    let c = d.part(K::Capacitor, 300.0, 40.0, 0, &["10n"]);
    let rf = d.part(K::Resistor, 300.0, -10.0, 0, &["10k"]);
    d.wires(&[((vin, 0), (r, 0)), ((r, 1), (u, 0)), ((c, 0), (u, 0)), ((c, 1), (u, 2)), ((rf, 0), (c, 0)), ((rf, 1), (c, 1))]);
    d.ground(200.0, 290.0, &[(vin, 1), (u, 1)]);
    d.probe("sal", 430.0, 130.0, (u, 2));
    out.push((
        "Filtro activo paso bajo",
        d.done(AnKind::Ac, |a| {
            a.f1 = "10".into();
            a.f2 = "100k".into();
        }),
    ));

    // Class B output stage: the crossover distortion shows around zero.
    let mut d = Draw::new();
    let vin = d.part(K::Vsine, 40.0, 150.0, 0, &["3", "1k", "0"]);
    let q1 = d.part(K::Npn, 260.0, 70.0, 0, &["100", "1e-14", "1"]);
    let q2 = d.part(K::Pnp, 280.0, 200.0, 2, &["100", "1e-14", "1"]);
    let rl = d.part(K::Resistor, 380.0, 160.0, 1, &["100"]);
    let vp = d.part(K::Vdc, 480.0, 20.0, 0, &["12"]);
    let vn = d.part(K::Vdc, 480.0, 220.0, 0, &["12"]);
    d.wires(&[((vin, 0), (q1, 1)), ((vin, 0), (q2, 1)), ((q1, 2), (q2, 2)), ((q1, 2), (rl, 0)), ((vp, 0), (q1, 0)), ((vn, 1), (q2, 0))]);
    d.ground(390.0, 320.0, &[(vin, 1), (rl, 1)]);
    let g = d.part(K::Ground, 560.0, 140.0, 0, &[]);
    d.wires(&[((vp, 1), (g, 0)), ((vn, 0), (g, 0))]);
    d.probe("ent", 100.0, 100.0, (vin, 0));
    d.probe("sal", 430.0, 110.0, (rl, 0));
    out.push(("Etapa de salida en clase B (distorsión de cruce)", d.done(AnKind::Tran, |a| a.stop = "2m".into())));

    // A transformer on its own: 10:1.
    let mut d = Draw::new();
    let v = d.part(K::Vsine, 40.0, 110.0, 0, &["325", "50", "0"]);
    let t = d.part(K::Transformer, 150.0, 100.0, 0, &["10", "100m", "0.999"]);
    let rl = d.part(K::Resistor, 280.0, 110.0, 1, &["100"]);
    d.wires(&[((v, 0), (t, 0)), ((v, 1), (t, 1)), ((t, 2), (rl, 0)), ((t, 3), (rl, 1))]);
    d.ground(50.0, 250.0, &[(v, 1)]);
    d.ground(280.0, 250.0, &[(t, 3)]);
    d.probe("prim", 100.0, 50.0, (v, 0));
    d.probe("sec", 340.0, 80.0, (rl, 0));
    out.push(("Transformador: relación de transformación", d.done(AnKind::Tran, |a| a.stop = "60m".into())));

    // Phase-lead network: +56° at 528 Hz.
    let mut d = Draw::new();
    let v = d.part(K::Vsine, 40.0, 100.0, 0, &["1", "500", "0"]);
    let r1 = d.part(K::Resistor, 150.0, 30.0, 0, &["10k"]);
    let c = d.part(K::Capacitor, 150.0, 90.0, 0, &["100n"]);
    let r2 = d.part(K::Resistor, 290.0, 130.0, 1, &["1k"]);
    d.wires(&[((v, 0), (r1, 0)), ((v, 0), (c, 0)), ((r1, 1), (c, 1)), ((c, 1), (r2, 0))]);
    d.ground(190.0, 260.0, &[(v, 1), (r2, 1)]);
    d.probe("sal", 350.0, 80.0, (r2, 0));
    out.push((
        "Red de adelanto de fase",
        d.done(AnKind::Ac, |a| {
            a.f1 = "1".into();
            a.f2 = "100k".into();
        }),
    ));
    out
}
