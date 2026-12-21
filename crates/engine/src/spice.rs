//! Circuits written as a list of connections, in the usual text form: one part per line (its
//! name, its nodes, its value), `.model` lines for diodes and transistors, and a line for the
//! analysis (`.op`, `.tran`, `.ac`, `.dc`). The first letter of a name says what the part is.

use crate::analog::{Elem, Netlist, Wave, format_value, parse_value};
use crate::schematic::{Output, Trace, unwrap_phase};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Directive {
    Op,
    Tran { stop: f64 },
    Ac { f1: f64, f2: f64 },
    Dc { source: String, from: f64, to: f64 },
}

#[derive(Clone, Debug, Default)]
pub struct Parsed {
    pub net: Netlist,
    /// Node names; the first is ground.
    pub nodes: Vec<String>,
    pub directive: Option<Directive>,
    /// «.step param NAME list …»: the parameter and the values to try.
    pub step: Option<(String, Vec<f64>)>,
}

#[derive(Clone, Default)]
struct Model {
    kind: String,
    params: HashMap<String, f64>,
}

/// Splits a line into words; parentheses, commas and `=` only separate.
fn words(line: &str) -> Vec<String> {
    line.replace(['(', ')', ',', '='], " ").split_whitespace().map(str::to_lowercase).collect()
}

fn source(tokens: &[String], line: usize) -> Result<(Wave, f64), String> {
    let num = |t: &String| parse_value(t).ok_or_else(|| format!("línea {line}: «{t}» no es un número"));
    let mut wave = Wave::Dc(0.0);
    let mut ac = 0.0;
    let mut i = 0;
    while i < tokens.len() {
        let rest = &tokens[i + 1..];
        let take = |n: usize| -> Result<Vec<f64>, String> { rest.iter().take_while(|t| parse_value(t).is_some()).take(n).map(num).collect() };
        match tokens[i].as_str() {
            "dc" => {
                if let Some(v) = rest.first() {
                    wave = Wave::Dc(num(v)?);
                    i += 1;
                }
            }
            "ac" => {
                ac = rest.first().and_then(|t| parse_value(t)).unwrap_or(1.0);
                i += usize::from(rest.first().is_some_and(|t| parse_value(t).is_some()));
            }
            "sin" | "sine" => {
                let v = take(3)?;
                if v.len() < 3 {
                    return Err(format!("línea {line}: SIN necesita continua, amplitud y frecuencia"));
                }
                wave = Wave::Sine { offset: v[0], amp: v[1], freq: v[2] };
                i += rest.iter().take_while(|t| parse_value(t).is_some()).count();
            }
            "pulse" => {
                let v = take(7)?;
                if v.len() < 2 {
                    return Err(format!("línea {line}: PULSE necesita al menos los dos niveles"));
                }
                let g = |k: usize, d: f64| v.get(k).copied().unwrap_or(d);
                wave = Wave::Pulse { v1: v[0], v2: v[1], delay: g(2, 0.0), rise: g(3, 1e-9), fall: g(4, 1e-9), width: g(5, 1e-3), period: g(6, 0.0) };
                i += v.len();
            }
            t => {
                if let Some(v) = parse_value(t) {
                    wave = Wave::Dc(v);
                } else {
                    return Err(format!("línea {line}: no se entiende «{t}» en la fuente"));
                }
            }
        }
        i += 1;
    }
    Ok((wave, ac))
}

/// Lines with their number in the text.
type Lines = Vec<(usize, String)>;
/// A subcircuit: its pins and its lines.
type Subckt = (Vec<String>, Lines);

/// What is being built while the lines are read.
struct Reader<'a> {
    models: &'a HashMap<String, Model>,
    subckts: &'a HashMap<String, Subckt>,
    out: Parsed,
    /// Coupled coils to join once every coil is known: (first, second, coupling, line).
    couplings: Vec<(String, String, f64, usize)>,
    /// Sources driven by a current, to join to their voltage source: (element, source, line).
    senses: Vec<(usize, String, usize)>,
}

impl Reader<'_> {
    fn node(&mut self, name: &str, prefix: &str, map: &HashMap<String, String>) -> usize {
        let full = match map.get(name) {
            Some(outer) => outer.clone(),
            None if name == "0" || name == "gnd" => "0".to_string(),
            None => format!("{prefix}{name}"),
        };
        if full == "0" {
            return 0;
        }
        self.out.nodes.iter().position(|n| *n == full).unwrap_or_else(|| {
            self.out.nodes.push(full);
            self.out.nodes.len() - 1
        })
    }

    /// The model of a diode or transistor: one of the list's own, one of the library, or
    /// (for names like NPN or PMOS) the plain one of that kind.
    fn model(&self, name: Option<&String>) -> Model {
        let Some(name) = name else { return Model::default() };
        if let Some(m) = self.models.get(name) {
            return m.clone();
        }
        match crate::library::find(name) {
            Some(m) => Model { kind: m.kind.to_string(), params: m.params.iter().map(|(k, v)| (k.to_string(), *v)).collect() },
            None => Model { kind: name.clone(), params: HashMap::new() },
        }
    }

    fn lines(&mut self, lines: &[(usize, String)], prefix: &str, map: &HashMap<String, String>, depth: u32) -> Result<(), String> {
        for (n, line) in lines {
            let n = *n;
            let w = words(line);
            let Some(first) = w.first() else { continue };
            let need = |count: usize| if w.len() < count { Err(format!("línea {n}: faltan datos en «{line}»")) } else { Ok(()) };
            let num = |t: &String| parse_value(t).ok_or_else(|| format!("línea {n}: «{t}» no es un número"));
            if let Some(dot) = first.strip_prefix('.') {
                if !prefix.is_empty() {
                    continue;
                }
                match dot {
                    "op" => self.out.directive = Some(Directive::Op),
                    "tran" => {
                        need(2)?;
                        // «.tran paso final» or «.tran final».
                        self.out.directive = Some(Directive::Tran { stop: num(w.get(2).filter(|t| parse_value(t).is_some()).unwrap_or(&w[1]))? });
                    }
                    "ac" => {
                        need(5)?;
                        self.out.directive = Some(Directive::Ac { f1: num(&w[3])?, f2: num(&w[4])? });
                    }
                    "dc" => {
                        need(4)?;
                        self.out.directive = Some(Directive::Dc { source: w[1].clone(), from: num(&w[2])?, to: num(&w[3])? });
                    }
                    "temp" => {
                        need(2)?;
                        self.out.net.temp = num(&w[1])?;
                    }
                    _ => {}
                }
                continue;
            }
            let name = format!("{prefix}{}", w[0]).to_uppercase();
            // Capacitances inside a diode or transistor, added after it.
            let mut extra: Vec<(&str, usize, usize, f64)> = Vec::new();
            let nd = |k: usize, r: &mut Self| r.node(&w[k], prefix, map);
            let elem = match first.chars().next() {
                Some('r') => {
                    need(4)?;
                    Elem::R { a: nd(1, self), b: nd(2, self), r: num(&w[3])? }
                }
                Some('c') => {
                    need(4)?;
                    Elem::C { a: nd(1, self), b: nd(2, self), c: num(&w[3])? }
                }
                Some('l') => {
                    need(4)?;
                    Elem::L { a: nd(1, self), b: nd(2, self), l: num(&w[3])? }
                }
                Some('k') => {
                    need(4)?;
                    self.couplings.push((format!("{prefix}{}", w[1]).to_uppercase(), format!("{prefix}{}", w[2]).to_uppercase(), num(&w[3])?, n));
                    continue;
                }
                Some('v') => {
                    need(3)?;
                    let (wave, ac) = source(&w[3..], n)?;
                    Elem::V { p: nd(1, self), n: nd(2, self), wave, ac }
                }
                Some('i') => {
                    need(3)?;
                    let (wave, _) = source(&w[3..], n)?;
                    Elem::I { p: nd(1, self), n: nd(2, self), wave }
                }
                Some('e') => {
                    need(6)?;
                    Elem::E { p: nd(1, self), n: nd(2, self), cp: nd(3, self), cn: nd(4, self), gain: num(&w[5])? }
                }
                Some('g') => {
                    need(6)?;
                    Elem::G { p: nd(1, self), n: nd(2, self), cp: nd(3, self), cn: nd(4, self), gm: num(&w[5])? }
                }
                Some('f') | Some('h') => {
                    need(5)?;
                    self.senses.push((self.out.net.elems.len(), format!("{prefix}{}", w[3]).to_uppercase(), n));
                    let (p, nn, gain) = (nd(1, self), nd(2, self), num(&w[4])?);
                    if first.starts_with('f') { Elem::F { p, n: nn, ctrl: 0, gain } } else { Elem::H { p, n: nn, ctrl: 0, gain } }
                }
                Some('d') => {
                    need(3)?;
                    let m = self.model(w.get(3));
                    let g = |k: &str, d: f64| m.params.get(k).copied().unwrap_or(d);
                    let (a, k) = (nd(1, self), nd(2, self));
                    extra.push(("cj", a, k, g("cjo", 0.0)));
                    Elem::D { a: nd(1, self), k: nd(2, self), is: g("is", 1e-14), n: g("n", 1.0), bv: g("bv", 0.0) }
                }
                Some('q') => {
                    need(5)?;
                    let m = self.model(w.get(4));
                    let g = |k: &str, d: f64| m.params.get(k).copied().unwrap_or(d);
                    let (c, b, e) = (nd(1, self), nd(2, self), nd(3, self));
                    extra.push(("cbe", b, e, g("cje", 0.0)));
                    extra.push(("cbc", b, c, g("cjc", 0.0)));
                    Elem::Bjt {
                        c: nd(1, self),
                        b: nd(2, self),
                        e: nd(3, self),
                        pnp: m.kind == "pnp",
                        is: g("is", 1e-14),
                        bf: g("bf", 100.0),
                        br: g("br", 1.0),
                    }
                }
                Some('m') => {
                    need(5)?;
                    // With or without the substrate node before the model.
                    let m = self.model(w.get(5).or(w.get(4)));
                    let g = |k: &str, d: f64| m.params.get(k).copied().unwrap_or(d);
                    let (d, gate, src) = (nd(1, self), nd(2, self), nd(3, self));
                    extra.push(("cgs", gate, src, g("cgs", 0.0)));
                    extra.push(("cgd", gate, d, g("cgd", 0.0)));
                    Elem::Mos {
                        d: nd(1, self),
                        g: nd(2, self),
                        s: nd(3, self),
                        pch: m.kind == "pmos",
                        kp: g("kp", 2e-3),
                        vt: g("vto", 1.0).abs(),
                        lambda: g("lambda", 0.0),
                    }
                }
                Some('x') => {
                    need(3)?;
                    let sub = &w[w.len() - 1];
                    let pins = &w[1..w.len() - 1];
                    if let Some((formal, body)) = self.subckts.get(sub) {
                        if formal.len() != pins.len() {
                            return Err(format!("línea {n}: «{sub}» tiene {} terminales y se le dan {}", formal.len(), pins.len()));
                        }
                        if depth > 8 {
                            return Err(format!("línea {n}: los subcircuitos se llaman unos a otros sin fin"));
                        }
                        let mut inner = HashMap::new();
                        for (f, actual) in formal.iter().zip(pins) {
                            let k = self.node(actual, prefix, map);
                            inner.insert(f.clone(), self.out.nodes[k].clone());
                        }
                        let (body, inner_prefix) = (body.clone(), format!("{prefix}{}.", w[0]));
                        self.lines(&body, &inner_prefix, &inner, depth + 1)?;
                    } else if let Some(m) = crate::library::find(sub).filter(|m| m.kind == "opamp" && (pins.len() == 3 || pins.len() == 5)) {
                        // «X1 entrada+ entrada− salida MODELO», or with the two supply pins in between.
                        let (p, nn, o) = (nd(1, self), nd(2, self), nd(pins.len(), self));
                        self.out.net.nodes = self.out.nodes.len();
                        crate::schematic::add_opamp(&mut self.out.net, &name, p, nn, o, m.get("gain", 1e5), m.get("vsat", 13.0), m.get("gbw", 0.0));
                        crate::schematic::real_opamp(&mut self.out.net, &name, p, nn, m.get("vos", 0.0), m.get("ib", 0.0), m.get("sr", 0.0));
                        while self.out.nodes.len() < self.out.net.nodes {
                            let k = self.out.nodes.len();
                            self.out.nodes.push(format!("{name}.{k}").to_lowercase());
                        }
                    } else {
                        return Err(format!(
                            "línea {n}: no se encuentra el subcircuito «{sub}» (pega su .subckt en la lista, o usa un modelo de la biblioteca)"
                        ));
                    }
                    continue;
                }
                _ => return Err(format!("línea {n}: no se conoce el tipo de «{}» (se admiten R, C, L, K, V, I, E, F, G, H, D, Q, M y X)", w[0])),
            };
            self.out.net.elems.push((name.clone(), elem));
            for (which, a, b, c) in extra {
                crate::schematic::cap(&mut self.out.net, &name, which, a, b, c);
            }
        }
        Ok(())
    }
}

/// The value of an expression with numbers (4.7k), parameters, + - * / and parentheses.
fn eval(text: &str, params: &HashMap<String, f64>) -> Option<f64> {
    struct P<'a> {
        t: &'a [u8],
        i: usize,
        params: &'a HashMap<String, f64>,
    }
    impl P<'_> {
        fn skip(&mut self) {
            while self.t.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
                self.i += 1;
            }
        }
        fn sum(&mut self) -> Option<f64> {
            let mut v = self.product()?;
            loop {
                self.skip();
                match self.t.get(self.i) {
                    Some(b'+') => {
                        self.i += 1;
                        v += self.product()?;
                    }
                    Some(b'-') => {
                        self.i += 1;
                        v -= self.product()?;
                    }
                    _ => return Some(v),
                }
            }
        }
        fn product(&mut self) -> Option<f64> {
            let mut v = self.atom()?;
            loop {
                self.skip();
                match self.t.get(self.i) {
                    Some(b'*') => {
                        self.i += 1;
                        v *= self.atom()?;
                    }
                    Some(b'/') => {
                        self.i += 1;
                        v /= self.atom()?;
                    }
                    _ => return Some(v),
                }
            }
        }
        fn atom(&mut self) -> Option<f64> {
            self.skip();
            match self.t.get(self.i)? {
                b'(' => {
                    self.i += 1;
                    let v = self.sum()?;
                    self.skip();
                    (self.t.get(self.i) == Some(&b')')).then(|| self.i += 1)?;
                    Some(v)
                }
                b'-' => {
                    self.i += 1;
                    self.atom().map(|v| -v)
                }
                _ => {
                    let from = self.i;
                    while self.t.get(self.i).is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_')) {
                        // The sign of an exponent belongs to the number: 1e-3.
                        if matches!(self.t[self.i], b'e' | b'E')
                            && self.t[from].is_ascii_digit()
                            && matches!(self.t.get(self.i + 1), Some(b'-' | b'+'))
                        {
                            self.i += 1;
                        }
                        self.i += 1;
                    }
                    let word = std::str::from_utf8(&self.t[from..self.i]).ok()?.to_lowercase();
                    self.params
                        .get(&word)
                        .copied()
                        .or_else(|| word.starts_with(|c: char| c.is_ascii_digit() || c == '.').then(|| parse_value(&word)).flatten())
                }
            }
        }
    }
    let mut p = P { t: text.as_bytes(), i: 0, params };
    let v = p.sum()?;
    p.skip();
    (p.i == text.len() && v.is_finite()).then_some(v)
}

pub fn parse(text: &str) -> Result<Parsed, String> {
    parse_with(text, None)
}

/// Parses a list; `set` gives one parameter a value whatever its `.param` line says.
fn parse_with(text: &str, set: Option<(&str, f64)>) -> Result<Parsed, String> {
    // Join continuation lines (those that start with +) and drop comments.
    let mut lines: Vec<(usize, String)> = Vec::new();
    for (k, raw) in text.lines().enumerate() {
        let line = raw.split(';').next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('*') {
            continue;
        }
        match (line.strip_prefix('+'), lines.last_mut()) {
            (Some(more), Some(last)) => {
                last.1.push(' ');
                last.1.push_str(more);
            }
            _ => lines.push((k + 1, line.to_string())),
        }
    }
    // Parameters: «.param R=1k C={1/(6.28*R*1k)}», used anywhere as {R} or {2*R}.
    let mut params: HashMap<String, f64> = HashMap::new();
    let mut step = None;
    for (n, line) in &lines {
        let lower = line.to_lowercase();
        if let Some(rest) = lower.strip_prefix(".param") {
            let flat = rest.replace(['{', '}'], " ");
            let mut names: Vec<(String, String)> = Vec::new();
            for piece in flat.split('=') {
                // Each piece is «value of the one before» and then «name of the next».
                let piece = piece.trim();
                let (value, name) = match piece.rsplit_once(char::is_whitespace) {
                    Some((v, name)) if !names.is_empty() => (v.trim(), name.trim()),
                    _ if names.is_empty() => ("", piece),
                    _ => (piece, ""),
                };
                if let Some(last) = names.last_mut() {
                    last.1 = if name.is_empty() { piece.to_string() } else { value.to_string() };
                }
                if !name.is_empty() {
                    names.push((name.to_string(), String::new()));
                }
            }
            for (name, value) in names {
                let v = match set.filter(|s| s.0 == name) {
                    Some((_, v)) => v,
                    None => eval(&value, &params).ok_or_else(|| format!("línea {n}: no se puede calcular el parámetro «{name}» («{value}»)"))?,
                };
                params.insert(name, v);
            }
        } else if lower.starts_with(".step") {
            let w = words(line);
            // «.step param R list 1k 2k 5k»
            let at =
                w.iter().position(|t| t == "list").ok_or_else(|| format!("línea {n}: de .step solo se admite «.step param NOMBRE list v1 v2 …»"))?;
            let name = w.get(at.wrapping_sub(1)).filter(|_| at >= 2).ok_or_else(|| format!("línea {n}: a .step le falta el nombre del parámetro"))?;
            let values: Vec<f64> = w[at + 1..].iter().filter_map(|t| parse_value(t)).collect();
            step = Some((name.clone(), values));
        }
    }
    if let Some((name, v)) = set {
        params.insert(name.to_string(), v);
    }
    let mut lines: Vec<(usize, String)> =
        lines.into_iter().filter(|(_, l)| !l.to_lowercase().starts_with(".param") && !l.to_lowercase().starts_with(".step")).collect();
    for (n, line) in &mut lines {
        while let Some(open) = line.find('{') {
            let close = line[open..].find('}').map(|k| open + k).ok_or_else(|| format!("línea {n}: falta cerrar una llave"))?;
            let v = eval(&line[open + 1..close], &params).ok_or_else(|| format!("línea {n}: no se puede calcular «{}»", &line[open..=close]))?;
            line.replace_range(open..=close, &format!("{v:e}"));
        }
    }
    let mut models: HashMap<String, Model> = HashMap::new();
    let mut subckts: HashMap<String, Subckt> = HashMap::new();
    let mut top: Vec<(usize, String)> = Vec::new();
    let mut open: Option<(String, Vec<String>, Lines)> = None;
    for (n, line) in lines {
        let w = words(&line);
        match w.first().map(String::as_str) {
            Some(".model") if w.len() >= 3 => {
                let mut m = Model { kind: w[2].clone(), params: HashMap::new() };
                for pair in w[3..].chunks(2) {
                    if let [key, value] = pair
                        && let Some(v) = parse_value(value)
                    {
                        m.params.insert(key.clone(), v);
                    }
                }
                models.insert(w[1].clone(), m);
            }
            Some(".subckt") if w.len() >= 2 => {
                // Parameters (name=value) after the pins are not nodes.
                let pins: Vec<String> = line
                    .split_whitespace()
                    .skip(2)
                    .take_while(|t| !t.contains('=') && !t.eq_ignore_ascii_case("params:"))
                    .map(str::to_lowercase)
                    .collect();
                open = Some((w[1].clone(), pins, Vec::new()));
            }
            Some(".ends") => {
                if let Some((name, pins, body)) = open.take() {
                    subckts.insert(name, (pins, body));
                }
            }
            _ => match &mut open {
                Some(sub) => sub.2.push((n, line)),
                None => top.push((n, line)),
            },
        }
    }
    let mut r = Reader {
        models: &models,
        subckts: &subckts,
        out: Parsed { nodes: vec!["0".into()], step, ..Default::default() },
        couplings: Vec::new(),
        senses: Vec::new(),
    };
    r.lines(&top, "", &HashMap::new(), 0)?;
    // Sources driven by a current find the voltage source that measures it.
    for (at, source, n) in std::mem::take(&mut r.senses) {
        let ctrl = r.out.net.elems.iter().position(|(name, e)| *name == source && matches!(e, Elem::V { .. }));
        let ctrl = ctrl.ok_or_else(|| format!("línea {n}: la corriente de control debe ser la de una fuente de tensión que exista («{source}»)"))?;
        if let Some((_, Elem::F { ctrl: c, .. } | Elem::H { ctrl: c, .. })) = r.out.net.elems.get_mut(at) {
            *c = ctrl;
        }
    }
    // Coupled coils become one transformer.
    for (a, b, k, n) in std::mem::take(&mut r.couplings) {
        let find = |name: &str, elems: &[(String, Elem)]| elems.iter().position(|(e, x)| e == name && matches!(x, Elem::L { .. }));
        let (Some(ia), Some(ib)) = (find(&a, &r.out.net.elems), find(&b, &r.out.net.elems)) else {
            return Err(format!("línea {n}: el acoplamiento necesita dos bobinas que existan ({a} y {b})"));
        };
        if let (Elem::L { a: p1, b: n1, l: l1 }, Elem::L { a: p2, b: n2, l: l2 }) = (r.out.net.elems[ia].1.clone(), r.out.net.elems[ib].1.clone()) {
            r.out.net.elems[ia].1 = Elem::Xfmr { p1, n1, p2, n2, l1, l2, k };
            r.out.net.elems.remove(ib);
        }
    }
    let mut out = r.out;
    out.net.nodes = out.nodes.len();
    if out.net.elems.is_empty() {
        return Err("la lista no tiene ningún componente".into());
    }
    Ok(out)
}

/// A subcircuit on its own, as a list: its text and one use of it on nodes called jsp0, jsp1…
/// (the pins, in order), so that whoever takes it can tell pins from inner nodes.
pub fn expand(text: &str, name: &str, pins: usize) -> Result<Parsed, String> {
    let nodes: Vec<String> = (0..pins).map(|k| format!("jsp{k}")).collect();
    parse(&format!("{text}\nXjs {} {name}\n", nodes.join(" ")))
}

/// Parses and runs a list of connections; plots every node (the first eight). With a `.step`
/// line it runs once for each value of the parameter, with all the results together.
pub fn run(text: &str) -> Result<Output, String> {
    let p = parse(text)?;
    let Some((name, values)) = p.step.clone() else { return run_one(p) };
    let mut all: Option<Output> = None;
    for v in values.iter().take(12) {
        let tag = format!(" [{name}={}]", format_value(*v, "").replace(' ', ""));
        let mut out = run_one(parse_with(text, Some((&name, *v)))?)?;
        match &mut out {
            Output::Op { lines, .. } => lines.iter_mut().for_each(|l| l.0.push_str(&tag)),
            Output::Plot { traces, phase, .. } => traces.iter_mut().chain(phase.iter_mut()).for_each(|t| t.name.push_str(&tag)),
        }
        all = Some(match (all, out) {
            (Some(Output::Op { mut lines, pins }), Output::Op { lines: more, .. }) => {
                lines.extend(more);
                Output::Op { lines, pins }
            }
            (Some(Output::Plot { title, x_name, x_unit, log_x, x, mut traces, mut phase }), Output::Plot { traces: more, phase: more_phase, .. }) => {
                traces.extend(more);
                phase.extend(more_phase);
                Output::Plot { title, x_name, x_unit, log_x, x, traces, phase }
            }
            (_, out) => out,
        });
    }
    all.ok_or_else(|| "a .step le faltan los valores".into())
}

fn run_one(p: Parsed) -> Result<Output, String> {
    let net = &p.net;
    // Nodes inside subcircuits and amplifiers are left out.
    let nodes: Vec<(String, usize)> = (1..net.nodes).filter(|i| !p.nodes[*i].contains('.')).map(|i| (p.nodes[i].clone(), i)).take(8).collect();
    let volts = |sweep: &crate::analog::Sweep| -> Vec<Trace> {
        nodes
            .iter()
            .map(|(name, n)| Trace { name: format!("V({name})"), unit: "V", y: sweep.sol.iter().map(|s| net.volt(s, *n)).collect() })
            .collect()
    };
    match p.directive.clone().unwrap_or(Directive::Op) {
        Directive::Op => {
            let x = net.op()?;
            let mut lines: Vec<(String, String)> =
                nodes.iter().map(|(name, n)| (format!("V({name})"), format_value(net.volt(&x, *n), "V"))).collect();
            for (k, (name, e)) in net.elems.iter().enumerate() {
                if let Some(i) = net.current(&x, k).filter(|_| !matches!(e, Elem::I { .. }) && !name.contains('.')) {
                    lines.push((format!("I({name})"), format_value(i, "A")));
                }
            }
            Ok(Output::Op { lines, pins: Vec::new() })
        }
        Directive::Tran { stop } => {
            let sweep = net.tran(stop, 1000)?;
            Ok(Output::Plot {
                title: "Transitorio".into(),
                x_name: "t".into(),
                x_unit: "s",
                log_x: false,
                traces: volts(&sweep),
                x: sweep.x,
                phase: Vec::new(),
            })
        }
        Directive::Dc { source, from, to } => {
            let elem = net
                .elems
                .iter()
                .position(|(name, _)| name.eq_ignore_ascii_case(&source))
                .ok_or_else(|| format!("no hay ninguna fuente llamada «{source}»"))?;
            let sweep = net.dc_sweep(elem, from, to, 200)?;
            Ok(Output::Plot {
                title: "Barrido en continua".into(),
                x_name: source.to_uppercase(),
                x_unit: "V",
                log_x: false,
                traces: volts(&sweep),
                x: sweep.x,
                phase: Vec::new(),
            })
        }
        Directive::Ac { f1, f2 } => {
            let ac = net.ac(f1, f2, 241)?;
            let traces = nodes
                .iter()
                .map(|(name, n)| Trace {
                    name: format!("V({name})"),
                    unit: "dB",
                    y: ac.sol.iter().map(|s| 20.0 * net.volt_c(s, *n).abs().max(1e-12).log10()).collect(),
                })
                .collect();
            let phase = nodes
                .iter()
                .map(|(name, n)| Trace { name: format!("V({name})"), unit: "°", y: unwrap_phase(ac.sol.iter().map(|s| net.volt_c(s, *n).deg())) })
                .collect();
            Ok(Output::Plot { title: "Respuesta en frecuencia (Bode)".into(), x_name: "f".into(), x_unit: "Hz", log_x: true, x: ac.f, traces, phase })
        }
    }
}

pub const EXAMPLE: &str = "* Filtro RC paso bajo: respuesta al escalón
V1 ent 0 PULSE(0 5 0 1u 1u 5m 10m)
R1 ent sal 1k
C1 sal 0 1u
.tran 20m
* Otras opciones: .op   .ac dec 20 1 100k   .dc V1 0 5 0.1
";
