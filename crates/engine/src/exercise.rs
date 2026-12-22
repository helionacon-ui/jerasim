//! Exercises that correct themselves: a circuit of the examples with other values each time,
//! questions about it, and the answers worked out by the simulator itself.

use crate::analog::parse_value;
use crate::circuit::{Kind, Sim};
use crate::logic::Val;
use crate::schematic::{AnKind, Output, PartKind};
use crate::{Project, Tool};

/// Where the right answer comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// A line of the operating point by its name («V(a)», «I(R1)», «P(R2)»), times a factor.
    Op(&'static str, f64),
    /// The Thévenin voltage, the Thévenin resistance and the Norton current seen from the
    /// first differential probe of the circuit.
    Vth,
    Rth,
    Norton,
    /// The maximum power a load can draw, Vth² / (4·Rth).
    MaxPower,
    /// Digital: the number of groups of the minimal cover, grouping the ones (sum of products)
    /// or the zeros (product of sums).
    KmapGroups {
        pos: bool,
    },
    /// Digital: the decimal value of the counter after this many clock edges from reset.
    State {
        clocks: u32,
    },
}

/// What kind of exercise it is, which decides how its circuit and its answers are made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExKind {
    /// An analog schematic: built from an example, with some part values changed each time.
    Analog,
    /// A Karnaugh map of this many variables, filled at random each time.
    Karnaugh { vars: usize },
    /// A counter circuit (from an example) with its modulo changed each time.
    Counter,
}

pub struct Question {
    pub text: &'static str,
    pub unit: &'static str,
    pub ask: Ask,
    /// How far off an answer may be and still count: 0.02 is 2 %.
    pub tolerance: f64,
}

pub struct Exercise {
    pub name: &'static str,
    pub subject: &'static str,
    pub kind: ExKind,
    pub statement: &'static str,
    /// The example it is built on (the start of its name).
    pub example: &'static str,
    /// Parts whose first value changes from one try to the next, with the values to pick from.
    pub vary: &'static [(&'static str, &'static [&'static str])],
    pub questions: &'static [Question],
}

const fn q(text: &'static str, unit: &'static str, ask: Ask) -> Question {
    Question { text, unit, ask, tolerance: 0.02 }
}

const R: &[&str] = &["1k", "1.5k", "2.2k", "3.3k", "4.7k", "10k"];

pub const EXERCISES: &[Exercise] = &[
    Exercise {
        name: "Divisor de tensión",
        subject: "Análisis de circuitos",
        kind: ExKind::Analog,
        statement: "Dos resistencias en serie con una fuente. Calcula la tensión de salida (en R2), la corriente que circula y la potencia que disipa R2.",
        example: "Divisor de tensión",
        vary: &[("V1", &["5", "9", "10", "12", "24"]), ("R1", R), ("R2", R)],
        questions: &[
            q("Tensión de salida", "V", Ask::Op("V(sal)", 1.0)),
            q("Corriente", "A", Ask::Op("I(R1)", 1.0)),
            q("Potencia en R2", "W", Ask::Op("P(R2)", 1.0)),
        ],
    },
    Exercise {
        name: "Divisor de corriente",
        subject: "Análisis de circuitos",
        kind: ExKind::Analog,
        statement: "Una fuente de corriente alimenta dos resistencias en paralelo. Calcula la corriente por cada una y la tensión del nudo.",
        example: "Divisor de corriente",
        vary: &[("I1", &["3m", "6m", "10m", "20m"]), ("R1", R), ("R2", R)],
        questions: &[
            q("Corriente por R1", "A", Ask::Op("I(R1)", 1.0)),
            q("Corriente por R2", "A", Ask::Op("I(R2)", 1.0)),
            q("Tensión del nudo", "V", Ask::Op("V(n)", 1.0)),
        ],
    },
    Exercise {
        name: "Resistencia equivalente",
        subject: "Análisis de circuitos",
        kind: ExKind::Analog,
        statement: "R1 está en serie con el paralelo de R2 y R3. Calcula la resistencia que mide el multímetro.",
        example: "Multímetro: resistencia equivalente",
        vary: &[("R1", R), ("R2", R), ("R3", R)],
        questions: &[q("Resistencia equivalente", "Ω", Ask::Op("V(MM1)", 1000.0))],
    },
    Exercise {
        name: "Método de nudos",
        subject: "Análisis de circuitos",
        kind: ExKind::Analog,
        statement: "Plantea las ecuaciones de los nudos a y b y resuélvelas. Con «Pasos del cálculo» puedes comparar tus ecuaciones con las de la app.",
        example: "Método de nudos",
        vary: &[("V1", &["5", "10", "12"]), ("R2", R), ("R4", R), ("I1", &["1m", "2m", "3m", "5m"])],
        questions: &[q("Tensión del nudo a", "V", Ask::Op("V(a)", 1.0)), q("Tensión del nudo b", "V", Ask::Op("V(b)", 1.0))],
    },
    Exercise {
        name: "Thévenin de un puente",
        subject: "Análisis de circuitos",
        kind: ExKind::Analog,
        statement: "Halla el equivalente Thévenin del puente visto desde los puntos de la sonda «ab» (el + a la izquierda), y la corriente de Norton.",
        example: "Equivalente Thévenin",
        vary: &[("V1", &["5", "10", "12"]), ("R1", R), ("R2", R), ("R3", R), ("R4", R)],
        questions: &[
            q("Tensión de Thévenin", "V", Ask::Vth),
            q("Resistencia de Thévenin", "Ω", Ask::Rth),
            q("Corriente de Norton", "A", Ask::Norton),
        ],
    },
    Exercise {
        name: "Máxima transferencia de potencia",
        subject: "Análisis de circuitos",
        kind: ExKind::Analog,
        statement: "Visto desde la sonda «ab» del puente, ¿qué resistencia de carga recibe la máxima potencia y cuánta es? Con «Thévenin» en la barra puedes comprobar el equivalente.",
        example: "Equivalente Thévenin",
        vary: &[("V1", &["5", "10", "12"]), ("R1", R), ("R2", R), ("R3", R), ("R4", R)],
        questions: &[q("Resistencia de carga óptima", "Ω", Ask::Rth), q("Potencia máxima en la carga", "W", Ask::MaxPower)],
    },
    Exercise {
        name: "LED con su resistencia",
        subject: "Fundamentos de electrónica industrial",
        kind: ExKind::Analog,
        statement: "Calcula la corriente por el LED tomando 1,8 V de caída en él. Se da por buena con un 10 % de margen, porque el LED de la app no cae 1,8 V exactos.",
        example: "LED con resistencia",
        vary: &[("V1", &["5", "9", "12"]), ("R1", &["220", "330", "470", "680", "1k"])],
        questions: &[Question { text: "Corriente por el LED", unit: "A", ask: Ask::Op("I(R1)", 1.0), tolerance: 0.1 }],
    },
    Exercise {
        name: "Simplificación por Karnaugh",
        subject: "Electrónica digital",
        kind: ExKind::Karnaugh { vars: 4 },
        statement: "Simplifica la función del mapa y cuenta los grupos de la expresión mínima. No cambies el mapa; «Ver solución» da la expresión y, en la página, «Montar circuito» la lleva a un esquema.",
        example: "",
        vary: &[],
        questions: &[
            q("Grupos de la suma de productos (agrupando unos)", "", Ask::KmapGroups { pos: false }),
            q("Grupos del producto de sumas (agrupando ceros)", "", Ask::KmapGroups { pos: true }),
        ],
    },
    Exercise {
        name: "Regulador con Zener",
        subject: "Fundamentos de electrónica industrial",
        kind: ExKind::Analog,
        statement: "Un diodo Zener estabiliza la tensión en la carga R2. Calcula la tensión de salida y la corriente por R1. El Zener de la app no cae su tensión nominal exacta, así que se da por buena con un margen.",
        example: "Regulador con Zener",
        vary: &[("V1", &["9", "12", "15", "18"]), ("R1", &["220", "330", "470", "680"]), ("R2", R)],
        questions: &[
            Question { text: "Tensión de salida", unit: "V", ask: Ask::Op("V(sal)", 1.0), tolerance: 0.06 },
            Question { text: "Corriente por R1", unit: "A", ask: Ask::Op("I(R1)", 1.0), tolerance: 0.06 },
        ],
    },
    Exercise {
        name: "Punto de trabajo del emisor común",
        subject: "Electrónica analógica",
        kind: ExKind::Analog,
        statement: "Halla el punto de trabajo del amplificador en emisor común: la tensión del colector (la salida) y la corriente de colector (por R3). En continua, los condensadores de acoplo no cuentan.",
        example: "Amplificador en emisor común",
        vary: &[
            ("R1", &["33k", "47k", "68k", "100k"]),
            ("R2", &["6.8k", "10k", "12k", "15k"]),
            ("R3", &["1.5k", "2.2k", "3.3k", "4.7k"]),
            ("R4", &["470", "680", "1k"]),
        ],
        questions: &[
            Question { text: "Tensión del colector", unit: "V", ask: Ask::Op("V(sal)", 1.0), tolerance: 0.06 },
            Question { text: "Corriente de colector", unit: "A", ask: Ask::Op("I(R3)", 1.0), tolerance: 0.06 },
        ],
    },
    Exercise {
        name: "Contador de módulo",
        subject: "Electrónica digital",
        kind: ExKind::Counter,
        statement: "El contador va de 0 a LIM y vuelve a 0 (módulo LIM+1). Mira el valor de LIM en el esquema (la pieza «Número»). Partiendo de 0, ¿qué valor marca tras 9 flancos de reloj?",
        example: "Contador de módulo ajustable",
        vary: &[],
        questions: &[q("Valor tras 9 flancos de reloj", "", Ask::State { clocks: 9 })],
    },
];

impl Exercise {
    /// The circuit to work on; `seed` picks the values, so each try is a different problem.
    pub fn project(&self, seed: u32) -> Option<Project> {
        // A small generator of its own, so the same seed gives the same problem anywhere.
        let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(0x9E37_79B9);
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state >> 16
        };
        match self.kind {
            ExKind::Analog => {
                let mut p = crate::examples().into_iter().map(|e| e.1).find(|p| p.name.starts_with(self.example))?;
                p.name = format!("Ejercicio: {}", self.name);
                p.analog.analysis.kind = AnKind::Op;
                // The notes of the example may give the way away.
                p.analog.parts.retain(|x| x.kind != PartKind::Text);
                for (label, values) in self.vary {
                    let pick = values[next() as usize % values.len()];
                    if let Some(part) = p.analog.parts.iter_mut().find(|x| x.label == *label)
                        && let Some(first) = part.params.first_mut()
                    {
                        *first = pick.to_string();
                    }
                }
                Some(p)
            }
            ExKind::Karnaugh { vars } => {
                let mut doc = crate::KmapDoc::new(vars);
                let n = doc.cells.len();
                // Fill at random, but reject the trivial ones so the exercise is worth doing.
                for _ in 0..200 {
                    for cell in doc.cells.iter_mut() {
                        *cell = match next() % 10 {
                            0 => Val::X,
                            1..=5 => Val::One,
                            _ => Val::Zero,
                        };
                    }
                    let ones = doc.cells.iter().filter(|c| **c == Val::One).count();
                    let zeros = doc.cells.iter().filter(|c| **c == Val::Zero).count();
                    if ones >= 4 && zeros >= 4 && n - ones - zeros <= 3 {
                        break;
                    }
                }
                Some(Project { name: format!("Ejercicio: {}", self.name), tool: Tool::Kmap, kmap: doc, ..Default::default() })
            }
            ExKind::Counter => {
                let mut p = crate::examples().into_iter().map(|e| e.1).find(|p| p.name.starts_with(self.example))?;
                p.name = format!("Ejercicio: {}", self.name);
                let lim = [5u32, 6, 7, 8, 10, 12][next() as usize % 6];
                if let Some(c) = p.circuit.comps.iter_mut().find(|x| x.label == "LIM") {
                    c.mem = vec![lim];
                }
                Some(p)
            }
        }
    }

    /// The right answer to each question, for the exercise as it is now.
    pub fn answers(&self, project: &Project) -> Result<Vec<f64>, String> {
        // The analog operating point, worked out once if any question needs it.
        let lines = if self.questions.iter().any(|q| matches!(q.ask, Ask::Op(..) | Ask::Vth | Ask::Rth | Ask::Norton)) {
            let mut op = project.analog.clone();
            op.analysis.kind = AnKind::Op;
            op.analysis.step_part.clear();
            match op.run()? {
                Output::Op { lines, .. } => lines,
                _ => return Err("no se pudo calcular el punto de trabajo".into()),
            }
        } else {
            Vec::new()
        };
        let thevenin = || {
            let probe = project.analog.parts.iter().find(|p| p.kind == PartKind::ProbeDiff).ok_or("falta la sonda diferencial")?;
            project.analog.thevenin_values((probe.id, 0), (probe.id, 1))
        };
        let kmap_groups = |pos: bool| {
            let (ones, zeros, dc) = crate::logic::split(&project.kmap.cells);
            crate::logic::minimize(project.kmap.vars.len(), if pos { &zeros } else { &ones }, &dc).len() as f64
        };
        let counter_state = |clocks: u32| -> Result<f64, String> {
            let c = &project.circuit;
            let idx = c
                .comps
                .iter()
                .position(|x| matches!(x.kind, Kind::CountBus(_) | Kind::Counter(_) | Kind::RegBus(_) | Kind::UpDown(_)))
                .ok_or("el circuito no tiene un contador")?;
            let mut sim = Sim::new(c);
            for _ in 0..clocks * 2 {
                sim.step(c);
            }
            Ok(sim.state(idx) as f64)
        };
        self.questions
            .iter()
            .map(|question| match question.ask {
                Ask::Op(name, factor) => {
                    let line = lines.iter().find(|l| l.0 == name).ok_or_else(|| format!("el circuito ya no tiene «{name}»"))?;
                    parse_value(&line.1.replace(' ', "")).map(|v| v * factor).ok_or_else(|| format!("no se entiende «{}»", line.1))
                }
                Ask::Vth => thevenin().map(|t| t.0),
                Ask::Rth => thevenin().map(|t| t.1),
                Ask::Norton => thevenin().map(|t| t.0 / t.1),
                Ask::MaxPower => thevenin().map(|t| t.0 * t.0 / (4.0 * t.1)),
                Ask::KmapGroups { pos } => Ok(kmap_groups(pos)),
                Ask::State { clocks } => counter_state(clocks),
            })
            .collect()
    }
}

/// Whether an answer as the student wrote it («4.7k», «2,5m») is right: None when it is not a
/// number at all.
pub fn check(given: &str, right: f64, tolerance: f64) -> Option<bool> {
    let v = parse_value(given.trim())?;
    Some((v - right).abs() <= tolerance * right.abs() + 1e-12)
}
