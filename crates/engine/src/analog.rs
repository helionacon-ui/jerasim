//! Analog circuits: modified nodal analysis with Newton's method for the nonlinear parts.
//! Operating point, transient (trapezoidal rule), small-signal frequency response and DC sweep.
//! Written from the textbook formulation; node 0 is ground.

#[derive(Clone, Debug, PartialEq)]
pub enum Wave {
    Dc(f64),
    Sine {
        offset: f64,
        amp: f64,
        freq: f64,
    },
    Pulse {
        v1: f64,
        v2: f64,
        delay: f64,
        rise: f64,
        fall: f64,
        width: f64,
        period: f64,
    },
    Triangle {
        offset: f64,
        amp: f64,
        freq: f64,
    },
    /// A sine that starts `deg` degrees ahead: the phases of a three-phase supply.
    Phased {
        offset: f64,
        amp: f64,
        freq: f64,
        deg: f64,
    },
}

impl Wave {
    pub fn at(&self, t: f64) -> f64 {
        match *self {
            Wave::Dc(v) => v,
            Wave::Sine { offset, amp, freq } => offset + amp * (2.0 * std::f64::consts::PI * freq * t).sin(),
            Wave::Phased { offset, amp, freq, deg } => offset + amp * (2.0 * std::f64::consts::PI * freq * t + deg.to_radians()).sin(),
            Wave::Triangle { offset, amp, freq } => {
                // Starts at the offset going up, like the sine.
                let u = (t * freq + 0.25).rem_euclid(1.0);
                offset + amp * (1.0 - 4.0 * (u - 0.5).abs())
            }
            Wave::Pulse { v1, v2, delay, rise, fall, width, period } => {
                if t < delay {
                    return v1;
                }
                let mut u = t - delay;
                if period > 0.0 {
                    u %= period;
                }
                let (rise, fall) = (rise.max(1e-12), fall.max(1e-12));
                if u < rise {
                    v1 + (v2 - v1) * u / rise
                } else if u < rise + width {
                    v2
                } else if u < rise + width + fall {
                    v2 + (v1 - v2) * (u - rise - width) / fall
                } else {
                    v1
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Elem {
    R {
        a: usize,
        b: usize,
        r: f64,
    },
    C {
        a: usize,
        b: usize,
        c: f64,
    },
    L {
        a: usize,
        b: usize,
        l: f64,
    },
    /// A voltage source; `ac` is its amplitude in the frequency analysis.
    V {
        p: usize,
        n: usize,
        wave: Wave,
        ac: f64,
    },
    /// A current source: the current goes from `p` through the source to `n`.
    I {
        p: usize,
        n: usize,
        wave: Wave,
    },
    /// A diode; `bv` is its reverse breakdown voltage (a Zener), 0 for none.
    D {
        a: usize,
        k: usize,
        is: f64,
        n: f64,
        bv: f64,
    },
    Bjt {
        c: usize,
        b: usize,
        e: usize,
        pnp: bool,
        is: f64,
        bf: f64,
        br: f64,
    },
    Mos {
        d: usize,
        g: usize,
        s: usize,
        pch: bool,
        kp: f64,
        vt: f64,
        lambda: f64,
    },
    OpAmp {
        p: usize,
        n: usize,
        out: usize,
        gain: f64,
        vsat: f64,
    },
    /// A voltage source worth `gain` times the voltage between `cp` and `cn`.
    E {
        p: usize,
        n: usize,
        cp: usize,
        cn: usize,
        gain: f64,
    },
    /// A current source, from `p` through it to `n`, worth `gm` times that voltage.
    G {
        p: usize,
        n: usize,
        cp: usize,
        cn: usize,
        gm: f64,
    },
    /// Two coupled coils (a transformer): `l1` between p1 and n1, `l2` between p2 and n2.
    Xfmr {
        p1: usize,
        n1: usize,
        p2: usize,
        n2: usize,
        l1: f64,
        l2: f64,
        k: f64,
    },
    /// A current source driven by a voltage that cannot give more than `imax`: the first stage
    /// of an amplifier, whose limit is what makes the slew rate. From `p` through it to `n`.
    Gt {
        p: usize,
        n: usize,
        cp: usize,
        cn: usize,
        gm: f64,
        imax: f64,
    },
    /// A current source worth `gain` times the current of the voltage source `ctrl` (an element).
    F {
        p: usize,
        n: usize,
        ctrl: usize,
        gain: f64,
    },
    /// A voltage source worth `gain` (in ohms) times the current of the voltage source `ctrl`.
    H {
        p: usize,
        n: usize,
        ctrl: usize,
        gain: f64,
    },
    /// A digital part among the analog ones. It reads its inputs as 0 or 1 at the end of each
    /// step and drives its outputs during the next one, so it answers one step late (its delay).
    /// `ins` and `outs` are nodes, as many as the kind uses; `vh` is the voltage of a 1.
    Logic {
        kind: Logic,
        ins: [usize; 8],
        outs: [usize; 8],
        vh: f64,
    },
}

impl Elem {
    /// Renames its nodes, to put a circuit read on its own inside another one.
    pub fn map_nodes(&mut self, f: &dyn Fn(usize) -> usize) {
        match self {
            Elem::R { a, b, .. } | Elem::C { a, b, .. } | Elem::L { a, b, .. } => {
                *a = f(*a);
                *b = f(*b);
            }
            Elem::V { p, n, .. } | Elem::I { p, n, .. } | Elem::F { p, n, .. } | Elem::H { p, n, .. } => {
                *p = f(*p);
                *n = f(*n);
            }
            Elem::D { a, k, .. } => {
                *a = f(*a);
                *k = f(*k);
            }
            Elem::Bjt { c, b, e, .. } => {
                *c = f(*c);
                *b = f(*b);
                *e = f(*e);
            }
            Elem::Mos { d, g, s, .. } => {
                *d = f(*d);
                *g = f(*g);
                *s = f(*s);
            }
            Elem::OpAmp { p, n, out, .. } => {
                *p = f(*p);
                *n = f(*n);
                *out = f(*out);
            }
            Elem::E { p, n, cp, cn, .. } | Elem::G { p, n, cp, cn, .. } | Elem::Gt { p, n, cp, cn, .. } => {
                *p = f(*p);
                *n = f(*n);
                *cp = f(*cp);
                *cn = f(*cn);
            }
            Elem::Xfmr { p1, n1, p2, n2, .. } => {
                *p1 = f(*p1);
                *n1 = f(*n1);
                *p2 = f(*p2);
                *n2 = f(*n2);
            }
            Elem::Logic { ins, outs, .. } => {
                ins.iter_mut().chain(outs.iter_mut()).for_each(|n| *n = f(*n));
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logic {
    Not,
    And,
    Or,
    Nand,
    Nor,
    Xor,
    /// An inverter that switches at 2/3 on the way up and at 1/3 on the way down.
    Schmitt,
    /// Inputs D and CLK; outputs Q and Q'. It takes D on the rising edge.
    FlipD,
    /// Inputs CLK and RST (at 1 it clears at once); outputs Q0 to Q3.
    Counter,
    /// Inputs J, K and CLK; outputs Q and Q'.
    FlipJk,
    /// Inputs + and -; the output is 1 while + is above -.
    Compare,
    /// Input: a voltage. Outputs: the four bits (the lowest first) of how many sixteenths of
    /// `vh` it is.
    Adc,
    /// Inputs: four bits, the lowest first. Output: that many sixteenths of `vh`.
    Dac,
    /// A digital circuit as one part: which of the netlist's `blocks` it runs. Up to eight
    /// inputs and eight outputs.
    Block(usize),
    /// The classic timer. Inputs TRIG, THR, CTRL, GND and VCC; outputs OUT and DIS. Below half
    /// of CTRL at TRIG the output goes to VCC; above CTRL at THR it goes to GND and DIS with it.
    Timer,
}

/// A linear system as written by hand: the matrix by rows, the right-hand side and the name of
/// each unknown.
pub type Equations = (Vec<Vec<f64>>, Vec<f64>, Vec<String>);

/// The output resistance of a digital part.
const ROUT: f64 = 10.0;

impl Logic {
    /// Its state after a step, from the one it had and the voltages before and after.
    fn next(self, state: u32, ins: &[usize; 8], vh: f64, before: &dyn Fn(usize) -> f64, now: &dyn Fn(usize) -> f64) -> u32 {
        let th = vh / 2.0;
        let hi = |k: usize| now(ins[k]) > th;
        let edge = |k: usize| before(ins[k]) <= th && now(ins[k]) > th;
        match self {
            Logic::Not => u32::from(!hi(0)),
            Logic::And => u32::from(hi(0) && hi(1)),
            Logic::Or => u32::from(hi(0) || hi(1)),
            Logic::Nand => u32::from(!(hi(0) && hi(1))),
            Logic::Nor => u32::from(!(hi(0) || hi(1))),
            Logic::Xor => u32::from(hi(0) != hi(1)),
            Logic::Schmitt => {
                let v = now(ins[0]);
                if v > vh * 2.0 / 3.0 {
                    0
                } else if v < vh / 3.0 {
                    1
                } else {
                    state
                }
            }
            Logic::FlipD => {
                if edge(1) {
                    u32::from(before(ins[0]) > th)
                } else {
                    state
                }
            }
            Logic::FlipJk => {
                if !edge(2) {
                    state
                } else {
                    match (before(ins[0]) > th, before(ins[1]) > th) {
                        (true, true) => state ^ 1,
                        (true, false) => 1,
                        (false, true) => 0,
                        (false, false) => state,
                    }
                }
            }
            Logic::Compare => u32::from(now(ins[0]) > now(ins[1])),
            Logic::Adc => ((now(ins[0]) / vh * 16.0).floor().clamp(0.0, 15.0)) as u32,
            Logic::Dac => (0..4).map(|k| u32::from(hi(k)) << k).sum(),
            Logic::Counter => {
                if hi(1) {
                    0
                } else if edge(0) {
                    (state + 1) & 15
                } else {
                    state
                }
            }
            // A block is run by the netlist, which holds its circuit.
            Logic::Block(_) => state,
            Logic::Timer => {
                let rel = |k: usize| now(ins[k]) - now(ins[3]);
                if rel(0) < rel(2) / 2.0 {
                    1
                } else if rel(1) > rel(2) {
                    0
                } else {
                    state
                }
            }
        }
    }
    /// The level of output `j` in a state: 0, 1, or a part of 1 for an analog output.
    fn out(self, state: u32, j: usize) -> f64 {
        let bit = |on: bool| if on { 1.0 } else { 0.0 };
        match self {
            Logic::FlipD | Logic::FlipJk => bit((state & 1 == 1) == (j == 0)),
            Logic::Counter | Logic::Adc | Logic::Block(_) => bit(state >> j & 1 == 1),
            Logic::Dac => state as f64 / 16.0,
            _ => bit(state & 1 == 1),
        }
    }
    fn outputs(self) -> usize {
        match self {
            Logic::FlipD | Logic::FlipJk => 2,
            Logic::Counter | Logic::Adc => 4,
            Logic::Block(_) => 8,
            _ => 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Netlist {
    /// How many nodes, ground included.
    pub nodes: usize,
    pub elems: Vec<(String, Elem)>,
    /// Temperature in °C. Models are given at 27 °C.
    pub temp: f64,
    /// The digital circuits that `Logic::Block` parts run.
    pub blocks: Vec<crate::circuit::Circuit>,
}

/// The state of the digital parts: one number each, and a running circuit for each block.
type Digital = (Vec<u32>, Vec<Option<crate::circuit::Runner>>);

impl Default for Netlist {
    fn default() -> Self {
        Netlist { nodes: 0, elems: Vec::new(), temp: 27.0, blocks: Vec::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct C64 {
    pub re: f64,
    pub im: f64,
}

impl C64 {
    pub fn new(re: f64, im: f64) -> Self {
        C64 { re, im }
    }
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    /// The angle in degrees.
    pub fn deg(self) -> f64 {
        self.im.atan2(self.re).to_degrees()
    }
    fn mul(self, o: C64) -> C64 {
        C64::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
    fn div(self, o: C64) -> C64 {
        let d = o.re * o.re + o.im * o.im;
        C64::new((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
    fn sub(self, o: C64) -> C64 {
        C64::new(self.re - o.re, self.im - o.im)
    }
}

/// Thermal voltage at 27 °C.
const VT: f64 = 0.025852;
const GMIN: f64 = 1e-12;
/// The resistance of a coil's wire: small, but it keeps a coil across a source solvable.
const RS: f64 = 1e-3;

/// A junction: its current and conductance. Above the voltage that gives 10 A the curve goes on
/// straight, so Newton's steps never overflow.
fn junction(v: f64, is: f64, nvt: f64) -> (f64, f64) {
    let vlim = nvt * (10.0 / is + 1.0).ln();
    if v > vlim {
        let e = (vlim / nvt).exp();
        let g = is * e / nvt;
        (is * (e - 1.0) + g * (v - vlim), g)
    } else {
        let e = (v / nvt).exp();
        (is * (e - 1.0), is * e / nvt + GMIN)
    }
}

/// A diode with its breakdown, if it has one.
fn diode(v: f64, is: f64, nvt: f64, bv: f64) -> (f64, f64) {
    let (i, g) = junction(v, is, nvt);
    if bv > 0.0 {
        // Past the breakdown voltage the current grows from 1 mA, e-fold every thermal voltage.
        let (ir, gr) = junction(-(v + bv), 1e-3, nvt);
        // `junction` gives exp − 1; here the plain exponential is wanted, so that nothing flows
        // short of the breakdown.
        (i - (ir + 1e-3), g + gr)
    } else {
        (i, g)
    }
}

/// Solves a·x = b (a is n×n, row by row). None when the matrix is singular.
fn solve(mut a: Vec<f64>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| a[i * n + col].abs().total_cmp(&a[j * n + col].abs()))?;
        if a[pivot * n + col].abs() < 1e-18 {
            return None;
        }
        if pivot != col {
            for k in 0..n {
                a.swap(col * n + k, pivot * n + k);
            }
            b.swap(col, pivot);
        }
        for row in col + 1..n {
            let f = a[row * n + col] / a[col * n + col];
            if f != 0.0 {
                for k in col..n {
                    a[row * n + k] -= f * a[col * n + k];
                }
                b[row] -= f * b[col];
            }
        }
    }
    for row in (0..n).rev() {
        let mut s = b[row];
        for k in row + 1..n {
            s -= a[row * n + k] * b[k];
        }
        b[row] = s / a[row * n + row];
    }
    b.iter().all(|v| v.is_finite()).then_some(b)
}

fn solve_c(mut a: Vec<C64>, mut b: Vec<C64>) -> Option<Vec<C64>> {
    let n = b.len();
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| a[i * n + col].abs().total_cmp(&a[j * n + col].abs()))?;
        if a[pivot * n + col].abs() < 1e-18 {
            return None;
        }
        if pivot != col {
            for k in 0..n {
                a.swap(col * n + k, pivot * n + k);
            }
            b.swap(col, pivot);
        }
        for row in col + 1..n {
            let f = a[row * n + col].div(a[col * n + col]);
            for k in col..n {
                a[row * n + k] = a[row * n + k].sub(f.mul(a[col * n + k]));
            }
            b[row] = b[row].sub(f.mul(b[col]));
        }
    }
    for row in (0..n).rev() {
        let mut s = b[row];
        for k in row + 1..n {
            s = s.sub(a[row * n + k].mul(b[k]));
        }
        b[row] = s.div(a[row * n + row]);
    }
    b.iter().all(|v| v.re.is_finite() && v.im.is_finite()).then_some(b)
}

/// The equations being filled in: unknowns are the node voltages (but ground) and then one
/// current for each source, inductor and amplifier.
struct Sys {
    n: usize,
    a: Vec<f64>,
    b: Vec<f64>,
}

impl Sys {
    fn new(n: usize) -> Sys {
        Sys { n, a: vec![0.0; n * n], b: vec![0.0; n] }
    }
    fn add(&mut self, r: Option<usize>, c: Option<usize>, v: f64) {
        if let (Some(r), Some(c)) = (r, c) {
            self.a[r * self.n + c] += v;
        }
    }
    fn rhs(&mut self, r: Option<usize>, v: f64) {
        if let Some(r) = r {
            self.b[r] += v;
        }
    }
    fn conductance(&mut self, a: Option<usize>, b: Option<usize>, g: f64) {
        self.add(a, a, g);
        self.add(b, b, g);
        self.add(a, b, -g);
        self.add(b, a, -g);
    }
    /// A current from `from` to `to` that is `i0` now and changes with the voltages in `ctrl`
    /// (each a pair of nodes and a conductance), around the present solution `x`.
    fn controlled(&mut self, from: Option<usize>, to: Option<usize>, i0: f64, ctrl: &[(Option<usize>, Option<usize>, f64)], x: &[f64]) {
        let at = |n: Option<usize>| n.map_or(0.0, |i| x[i]);
        let mut constant = i0;
        for &(p, n, g) in ctrl {
            constant -= g * (at(p) - at(n));
            self.add(from, p, g);
            self.add(from, n, -g);
            self.add(to, p, -g);
            self.add(to, n, g);
        }
        self.rhs(from, -constant);
        self.rhs(to, constant);
    }
}

fn ix(node: usize) -> Option<usize> {
    node.checked_sub(1)
}

#[derive(Clone, Copy)]
enum Mode {
    /// Sources at their value at t = 0, times `scale`.
    Dc { scale: f64 },
    /// One step of length `h` ending at `t`; `trap` picks the trapezoidal rule over Euler's.
    Tran { t: f64, h: f64, trap: bool },
}

/// What the reactive parts remember from the step before.
#[derive(Clone)]
struct Memory {
    x: Vec<f64>,
    /// The current of each capacitor (by element).
    icap: Vec<f64>,
    /// The state of each digital part (by element).
    logic: Vec<u32>,
    /// The circuit running inside each block (by element).
    sims: Vec<Option<crate::circuit::Runner>>,
}

/// The result of an analysis over time or over a swept source: the solutions, one per point.
#[derive(Clone, Debug, Default)]
pub struct Sweep {
    pub x: Vec<f64>,
    pub sol: Vec<Vec<f64>>,
}

#[derive(Clone, Debug, Default)]
pub struct Ac {
    pub f: Vec<f64>,
    pub sol: Vec<Vec<C64>>,
}

impl Netlist {
    /// The thermal voltage k·T/q at the temperature of the circuit.
    fn vt(&self) -> f64 {
        VT * (self.temp + 273.15) / 300.15
    }
    /// How many times a saturation current given at 27 °C is at the temperature of the circuit
    /// (silicon: it doubles about every 6 °C); `n` is the emission coefficient of the junction.
    fn is_scale(&self, n: f64) -> f64 {
        let (t, t0) = (self.temp + 273.15, 300.15);
        ((t / t0).powf(3.0 / n) * (1.11 / (n * 8.617e-5) * (1.0 / t0 - 1.0 / t)).exp()).clamp(1e-12, 1e12)
    }

    /// For each element, the index of its current among the unknowns, and the size of the system.
    fn layout(&self) -> (Vec<Option<usize>>, usize) {
        let mut next = self.nodes.saturating_sub(1);
        let branches = self
            .elems
            .iter()
            .map(|(_, e)| {
                let count = match e {
                    Elem::V { .. } | Elem::L { .. } | Elem::OpAmp { .. } | Elem::E { .. } | Elem::H { .. } => 1,
                    Elem::Xfmr { .. } => 2,
                    _ => 0,
                };
                (count > 0).then(|| {
                    next += count;
                    next - count
                })
            })
            .collect();
        (branches, next)
    }

    /// The voltage of a node in a solution.
    pub fn volt(&self, sol: &[f64], node: usize) -> f64 {
        ix(node).and_then(|i| sol.get(i)).copied().unwrap_or(0.0)
    }

    pub fn volt_c(&self, sol: &[C64], node: usize) -> C64 {
        ix(node).and_then(|i| sol.get(i)).copied().unwrap_or_default()
    }

    /// The current through an element, where it can be read from a solution: resistors and
    /// diodes (from the first pin to the second), inductors, and sources (out of the + pin).
    pub fn current(&self, sol: &[f64], elem: usize) -> Option<f64> {
        let (branches, _) = self.layout();
        match &self.elems.get(elem)?.1 {
            Elem::R { a, b, r } => Some((self.volt(sol, *a) - self.volt(sol, *b)) / r),
            Elem::D { a, k, is, n, bv } => Some(diode(self.volt(sol, *a) - self.volt(sol, *k), *is * self.is_scale(*n), n * self.vt(), *bv).0),
            Elem::L { .. } => sol.get(branches[elem]?).copied(),
            Elem::V { .. } => sol.get(branches[elem]?).map(|i| -i),
            Elem::I { wave, .. } => Some(wave.at(0.0)),
            _ => None,
        }
    }

    fn build(&self, x: &[f64], mode: Mode, mem: Option<&Memory>, logic: &[u32]) -> Sys {
        let (branches, size) = self.layout();
        let mut s = Sys::new(size);
        let at = |n: usize| ix(n).map_or(0.0, |i| x[i]);
        let before = |n: usize| mem.map_or(0.0, |m| ix(n).map_or(0.0, |i| m.x[i]));
        for i in 0..self.nodes.saturating_sub(1) {
            s.add(Some(i), Some(i), GMIN);
        }
        let source = |w: &Wave| match mode {
            Mode::Dc { scale } => w.at(0.0) * scale,
            Mode::Tran { t, .. } => w.at(t),
        };
        for (k, (_, e)) in self.elems.iter().enumerate() {
            let br = branches[k];
            match *e {
                Elem::R { a, b, r } => s.conductance(ix(a), ix(b), 1.0 / r.abs().max(1e-9)),
                Elem::C { a, b, c } => {
                    if let Mode::Tran { h, trap, .. } = mode {
                        let geq = if trap { 2.0 * c / h } else { c / h };
                        let ip = if trap { mem.map_or(0.0, |m| m.icap[k]) } else { 0.0 };
                        s.conductance(ix(a), ix(b), geq);
                        let constant = -geq * (before(a) - before(b)) - ip;
                        s.rhs(ix(a), -constant);
                        s.rhs(ix(b), constant);
                    }
                }
                Elem::L { a, b, l } => {
                    s.add(ix(a), br, 1.0);
                    s.add(ix(b), br, -1.0);
                    s.add(br, ix(a), 1.0);
                    s.add(br, ix(b), -1.0);
                    s.add(br, br, -RS);
                    if let Mode::Tran { h, trap, .. } = mode {
                        let ip = mem.zip(br).map_or(0.0, |(m, i)| m.x[i]);
                        let z = if trap { 2.0 * l / h } else { l / h };
                        s.add(br, br, -z);
                        s.rhs(br, -z * ip - if trap { before(a) - before(b) } else { 0.0 });
                    }
                }
                Elem::V { p, n, ref wave, .. } => {
                    s.add(ix(p), br, 1.0);
                    s.add(ix(n), br, -1.0);
                    s.add(br, ix(p), 1.0);
                    s.add(br, ix(n), -1.0);
                    s.rhs(br, source(wave));
                }
                Elem::I { p, n, ref wave } => {
                    let i = source(wave);
                    s.rhs(ix(p), -i);
                    s.rhs(ix(n), i);
                }
                Elem::D { a, k, is, n, bv } => {
                    let (i, g) = diode(at(a) - at(k), is * self.is_scale(n), n * self.vt(), bv);
                    s.controlled(ix(a), ix(k), i, &[(ix(a), ix(k), g)], x);
                }
                Elem::E { p, n, cp, cn, gain } => {
                    s.add(ix(p), br, 1.0);
                    s.add(ix(n), br, -1.0);
                    s.add(br, ix(p), 1.0);
                    s.add(br, ix(n), -1.0);
                    s.add(br, ix(cp), -gain);
                    s.add(br, ix(cn), gain);
                }
                Elem::G { p, n, cp, cn, gm } => {
                    s.add(ix(p), ix(cp), gm);
                    s.add(ix(p), ix(cn), -gm);
                    s.add(ix(n), ix(cp), -gm);
                    s.add(ix(n), ix(cn), gm);
                }
                Elem::Xfmr { p1, n1, p2, n2, l1, l2, k } => {
                    let (b1, b2) = (br, br.map(|b| b + 1));
                    let m = k.clamp(-0.9999, 0.9999) * (l1 * l2).sqrt();
                    for (b, p, n) in [(b1, p1, n1), (b2, p2, n2)] {
                        s.add(ix(p), b, 1.0);
                        s.add(ix(n), b, -1.0);
                        s.add(b, ix(p), 1.0);
                        s.add(b, ix(n), -1.0);
                        s.add(b, b, -RS);
                    }
                    if let Mode::Tran { h, trap, .. } = mode {
                        let f = if trap { 2.0 / h } else { 1.0 / h };
                        let old = |b: Option<usize>| mem.zip(b).map_or(0.0, |(m, i)| m.x[i]);
                        let (i1, i2) = (old(b1), old(b2));
                        for (b, own, other, p, n, mine, theirs) in [(b1, l1, b2, p1, n1, i1, i2), (b2, l2, b1, p2, n2, i2, i1)] {
                            s.add(b, b, -f * own);
                            s.add(b, other, -f * m);
                            s.rhs(b, -f * (own * mine + m * theirs) - if trap { before(p) - before(n) } else { 0.0 });
                        }
                    }
                }
                Elem::Bjt { c, b, e, pnp, is, bf, br: beta_r } => {
                    let sg = if pnp { -1.0 } else { 1.0 };
                    let is = is * self.is_scale(1.0);
                    let (ibe, gbe) = junction(sg * (at(b) - at(e)), is, self.vt());
                    let (ibc, gbc) = junction(sg * (at(b) - at(c)), is, self.vt());
                    let (b_, c_, e_) = (ix(b), ix(c), ix(e));
                    s.controlled(c_, e_, sg * (ibe - ibc), &[(b_, e_, gbe), (b_, c_, -gbc)], x);
                    s.controlled(b_, e_, sg * ibe / bf, &[(b_, e_, gbe / bf)], x);
                    s.controlled(b_, c_, sg * ibc / beta_r, &[(b_, c_, gbc / beta_r)], x);
                }
                Elem::Mos { d, g, s: src, pch, kp, vt, lambda } => {
                    let sg = if pch { -1.0 } else { 1.0 };
                    // The pin at the higher voltage (lower, for a P channel) acts as the drain.
                    let (d, src) = if sg * (at(d) - at(src)) < 0.0 { (src, d) } else { (d, src) };
                    let (vgs, vds) = (sg * (at(g) - at(src)), sg * (at(d) - at(src)));
                    // Hotter: less mobility, and a threshold 2 mV lower for each degree.
                    let kp = kp * ((self.temp + 273.15) / 300.15).powf(-1.5);
                    let vov = vgs - (vt.abs() - 2e-3 * (self.temp - 27.0));
                    let (id, gm, gds) = if vov <= 0.0 {
                        (0.0, 0.0, 0.0)
                    } else if vds < vov {
                        let base = kp * (vov * vds - vds * vds / 2.0);
                        (base * (1.0 + lambda * vds), kp * vds * (1.0 + lambda * vds), kp * (vov - vds) * (1.0 + lambda * vds) + base * lambda)
                    } else {
                        let base = kp / 2.0 * vov * vov;
                        (base * (1.0 + lambda * vds), kp * vov * (1.0 + lambda * vds), base * lambda)
                    };
                    s.controlled(ix(d), ix(src), sg * id, &[(ix(g), ix(src), gm), (ix(d), ix(src), gds + GMIN)], x);
                }
                Elem::OpAmp { p, n, out, gain, vsat } => {
                    let vd = at(p) - at(n);
                    let th = (gain * vd / vsat).tanh();
                    let g = gain * (1.0 - th * th) + 1e-9;
                    s.add(ix(out), br, 1.0);
                    s.add(br, ix(out), 1.0);
                    s.add(br, ix(p), -g);
                    s.add(br, ix(n), g);
                    s.rhs(br, vsat * th - g * vd);
                }
                Elem::Gt { p, n, cp, cn, gm, imax } => {
                    let vd = at(cp) - at(cn);
                    let th = (gm * vd / imax).tanh();
                    s.controlled(ix(p), ix(n), imax * th, &[(ix(cp), ix(cn), gm * (1.0 - th * th) + 1e-12)], x);
                }
                Elem::F { p, n, ctrl, gain } => {
                    let c = branches.get(ctrl).copied().flatten();
                    s.add(ix(p), c, gain);
                    s.add(ix(n), c, -gain);
                }
                Elem::H { p, n, ctrl, gain } => {
                    let c = branches.get(ctrl).copied().flatten();
                    s.add(ix(p), br, 1.0);
                    s.add(ix(n), br, -1.0);
                    s.add(br, ix(p), 1.0);
                    s.add(br, ix(n), -1.0);
                    s.add(br, c, -gain);
                }
                Elem::Logic { kind, ins, outs, vh } => {
                    let state = logic.get(k).copied().unwrap_or(0);
                    if kind == Logic::Timer {
                        // The output goes to VCC or to GND through a switch; DIS, to GND or nowhere.
                        let (gnd, vcc) = (ix(ins[3]), ix(ins[4]));
                        s.conductance(ix(outs[0]), if state == 1 { vcc } else { gnd }, 1.0 / ROUT);
                        if state == 0 {
                            s.conductance(ix(outs[1]), gnd, 1.0 / ROUT);
                        }
                    } else {
                        for (j, out) in outs.iter().take(kind.outputs()).enumerate() {
                            s.add(ix(*out), ix(*out), 1.0 / ROUT);
                            let scale = if let Mode::Dc { scale } = mode { scale } else { 1.0 };
                            s.rhs(ix(*out), kind.out(state, j) * vh * scale / ROUT);
                        }
                    }
                }
            }
        }
        s
    }

    fn linear(&self) -> bool {
        !self.elems.iter().any(|(_, e)| matches!(e, Elem::D { .. } | Elem::Bjt { .. } | Elem::Mos { .. } | Elem::OpAmp { .. } | Elem::Gt { .. }))
    }

    /// The junction voltages for a solution, to keep Newton's steps on them short.
    fn junctions(&self, x: &[f64]) -> Vec<f64> {
        let at = |n: usize| ix(n).map_or(0.0, |i| x[i]);
        let mut v = Vec::new();
        for (_, e) in &self.elems {
            match *e {
                Elem::D { a, k, bv, .. } => {
                    v.push(at(a) - at(k));
                    if bv > 0.0 {
                        v.push(-(at(a) - at(k)) - bv + 0.45);
                    }
                }
                Elem::Bjt { c, b, e, pnp, .. } => {
                    let sg = if pnp { -1.0 } else { 1.0 };
                    v.push(sg * (at(b) - at(e)));
                    v.push(sg * (at(b) - at(c)));
                }
                _ => {}
            }
        }
        v
    }

    /// The equations of a circuit of resistors and DC sources, as they are written by hand:
    /// the matrix, the right-hand side and the name of each unknown (node voltages, then the
    /// current of each voltage source). None when the circuit has anything else.
    pub fn equations(&self, node_names: &[String]) -> Option<Equations> {
        if !self.elems.iter().all(|(_, e)| {
            matches!(e, Elem::R { .. } | Elem::V { .. } | Elem::I { .. } | Elem::E { .. } | Elem::G { .. } | Elem::F { .. } | Elem::H { .. })
        }) {
            return None;
        }
        let (branches, size) = self.layout();
        let sys = self.build(&vec![0.0; size], Mode::Dc { scale: 1.0 }, None, &[]);
        let mut names: Vec<String> = (1..self.nodes)
            .map(|i| format!("V({})", node_names.get(i).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("N{i}"))))
            .collect();
        names.resize(size, String::new());
        for (k, (name, _)) in self.elems.iter().enumerate() {
            if let Some(b) = branches[k] {
                names[b] = format!("I({name})");
            }
        }
        // GMIN is there for the computer, not for the page.
        let clean = |v: f64| if v.abs() < 1e-11 { 0.0 } else { v };
        let rows = (0..size)
            .map(|r| (0..size).map(|c| clean(sys.a[r * size + c] - if r == c && r < self.nodes - 1 { GMIN } else { 0.0 })).collect())
            .collect();
        Some((rows, sys.b.iter().map(|v| clean(*v)).collect(), names))
    }

    /// The state of every digital part after a step from `before` to `now`.
    fn logic_next(&self, state: &[u32], sims: &[Option<crate::circuit::Runner>], before: &[f64], now: &[f64]) -> Digital {
        let (b, n) = (|node: usize| self.volt(before, node), |node: usize| self.volt(now, node));
        let mut next_sims = vec![None; self.elems.len()];
        let logic = self
            .elems
            .iter()
            .enumerate()
            .map(|(k, (_, e))| match e {
                Elem::Logic { kind: Logic::Block(which), ins, vh, .. } => {
                    // The block's own circuit takes the inputs as bits and answers.
                    let Some(circuit) = self.blocks.get(*which) else { return 0 };
                    let mut run = sims.get(k).cloned().flatten().unwrap_or_else(|| crate::circuit::Runner::new(circuit));
                    let bits: Vec<bool> = ins.iter().map(|node| n(*node) > vh / 2.0).collect();
                    let outs = run.drive(&bits);
                    next_sims[k] = Some(run);
                    outs.iter().take(8).enumerate().map(|(j, on)| u32::from(*on) << j).sum()
                }
                Elem::Logic { kind, ins, vh, .. } => kind.next(state.get(k).copied().unwrap_or(0), ins, *vh, &b, &n),
                _ => 0,
            })
            .collect();
        (logic, next_sims)
    }

    fn has_logic(&self) -> bool {
        self.elems.iter().any(|(_, e)| matches!(e, Elem::Logic { .. }))
    }

    fn newton(&self, mut x: Vec<f64>, mode: Mode, mem: Option<&Memory>, logic: &[u32]) -> Option<Vec<f64>> {
        let linear = self.linear();
        for _ in 0..400 {
            let s = self.build(&x, mode, mem, logic);
            let next = solve(s.a, s.b)?;
            if linear {
                return Some(next);
            }
            let (old, new) = (self.junctions(&x), self.junctions(&next));
            let mut alpha: f64 = 1.0;
            for (o, n) in old.iter().zip(&new) {
                if *n > 0.4 && n - o > 0.1 {
                    alpha = alpha.min(0.1 / (n - o));
                }
            }
            let mut worst: f64 = 0.0;
            for (xi, ni) in x.iter_mut().zip(&next) {
                let d = alpha * (ni - *xi);
                worst = worst.max(d.abs() / (1.0 + xi.abs()));
                *xi += d;
            }
            if alpha == 1.0 && worst < 1e-7 {
                return Some(x);
            }
        }
        None
    }

    /// The operating point (capacitors open, inductors shorted, sources at their value at t = 0).
    pub fn op(&self) -> Result<Vec<f64>, String> {
        self.op_from(None)
    }

    fn op_from(&self, guess: Option<Vec<f64>>) -> Result<Vec<f64>, String> {
        self.op_logic(guess, None).map(|r| r.0)
    }

    /// The operating point together with the state the digital parts settle in: they start
    /// from `state` (or all at 0) and are let to answer one another until nothing changes.
    /// A ring that never settles is left where it is after a while.
    fn op_logic(&self, guess: Option<Vec<f64>>, state: Option<Digital>) -> Result<(Vec<f64>, Digital), String> {
        let (mut state, mut sims) =
            state.filter(|s| s.0.len() == self.elems.len()).unwrap_or_else(|| (vec![0; self.elems.len()], vec![None; self.elems.len()]));
        let mut x = self.op_with(guess, &state)?;
        if self.has_logic() {
            for _ in 0..64 {
                let (next, next_sims) = self.logic_next(&state, &sims, &x, &x);
                sims = next_sims;
                if next == state {
                    break;
                }
                state = next;
                x = self.op_with(Some(x), &state)?;
            }
        }
        Ok((x, (state, sims)))
    }

    fn op_with(&self, guess: Option<Vec<f64>>, logic: &[u32]) -> Result<Vec<f64>, String> {
        let (_, size) = self.layout();
        if size == 0 {
            return Ok(Vec::new());
        }
        let start = guess.filter(|g| g.len() == size).unwrap_or_else(|| vec![0.0; size]);
        if let Some(x) = self.newton(start, Mode::Dc { scale: 1.0 }, None, logic) {
            return Ok(x);
        }
        // Raise the sources little by little, each solution the start of the next.
        for steps in [10, 50, 200] {
            let mut x = Some(vec![0.0; size]);
            for k in 1..=steps {
                x = x.and_then(|x| self.newton(x, Mode::Dc { scale: k as f64 / steps as f64 }, None, logic));
            }
            if let Some(x) = x {
                return Ok(x);
            }
        }
        Err("no se encuentra el punto de trabajo (¿falta una conexión, o hay fuentes en conflicto?)".into())
    }

    fn step(&self, mem: &mut Memory, t: f64, h: f64, trap: bool, depth: u32) -> Result<(), String> {
        let mode = Mode::Tran { t, h, trap };
        match self.newton(mem.x.clone(), mode, Some(mem), &mem.logic) {
            Some(x) => {
                for (k, (_, e)) in self.elems.iter().enumerate() {
                    if let Elem::C { a, b, c } = *e {
                        let dv = (self.volt(&x, a) - self.volt(&x, b)) - (self.volt(&mem.x, a) - self.volt(&mem.x, b));
                        mem.icap[k] = if trap { 2.0 * c / h * dv - mem.icap[k] } else { c / h * dv };
                    }
                }
                mem.x = x;
                Ok(())
            }
            None if depth < 8 => {
                // Two half steps, with Euler's rule, which is the steadier one.
                self.step(mem, t - h / 2.0, h / 2.0, false, depth + 1)?;
                self.step(mem, t, h / 2.0, false, depth + 1)
            }
            None => Err(format!("la simulación no converge en t = {t:.4e} s")),
        }
    }

    /// One output interval, in as many smaller steps as it takes: the step is tried whole and
    /// in two halves, and where the two disagree each half is done the same way.
    fn advance(&self, mem: &mut Memory, t: f64, h: f64, depth: u32) -> Result<(), String> {
        let reactive = self.elems.iter().any(|(_, e)| matches!(e, Elem::C { .. } | Elem::L { .. } | Elem::Xfmr { .. }));
        let mut done = mem.clone();
        let mut good = true;
        if reactive {
            let mut whole = mem.clone();
            self.step(&mut whole, t, h, true, 0)?;
            self.step(&mut done, t - h / 2.0, h / 2.0, true, 0)?;
            self.step(&mut done, t, h / 2.0, true, 0)?;
            let scale = done.x.iter().fold(1.0_f64, |m, v| m.max(v.abs()));
            let error = whole.x.iter().zip(&done.x).fold(0.0_f64, |m, (a, b)| m.max((a - b).abs()));
            good = error <= 1e-3 * scale || depth >= 5;
        } else {
            self.step(&mut done, t, h, true, 0)?;
        }
        // A digital part that changes inside the step: halve it to find when, down to h/64.
        let (logic, sims) = if self.has_logic() { self.logic_next(&mem.logic, &mem.sims, &mem.x, &done.x) } else { (Vec::new(), Vec::new()) };
        let switched = !logic.is_empty() && logic != mem.logic;
        if (good && !switched) || (good && depth >= 6) || depth >= 8 {
            *mem = done;
            if !logic.is_empty() {
                // What a block holds inside moves on even when its outputs stay as they were.
                mem.logic = logic;
                mem.sims = sims;
            }
            return Ok(());
        }
        self.advance(mem, t - h / 2.0, h / 2.0, depth + 1)?;
        self.advance(mem, t, h / 2.0, depth + 1)
    }

    /// From the operating point to `stop` seconds, in `points` equal steps.
    pub fn tran(&self, stop: f64, points: usize) -> Result<Sweep, String> {
        if stop.is_nan() || stop <= 0.0 || points == 0 {
            return Err("el tiempo final debe ser mayor que cero".into());
        }
        let (x0, (logic, sims)) = self.op_logic(None, None)?;
        let mut mem = Memory { x: x0.clone(), icap: vec![0.0; self.elems.len()], logic, sims };
        let h = stop / points as f64;
        let mut out = Sweep { x: vec![0.0], sol: vec![x0] };
        for k in 1..=points {
            let t = k as f64 * h;
            if k == 1 {
                // A short first step with Euler's rule: the capacitor currents are not known yet.
                self.step(&mut mem, h / 64.0, h / 64.0, false, 0)?;
                self.advance(&mut mem, t, h - h / 64.0, 0)?;
            } else {
                self.advance(&mut mem, t, h, 0)?;
            }
            out.x.push(t);
            out.sol.push(mem.x.clone());
        }
        Ok(out)
    }

    /// The operating point for each value of one source, from `from` to `to`.
    pub fn dc_sweep(&self, elem: usize, from: f64, to: f64, points: usize) -> Result<Sweep, String> {
        let mut work = self.clone();
        let mut out = Sweep::default();
        let (mut last, mut state) = (None, None);
        for k in 0..=points.max(1) {
            let v = from + (to - from) * k as f64 / points.max(1) as f64;
            match work.elems.get_mut(elem).map(|e| &mut e.1) {
                Some(Elem::V { wave, .. }) | Some(Elem::I { wave, .. }) => *wave = Wave::Dc(v),
                _ => return Err("el barrido necesita una fuente".into()),
            }
            // The digital parts keep their state from one point to the next: hysteresis shows.
            let (x, logic) = work.op_logic(last.take(), state.take())?;
            out.x.push(v);
            out.sol.push(x.clone());
            last = Some(x);
            state = Some(logic);
        }
        Ok(out)
    }

    /// The response to small sine signals around the operating point, at `points` frequencies
    /// spread evenly on a logarithmic scale. The input is every source with `ac` not zero.
    pub fn ac(&self, f1: f64, f2: f64, points: usize) -> Result<Ac, String> {
        if f1.is_nan() || f2.is_nan() || f1 <= 0.0 || f2 <= f1 {
            return Err("las frecuencias deben ser mayores que cero y la final mayor que la inicial".into());
        }
        let (x, (logic, _)) = self.op_logic(None, None)?;
        let (branches, size) = self.layout();
        let jac = self.build(&x, Mode::Dc { scale: 1.0 }, None, &logic);
        let mut out = Ac::default();
        for k in 0..points.max(2) {
            let f = f1 * (f2 / f1).powf(k as f64 / (points.max(2) - 1) as f64);
            let w = 2.0 * std::f64::consts::PI * f;
            let mut a: Vec<C64> = jac.a.iter().map(|v| C64::new(*v, 0.0)).collect();
            let mut b = vec![C64::default(); size];
            let mut add = |r: Option<usize>, c: Option<usize>, v: C64| {
                if let (Some(r), Some(c)) = (r, c) {
                    let cell = &mut a[r * size + c];
                    *cell = C64::new(cell.re + v.re, cell.im + v.im);
                }
            };
            for (i, (_, e)) in self.elems.iter().enumerate() {
                match *e {
                    Elem::C { a: p, b: q, c } => {
                        let y = C64::new(0.0, w * c);
                        let ny = C64::new(0.0, -w * c);
                        add(ix(p), ix(p), y);
                        add(ix(q), ix(q), y);
                        add(ix(p), ix(q), ny);
                        add(ix(q), ix(p), ny);
                    }
                    Elem::L { l, .. } => add(branches[i], branches[i], C64::new(0.0, -w * l)),
                    Elem::Xfmr { l1, l2, k, .. } => {
                        let (b1, b2) = (branches[i], branches[i].map(|b| b + 1));
                        let m = k.clamp(-0.9999, 0.9999) * (l1 * l2).sqrt();
                        add(b1, b1, C64::new(0.0, -w * l1));
                        add(b2, b2, C64::new(0.0, -w * l2));
                        add(b1, b2, C64::new(0.0, -w * m));
                        add(b2, b1, C64::new(0.0, -w * m));
                    }
                    Elem::V { ac, .. } => {
                        if let Some(r) = branches[i] {
                            b[r] = C64::new(ac, 0.0);
                        }
                    }
                    _ => {}
                }
            }
            let sol = solve_c(a, b).ok_or("el circuito no tiene solución en alterna")?;
            out.f.push(f);
            out.sol.push(sol);
        }
        Ok(out)
    }
}

/// A number as engineers write it: `4.7k`, `100n`, `2.2u`, `1Meg`, `10m`. `M` alone is mega and
/// `m` milli; letters after the multiplier (a unit) are ignored.
pub fn parse_value(text: &str) -> Option<f64> {
    let t = text.trim().replace(',', ".").replace('µ', "u");
    let end = t
        .char_indices()
        .find(|&(i, c)| {
            !(c.is_ascii_digit()
                || c == '.'
                || ((c == '-' || c == '+') && (i == 0 || t[..i].ends_with(['e', 'E'])))
                || ((c == 'e' || c == 'E') && t[i + 1..].starts_with(|d: char| d.is_ascii_digit() || d == '-' || d == '+')))
        })
        .map_or(t.len(), |(i, _)| i);
    let number: f64 = t[..end].parse().ok()?;
    let rest = &t[end..];
    let lower = rest.to_lowercase();
    let scale = if lower.starts_with("meg") || rest.starts_with('M') {
        1e6
    } else {
        match lower.chars().next() {
            Some('t') => 1e12,
            Some('g') => 1e9,
            Some('k') => 1e3,
            Some('m') => 1e-3,
            Some('u') => 1e-6,
            Some('n') => 1e-9,
            Some('p') => 1e-12,
            Some('f') => 1e-15,
            _ => 1.0,
        }
    };
    Some(number * scale)
}

/// A value with its multiplier and unit: `4.7 kΩ`, `-12.3 mV`.
pub fn format_value(v: f64, unit: &str) -> String {
    if v == 0.0 || !v.is_finite() {
        return format!("{v} {unit}");
    }
    let table = [(1e9, "G"), (1e6, "M"), (1e3, "k"), (1.0, ""), (1e-3, "m"), (1e-6, "µ"), (1e-9, "n"), (1e-12, "p")];
    let (scale, prefix) = table.iter().find(|(s, _)| v.abs() >= *s * 0.9995).copied().unwrap_or((1e-12, "p"));
    let x = v / scale;
    let digits = if x.abs() >= 100.0 {
        1
    } else if x.abs() >= 10.0 {
        2
    } else {
        3
    };
    let s = format!("{x:.digits$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    format!("{s} {prefix}{unit}")
}

/// Total harmonic distortion of a signal that repeats: the RMS of harmonics 2 to 20 over the
/// fundamental, measured over whole periods of the second half of the signal. None when it
/// does not repeat at least twice there.
pub fn thd(t: &[f64], y: &[f64]) -> Option<f64> {
    if t.len() < 16 || t.len() != y.len() {
        return None;
    }
    let from = t.partition_point(|v| *v < (t[0] + t[t.len() - 1]) / 2.0);
    let (t, y) = (&t[from..], &y[from..]);
    let m = measure(t, y)?;
    let f = m.freq?;
    let periods = ((t[t.len() - 1] - t[0]) * f + 1e-6).floor();
    if periods < 1.0 {
        return None;
    }
    let end = t[0] + periods / f;
    let harmonic = |k: f64| {
        let (mut re, mut im) = (0.0, 0.0);
        for (tw, yw) in t.windows(2).zip(y.windows(2)).take_while(|(tw, _)| tw[1] <= end + 1e-12) {
            let (dt, mid, v) = (tw[1] - tw[0], (tw[0] + tw[1]) / 2.0, (yw[0] + yw[1]) / 2.0 - m.mean);
            let w = 2.0 * std::f64::consts::PI * k * f * mid;
            re += v * w.cos() * dt;
            im += v * w.sin() * dt;
        }
        re.hypot(im)
    };
    let first = harmonic(1.0);
    (first > 1e-12).then(|| (2..=20).map(|k| harmonic(k as f64).powi(2)).sum::<f64>().sqrt() / first)
}

/// The harmonic content of a signal sampled evenly over `span` seconds: frequencies (multiples
/// of 1/span, from 0) and the amplitude at each.
pub fn spectrum(y: &[f64], span: f64, count: usize) -> (Vec<f64>, Vec<f64>) {
    // The last sample closes the window: it is the first of the next one.
    let n = y.len().saturating_sub(1);
    if n < 2 || span <= 0.0 {
        return (Vec::new(), Vec::new());
    }
    let count = count.min(n / 2);
    let mut f = Vec::with_capacity(count + 1);
    let mut a = Vec::with_capacity(count + 1);
    for k in 0..=count {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in y[..n].iter().enumerate() {
            let w = 2.0 * std::f64::consts::PI * (k * i) as f64 / n as f64;
            re += v * w.cos();
            im -= v * w.sin();
        }
        f.push(k as f64 / span);
        a.push(re.hypot(im) / n as f64 * if k == 0 { 1.0 } else { 2.0 });
    }
    (f, a)
}

/// What a signal measures over a stretch of time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub rms: f64,
    /// From its upward crossings of the mean; None when it does not repeat.
    pub freq: Option<f64>,
}

pub fn measure(t: &[f64], y: &[f64]) -> Option<Measure> {
    if t.len() < 2 || t.len() != y.len() {
        return None;
    }
    let (mut area, mut square) = (0.0, 0.0);
    for (tw, yw) in t.windows(2).zip(y.windows(2)) {
        let dt = tw[1] - tw[0];
        area += dt * (yw[1] + yw[0]) / 2.0;
        square += dt * (yw[1] * yw[1] + yw[0] * yw[0]) / 2.0;
    }
    let span = t[t.len() - 1] - t[0];
    let (min, max) = y.iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let mean = area / span;
    // Crossings count only when the signal moves enough to tell them from noise.
    let mut crossings = Vec::new();
    if max - min > 1e-9 * (1.0 + max.abs()) {
        let band = (max - min) * 0.05;
        let mut armed = y[0] < mean - band;
        for (tw, yw) in t.windows(2).zip(y.windows(2)) {
            if armed && yw[1] >= mean && yw[0] < mean {
                crossings.push(tw[0] + (tw[1] - tw[0]) * (mean - yw[0]) / (yw[1] - yw[0]));
                armed = false;
            } else if yw[1] < mean - band {
                armed = true;
            }
        }
    }
    let freq = (crossings.len() >= 2).then(|| (crossings.len() - 1) as f64 / (crossings[crossings.len() - 1] - crossings[0]));
    Some(Measure { min, max, mean, rms: (square / span).sqrt(), freq })
}
