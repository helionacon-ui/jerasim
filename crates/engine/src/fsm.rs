//! Finite-state machines (Moore and Mealy): their table, running an input sequence through them,
//! reducing equivalent states and the whole design down to flip-flop equations and a circuit.

use crate::circuit::{Circuit, Kind as Part};
use crate::logic::{self, Implicant, bits_text};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Kind {
    /// The outputs belong to the states.
    #[default]
    Moore,
    /// The outputs belong to the transitions.
    Mealy,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub name: String,
    /// Moore: one digit per output (`-` for «don't care»).
    #[serde(default)]
    pub output: String,
    pub pos: [f32; 2],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub from: usize,
    pub to: usize,
    /// One digit per input, the first input first; `-` matches both values.
    pub input: String,
    /// Mealy: one digit per output.
    #[serde(default)]
    pub output: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fsm {
    pub kind: Kind,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub states: Vec<State>,
    pub transitions: Vec<Transition>,
    #[serde(default)]
    pub initial: usize,
}

impl Default for Fsm {
    fn default() -> Self {
        Fsm { kind: Kind::Moore, inputs: vec!["X".into()], outputs: vec!["Z".into()], states: Vec::new(), transitions: Vec::new(), initial: 0 }
    }
}

fn matches(pattern: &str, bits: u32, n: usize) -> bool {
    let chars: Vec<char> = pattern.chars().collect();
    (0..n).all(|i| match chars.get(i) {
        Some('0') => bits >> (n - 1 - i) & 1 == 0,
        Some('1') => bits >> (n - 1 - i) & 1 == 1,
        _ => true,
    })
}

/// One row of a run: where the machine was, what came in, what it gave and where it went.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub state: usize,
    pub input: u32,
    pub output: String,
    pub next: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Encoding {
    #[default]
    Binary,
    Gray,
    OneHot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FlipFlop {
    #[default]
    D,
    Jk,
    T,
}

/// One minimised function of the design, with what is needed to draw its Karnaugh map.
#[derive(Clone, Debug, PartialEq)]
pub struct Equation {
    pub name: String,
    pub vars: Vec<String>,
    pub ones: Vec<u32>,
    pub dc: Vec<u32>,
    pub groups: Vec<Implicant>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Synthesis {
    pub encoding: Encoding,
    pub flip_flop: FlipFlop,
    /// The names of the state bits, most significant first (Q1, Q0).
    pub bits: Vec<String>,
    /// The code of each state.
    pub codes: Vec<u32>,
    /// The flip-flop inputs first (D1, D0 or J1, K1…), then the outputs.
    pub equations: Vec<Equation>,
}

impl Fsm {
    pub fn add_state(&mut self, pos: [f32; 2]) -> usize {
        let mut k = self.states.len();
        while self.states.iter().any(|s| s.name == format!("S{k}")) {
            k += 1;
        }
        let output = if self.kind == Kind::Moore { "0".repeat(self.outputs.len()) } else { String::new() };
        self.states.push(State { name: format!("S{k}"), output, pos });
        self.states.len() - 1
    }

    pub fn remove_state(&mut self, i: usize) {
        if i >= self.states.len() {
            return;
        }
        self.states.remove(i);
        self.transitions.retain(|t| t.from != i && t.to != i);
        for t in &mut self.transitions {
            if t.from > i {
                t.from -= 1;
            }
            if t.to > i {
                t.to -= 1;
            }
        }
        if self.initial >= self.states.len() || self.initial == i {
            self.initial = 0;
        } else if self.initial > i {
            self.initial -= 1;
        }
    }

    /// How many combinations the inputs have.
    pub fn combos(&self) -> u32 {
        1 << self.inputs.len()
    }

    /// Where the machine goes from `state` with these inputs, and the output it gives meanwhile.
    pub fn next(&self, state: usize, input: u32) -> Option<(usize, String)> {
        let t = self.transitions.iter().find(|t| t.from == state && matches(&t.input, input, self.inputs.len()))?;
        let out = match self.kind {
            Kind::Moore => self.states.get(state)?.output.clone(),
            Kind::Mealy => t.output.clone(),
        };
        Some((t.to, self.pad(&out)))
    }

    fn pad(&self, out: &str) -> String {
        let mut s: String = out.chars().filter(|c| matches!(c, '0' | '1' | '-')).take(self.outputs.len()).collect();
        while s.chars().count() < self.outputs.len() {
            s.push('-');
        }
        s
    }

    /// The state table: for each state, for each combination of inputs, (next state, output).
    pub fn table(&self) -> Vec<Vec<Option<(usize, String)>>> {
        (0..self.states.len()).map(|s| (0..self.combos()).map(|i| self.next(s, i)).collect()).collect()
    }

    /// What is wrong or missing, in words for the user. Empty when the machine is complete.
    pub fn check(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.states.is_empty() {
            out.push("No hay estados: toca el lienzo para añadir el primero.".to_string());
            return out;
        }
        let n = self.inputs.len();
        for (s, st) in self.states.iter().enumerate() {
            for i in 0..self.combos() {
                let hits = self.transitions.iter().filter(|t| t.from == s && matches(&t.input, i, n)).count();
                let entrada = if n == 0 { String::new() } else { format!(" con entrada {}", bits_text(i, n)) };
                if hits == 0 {
                    out.push(format!("{}: falta la transición{entrada}.", st.name));
                } else if hits > 1 {
                    out.push(format!("{}: hay {hits} transiciones{entrada} (debe haber una).", st.name));
                }
            }
        }
        out
    }

    /// Runs a sequence of inputs from the initial state. Stops where a transition is missing.
    pub fn run(&self, inputs: &[u32]) -> Vec<Step> {
        let mut steps = Vec::new();
        let mut state = self.initial;
        for &input in inputs {
            let Some((next, output)) = self.next(state, input) else { break };
            steps.push(Step { state, input, output, next });
            state = next;
        }
        steps
    }

    /// The same behaviour as a Mealy machine: each transition gives the output of the state it
    /// reaches (so the output comes one clock earlier than in the Moore machine).
    pub fn to_mealy(&self) -> Fsm {
        let mut m = self.clone();
        if self.kind == Kind::Moore {
            m.kind = Kind::Mealy;
            for t in &mut m.transitions {
                t.output = self.states.get(t.to).map(|s| s.output.clone()).unwrap_or_default();
            }
            for s in &mut m.states {
                s.output.clear();
            }
        }
        m
    }

    /// The same behaviour as a Moore machine: a state for each (state, output on arrival) pair
    /// that occurs.
    pub fn to_moore(&self) -> Fsm {
        if self.kind == Kind::Moore {
            return self.clone();
        }
        let mut pairs: Vec<(usize, String)> = Vec::new();
        let initial_out = "0".repeat(self.outputs.len());
        pairs.push((self.initial, initial_out));
        for t in &self.transitions {
            let p = (t.to, self.pad(&t.output));
            if !pairs.contains(&p) {
                pairs.push(p);
            }
        }
        // The initial pair is dropped again if the initial state is also reached with that output
        // through another entry (it is already the first one, so nothing to do).
        let mut m = Fsm {
            kind: Kind::Moore,
            inputs: self.inputs.clone(),
            outputs: self.outputs.clone(),
            states: Vec::new(),
            transitions: Vec::new(),
            initial: 0,
        };
        let per_state = |s: usize| pairs.iter().filter(|p| p.0 == s).count();
        for (k, (s, out)) in pairs.iter().enumerate() {
            let base = &self.states[*s];
            let nth = pairs[..k].iter().filter(|p| p.0 == *s).count();
            let name = if per_state(*s) > 1 { format!("{}{}", base.name, (b'a' + nth as u8) as char) } else { base.name.clone() };
            m.states.push(State { name, output: out.clone(), pos: [base.pos[0] + 46.0 * nth as f32, base.pos[1] + 70.0 * nth as f32] });
        }
        for (k, (s, _)) in pairs.iter().enumerate() {
            for t in self.transitions.iter().filter(|t| t.from == *s) {
                let target = (t.to, self.pad(&t.output));
                if let Some(to) = pairs.iter().position(|p| *p == target) {
                    m.transitions.push(Transition { from: k, to, input: t.input.clone(), output: String::new() });
                }
            }
        }
        m
    }

    /// Joins the states that cannot be told apart from outside. Returns the smaller machine and,
    /// for each old state, the new one it became.
    pub fn reduce(&self) -> (Fsm, Vec<usize>) {
        let n = self.states.len();
        let table = self.table();
        // Start: states with the same outputs.
        let signature = |s: usize| -> Vec<String> {
            match self.kind {
                Kind::Moore => vec![self.pad(&self.states[s].output)],
                Kind::Mealy => table[s].iter().map(|c| c.as_ref().map(|x| x.1.clone()).unwrap_or_default()).collect(),
            }
        };
        let mut class: Vec<usize> = Vec::with_capacity(n);
        let mut seen: Vec<Vec<String>> = Vec::new();
        for s in 0..n {
            let sig = signature(s);
            let k = seen.iter().position(|x| *x == sig).unwrap_or_else(|| {
                seen.push(sig);
                seen.len() - 1
            });
            class.push(k);
        }
        // Refine: same class and, for every input, next states in the same class.
        loop {
            let mut next_class: Vec<usize> = Vec::with_capacity(n);
            let mut keys: Vec<(usize, Vec<Option<usize>>)> = Vec::new();
            for s in 0..n {
                let key = (class[s], table[s].iter().map(|c| c.as_ref().map(|x| class[x.0])).collect::<Vec<_>>());
                let k = keys.iter().position(|x| *x == key).unwrap_or_else(|| {
                    keys.push(key);
                    keys.len() - 1
                });
                next_class.push(k);
            }
            let done = keys.len() == class.iter().copied().max().map_or(0, |m| m + 1);
            class = next_class;
            if done {
                break;
            }
        }
        let count = class.iter().copied().max().map_or(0, |m| m + 1);
        let mut m = Fsm {
            kind: self.kind,
            inputs: self.inputs.clone(),
            outputs: self.outputs.clone(),
            states: Vec::new(),
            transitions: Vec::new(),
            initial: 0,
        };
        for k in 0..count {
            let first = class.iter().position(|&c| c == k).unwrap_or(0);
            m.states.push(self.states[first].clone());
            for t in self.transitions.iter().filter(|t| t.from == first) {
                m.transitions.push(Transition { from: k, to: class[t.to], input: t.input.clone(), output: t.output.clone() });
            }
        }
        m.initial = class.get(self.initial).copied().unwrap_or(0);
        (m, class)
    }

    /// The design: state codes, and the minimised equation of every flip-flop input and output.
    pub fn synthesize(&self, encoding: Encoding, flip_flop: FlipFlop) -> Result<Synthesis, String> {
        let n = self.states.len();
        if n == 0 {
            return Err("no hay estados".into());
        }
        let nb = match encoding {
            Encoding::OneHot => n,
            _ => (usize::BITS - (n - 1).leading_zeros()).max(1) as usize,
        };
        let k = self.inputs.len();
        if nb + k > 10 {
            return Err(format!("demasiadas variables ({} bits de estado + {k} entradas; el máximo es 10)", nb));
        }
        let codes: Vec<u32> = (0..n)
            .map(|s| match encoding {
                Encoding::Binary => s as u32,
                Encoding::Gray => logic::gray(s) as u32,
                Encoding::OneHot => 1 << s,
            })
            .collect();
        let bits: Vec<String> = (0..nb).rev().map(|b| format!("Q{b}")).collect();
        let mut vars = bits.clone();
        vars.extend(self.inputs.iter().cloned());
        let total = nb + k;

        // For each (state code, inputs): the next code and the outputs, when they are defined.
        let mut rows: Vec<Option<(u32, u32, String)>> = Vec::with_capacity(1 << total);
        for m in 0..1u32 << total {
            let (code, input) = (m >> k, m & ((1 << k) - 1));
            let row = codes.iter().position(|&c| c == code).and_then(|s| self.next(s, input).map(|(to, out)| (code, codes[to], out)));
            rows.push(row);
        }
        let equation = |name: String, vars: &[String], cell: &dyn Fn(u32) -> Option<bool>| -> Equation {
            let size = 1u32 << vars.len();
            let ones: Vec<u32> = (0..size).filter(|&m| cell(m) == Some(true)).collect();
            let dc: Vec<u32> = (0..size).filter(|&m| cell(m).is_none()).collect();
            let groups = logic::minimize(vars.len(), &ones, &dc);
            let text = logic::sop_text(&groups, vars);
            Equation { name, vars: vars.to_vec(), ones, dc, groups, text }
        };
        let mut equations = Vec::new();
        for b in (0..nb).rev() {
            let q = |code: u32| code >> b & 1 == 1;
            match flip_flop {
                FlipFlop::D => equations.push(equation(format!("D{b}"), &vars, &|m| rows[m as usize].as_ref().map(|r| q(r.1)))),
                FlipFlop::T => equations.push(equation(format!("T{b}"), &vars, &|m| rows[m as usize].as_ref().map(|r| q(r.0) != q(r.1)))),
                FlipFlop::Jk => {
                    equations.push(equation(format!("J{b}"), &vars, &|m| rows[m as usize].as_ref().and_then(|r| (!q(r.0)).then(|| q(r.1)))));
                    equations.push(equation(format!("K{b}"), &vars, &|m| rows[m as usize].as_ref().and_then(|r| q(r.0).then(|| !q(r.1)))));
                }
            }
        }
        let digit = |out: &str, o: usize| match out.chars().nth(o) {
            Some('1') => Some(true),
            Some('0') => Some(false),
            _ => None,
        };
        for (o, name) in self.outputs.iter().enumerate() {
            match self.kind {
                Kind::Mealy => equations.push(equation(name.clone(), &vars, &|m| rows[m as usize].as_ref().and_then(|r| digit(&r.2, o)))),
                Kind::Moore => equations.push(equation(name.clone(), &bits, &|code| {
                    codes.iter().position(|&c| c == code).and_then(|s| digit(&self.pad(&self.states[s].output), o))
                })),
            }
        }
        Ok(Synthesis { encoding, flip_flop, bits, codes, equations })
    }
}

impl Synthesis {
    /// The design as a circuit of gates and flip-flops, laid out in columns: inputs, inverters,
    /// ANDs, ORs, flip-flops and outputs. Runs as the machine does (all flip-flops start at 0).
    pub fn to_circuit(&self, fsm: &Fsm) -> Circuit {
        let mut c = Circuit::default();
        let nb = self.bits.len();
        let clock = c.add(Part::Clock, [700.0, -90.0], "CLK");
        let switches: Vec<u32> = fsm.inputs.iter().enumerate().map(|(i, name)| c.add(Part::Switch, [0.0, 100.0 + 100.0 * i as f32], name)).collect();
        let ff_kind = match self.flip_flop {
            FlipFlop::D => Part::FfD,
            FlipFlop::Jk => Part::FfJk,
            FlipFlop::T => Part::FfT,
        };
        // Flip-flop of bit b (Q_b) is at index nb-1-b, like `bits`.
        let ffs: Vec<u32> = self.bits.iter().enumerate().map(|(i, name)| c.add(ff_kind, [860.0, 40.0 + 180.0 * i as f32], name)).collect();
        for &ff in &ffs {
            c.connect((clock, 0), (ff, 1));
        }
        let mut inverters: Vec<Option<u32>> = vec![None; fsm.inputs.len()];
        let mut row = 0usize;
        let mut led_row = 0usize;
        for eq in &self.equations {
            // Where a variable (true or complemented) comes from.
            let mut source = |c: &mut Circuit, var: usize, positive: bool| -> (u32, u8) {
                if var < nb {
                    (ffs[var], if positive { 0 } else { 1 })
                } else {
                    let i = var - nb;
                    if positive {
                        (switches[i], 0)
                    } else {
                        let id = *inverters[i].get_or_insert_with(|| {
                            let id = c.add(Part::Not, [130.0, 100.0 + 100.0 * i as f32 + 50.0], "");
                            c.connect((switches[i], 0), (id, 0));
                            id
                        });
                        (id, 0)
                    }
                }
            };
            let n = eq.vars.len();
            let mut terms: Vec<(u32, u8)> = Vec::new();
            let mut constant: Option<bool> = if eq.groups.is_empty() { Some(false) } else { None };
            for g in &eq.groups {
                let lits: Vec<(usize, bool)> =
                    (0..n).filter(|i| g.mask & (1 << (n - 1 - i)) == 0).map(|i| (i, g.value & (1 << (n - 1 - i)) != 0)).collect();
                match lits.len() {
                    0 => constant = Some(true),
                    1 => terms.push(source(&mut c, lits[0].0, lits[0].1)),
                    k => {
                        let and = c.add(Part::And(k as u8), [330.0, 90.0 * row as f32], "");
                        row += 1;
                        for (pin, (var, positive)) in lits.iter().enumerate() {
                            let from = source(&mut c, *var, *positive);
                            c.connect(from, (and, pin as u8));
                        }
                        terms.push((and, 0));
                    }
                }
            }
            let result: (u32, u8) = match (constant, terms.len()) {
                (Some(v), _) => (c.add(if v { Part::One } else { Part::Zero }, [540.0, 90.0 * row as f32], ""), 0),
                (None, 1) => terms[0],
                (None, k) => {
                    let or = c.add(Part::Or(k as u8), [540.0, 90.0 * row.saturating_sub(k) as f32 + 45.0 * (k as f32 - 1.0)], "");
                    for (pin, t) in terms.iter().enumerate() {
                        c.connect(*t, (or, pin as u8));
                    }
                    (or, 0)
                }
            };
            if constant.is_some() {
                row += 1;
            }
            // Where the result goes: a flip-flop input or an output LED.
            let target = eq
                .name
                .strip_prefix(['D', 'T', 'J', 'K'])
                .and_then(|b| b.parse::<usize>().ok())
                .filter(|b| *b < nb && !fsm.outputs.contains(&eq.name));
            match target {
                Some(b) => {
                    let pin = if eq.name.starts_with('K') { 2 } else { 0 };
                    c.connect(result, (ffs[nb - 1 - b], pin));
                }
                None => {
                    let led = c.add(Part::Led, [1060.0, 50.0 + 80.0 * led_row as f32], &eq.name);
                    led_row += 1;
                    c.connect(result, (led, 0));
                }
            }
        }
        c
    }
}
