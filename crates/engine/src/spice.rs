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

pub fn parse(text: &str) -> Result<Parsed, String> {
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
    let mut models: HashMap<String, Model> = HashMap::new();
    for (_, line) in &lines {
        let w = words(line);
        if w.first().is_some_and(|f| f == ".model") && w.len() >= 3 {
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
    }
    let mut out = Parsed { nodes: vec!["0".into()], ..Default::default() };
    let node = |name: &str, nodes: &mut Vec<String>| -> usize {
        if name == "0" || name == "gnd" {
            return 0;
        }
        nodes.iter().position(|n| n == name).unwrap_or_else(|| {
            nodes.push(name.to_string());
            nodes.len() - 1
        })
    };
    for (n, line) in &lines {
        let w = words(line);
        let Some(first) = w.first() else { continue };
        let need = |count: usize| if w.len() < count { Err(format!("línea {n}: faltan datos en «{line}»")) } else { Ok(()) };
        let num = |t: &String| parse_value(t).ok_or_else(|| format!("línea {n}: «{t}» no es un número"));
        if let Some(dot) = first.strip_prefix('.') {
            match dot {
                "op" => out.directive = Some(Directive::Op),
                "tran" => {
                    need(2)?;
                    // «.tran paso final» or «.tran final».
                    out.directive = Some(Directive::Tran { stop: num(w.get(2).filter(|t| parse_value(t).is_some()).unwrap_or(&w[1]))? });
                }
                "ac" => {
                    need(5)?;
                    out.directive = Some(Directive::Ac { f1: num(&w[3])?, f2: num(&w[4])? });
                }
                "dc" => {
                    need(4)?;
                    out.directive = Some(Directive::Dc { source: w[1].clone(), from: num(&w[2])?, to: num(&w[3])? });
                }
                _ => {}
            }
            continue;
        }
        let model = |name: Option<&String>| name.and_then(|m| models.get(m)).cloned().unwrap_or_default();
        let elem = match first.chars().next() {
            Some('r') => {
                need(4)?;
                Elem::R { a: node(&w[1], &mut out.nodes), b: node(&w[2], &mut out.nodes), r: num(&w[3])? }
            }
            Some('c') => {
                need(4)?;
                Elem::C { a: node(&w[1], &mut out.nodes), b: node(&w[2], &mut out.nodes), c: num(&w[3])? }
            }
            Some('l') => {
                need(4)?;
                Elem::L { a: node(&w[1], &mut out.nodes), b: node(&w[2], &mut out.nodes), l: num(&w[3])? }
            }
            Some('v') => {
                need(3)?;
                let (wave, ac) = source(&w[3..], *n)?;
                Elem::V { p: node(&w[1], &mut out.nodes), n: node(&w[2], &mut out.nodes), wave, ac }
            }
            Some('i') => {
                need(3)?;
                let (wave, _) = source(&w[3..], *n)?;
                Elem::I { p: node(&w[1], &mut out.nodes), n: node(&w[2], &mut out.nodes), wave }
            }
            Some('d') => {
                need(3)?;
                let m = model(w.get(3));
                let g = |k: &str, d: f64| m.params.get(k).copied().unwrap_or(d);
                Elem::D { a: node(&w[1], &mut out.nodes), k: node(&w[2], &mut out.nodes), is: g("is", 1e-14), n: g("n", 1.0) }
            }
            Some('q') => {
                need(5)?;
                let m = model(w.get(4));
                let g = |k: &str, d: f64| m.params.get(k).copied().unwrap_or(d);
                Elem::Bjt {
                    c: node(&w[1], &mut out.nodes),
                    b: node(&w[2], &mut out.nodes),
                    e: node(&w[3], &mut out.nodes),
                    pnp: m.kind == "pnp",
                    is: g("is", 1e-14),
                    bf: g("bf", 100.0),
                    br: g("br", 1.0),
                }
            }
            Some('m') => {
                need(5)?;
                // With or without the substrate node before the model.
                let m = model(w.get(5).or(w.get(4)));
                let g = |k: &str, d: f64| m.params.get(k).copied().unwrap_or(d);
                Elem::Mos {
                    d: node(&w[1], &mut out.nodes),
                    g: node(&w[2], &mut out.nodes),
                    s: node(&w[3], &mut out.nodes),
                    pch: m.kind == "pmos",
                    kp: g("kp", 2e-3),
                    vt: g("vto", 1.0),
                    lambda: g("lambda", 0.0),
                }
            }
            _ => return Err(format!("línea {n}: no se conoce el tipo de «{}» (se admiten R, C, L, V, I, D, Q y M)", w[0])),
        };
        out.net.elems.push((w[0].to_uppercase(), elem));
    }
    out.net.nodes = out.nodes.len();
    if out.net.elems.is_empty() {
        return Err("la lista no tiene ningún componente".into());
    }
    Ok(out)
}

/// Parses and runs a list of connections; plots every node (the first eight).
pub fn run(text: &str) -> Result<Output, String> {
    let p = parse(text)?;
    let net = &p.net;
    let nodes: Vec<(String, usize)> = (1..net.nodes).map(|i| (p.nodes[i].clone(), i)).take(8).collect();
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
                if let Some(i) = net.current(&x, k).filter(|_| !matches!(e, Elem::I { .. })) {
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
