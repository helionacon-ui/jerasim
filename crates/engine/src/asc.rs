//! Reads a schematic saved as text by a SPICE schematic editor (.asc: lines WIRE, FLAG, SYMBOL,
//! SYMATTR, TEXT) and writes it as a list of connections. Only the common symbols are known;
//! their pin positions are those of the standard symbol set, written here from its documentation.

use std::collections::HashMap;

type Pt = (i32, i32);

/// For each symbol known: the letter of its line and where its pins are before turning.
fn symbol(name: &str) -> Option<(char, &'static [Pt], &'static str)> {
    let base = name.rsplit(['\\', '/']).next().unwrap_or(name).to_lowercase();
    Some(match base.as_str() {
        "res" | "res2" => ('R', &[(16, 16), (16, 96)], ""),
        "cap" | "polcap" => ('C', &[(16, 0), (16, 64)], ""),
        "ind" | "ind2" => ('L', &[(16, 16), (16, 96)], ""),
        "voltage" | "battery" | "cell" => ('V', &[(0, 16), (0, 96)], ""),
        "current" => ('I', &[(0, 0), (0, 80)], ""),
        "diode" | "schottky" | "led" | "zener" => ('D', &[(16, 0), (16, 64)], "D"),
        "npn" | "npn2" | "npn3" | "npn4" => ('Q', &[(64, 0), (0, 48), (64, 96)], "NPN"),
        "pnp" | "pnp2" | "pnp4" => ('Q', &[(64, 96), (0, 48), (64, 0)], "PNP"),
        "nmos" | "nmos4" => ('M', &[(48, 0), (0, 80), (48, 96)], "NMOS"),
        "pmos" | "pmos4" => ('M', &[(48, 96), (0, 80), (48, 0)], "PMOS"),
        _ => return None,
    })
}

/// A pin of a symbol as it is placed: R0, R90, R180, R270 turn it; M0… mirror it first.
fn place(p: Pt, at: Pt, how: &str) -> Pt {
    let (mirror, turn) = (how.starts_with(['M', 'm']), how[1..].parse::<i32>().unwrap_or(0));
    let (x, y) = if mirror { (-p.0, p.1) } else { p };
    let (x, y) = match turn.rem_euclid(360) {
        90 => (-y, x),
        180 => (-x, -y),
        270 => (y, -x),
        _ => (x, y),
    };
    (at.0 + x, at.1 + y)
}

fn on_segment(p: Pt, a: Pt, b: Pt) -> bool {
    let cross = (b.0 - a.0) as i64 * (p.1 - a.1) as i64 - (b.1 - a.1) as i64 * (p.0 - a.0) as i64;
    cross == 0 && p.0 >= a.0.min(b.0) && p.0 <= a.0.max(b.0) && p.1 >= a.1.min(b.1) && p.1 <= a.1.max(b.1)
}

struct Sym {
    kind: String,
    at: Pt,
    how: String,
    attrs: HashMap<String, String>,
}

/// The schematic as a list of connections (text), ready for `spice::parse`.
pub fn to_netlist(text: &str) -> Result<String, String> {
    let mut wires: Vec<(Pt, Pt)> = Vec::new();
    let mut flags: Vec<(Pt, String)> = Vec::new();
    let mut syms: Vec<Sym> = Vec::new();
    let mut directives: Vec<String> = Vec::new();
    let int = |t: Option<&&str>, line: usize| t.and_then(|t| t.parse::<i32>().ok()).ok_or_else(|| format!("línea {line}: falta un número"));
    for (k, raw) in text.lines().enumerate() {
        let n = k + 1;
        let w: Vec<&str> = raw.split_whitespace().collect();
        match w.first().copied() {
            Some("WIRE") => wires.push(((int(w.get(1), n)?, int(w.get(2), n)?), (int(w.get(3), n)?, int(w.get(4), n)?))),
            Some("FLAG") => flags.push(((int(w.get(1), n)?, int(w.get(2), n)?), w.get(3).unwrap_or(&"0").to_string())),
            Some("SYMBOL") => syms.push(Sym {
                kind: w.get(1).unwrap_or(&"").to_string(),
                at: (int(w.get(2), n)?, int(w.get(3), n)?),
                how: w.get(4).unwrap_or(&"R0").to_string(),
                attrs: HashMap::new(),
            }),
            Some("SYMATTR") => {
                if let (Some(s), Some(key)) = (syms.last_mut(), w.get(1)) {
                    s.attrs.insert(key.to_string(), w[2..].join(" "));
                }
            }
            Some("TEXT") => {
                // «TEXT x y Left 2 !.tran 1m»: what follows the ! are directives, \n between them.
                if let Some(i) = raw.find('!') {
                    directives.extend(raw[i + 1..].split("\\n").map(|d| d.trim().to_string()).filter(|d| !d.is_empty()));
                }
            }
            _ => {}
        }
    }
    if syms.is_empty() {
        return Err("el archivo no tiene componentes (¿es un esquema .asc?)".into());
    }
    // Points that are joined: the ends of each wire, and any point that lies on a wire.
    let mut pts: Vec<Pt> = Vec::new();
    let id = |p: Pt, pts: &mut Vec<Pt>| {
        pts.iter().position(|q| *q == p).unwrap_or_else(|| {
            pts.push(p);
            pts.len() - 1
        })
    };
    let mut pins: Vec<Vec<usize>> = Vec::new();
    let mut lines_out: Vec<(usize, char, &'static str)> = Vec::new();
    for (si, s) in syms.iter().enumerate() {
        let Some((letter, offsets, default)) = symbol(&s.kind) else {
            return Err(format!(
                "no se conoce el símbolo «{}» (se admiten resistencias, condensadores, bobinas, fuentes, diodos y transistores)",
                s.kind
            ));
        };
        pins.push(offsets.iter().map(|o| id(place(*o, s.at, &s.how), &mut pts)).collect());
        lines_out.push((si, letter, default));
    }
    let flag_ids: Vec<(usize, String)> = flags.iter().map(|(p, name)| (id(*p, &mut pts), name.clone())).collect();
    let wire_ids: Vec<(usize, usize)> = wires.iter().map(|(a, b)| (id(*a, &mut pts), id(*b, &mut pts))).collect();
    let mut parent: Vec<usize> = (0..pts.len()).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for (k, (a, b)) in wire_ids.iter().enumerate() {
        let (ra, rb) = (find(&mut parent, *a), find(&mut parent, *b));
        parent[ra] = rb;
        for (i, point) in pts.iter().enumerate() {
            if on_segment(*point, wires[k].0, wires[k].1) {
                let (ri, rb) = (find(&mut parent, i), find(&mut parent, *b));
                parent[ri] = rb;
            }
        }
    }
    // Names: those of the flags (0 is ground), the rest numbered.
    let mut names: HashMap<usize, String> = HashMap::new();
    for (i, name) in &flag_ids {
        let root = find(&mut parent, *i);
        let entry = names.entry(root).or_insert_with(|| name.clone());
        if name == "0" {
            *entry = "0".into();
        }
    }
    let mut count = 0;
    let mut node = |i: usize, parent: &mut Vec<usize>| -> String {
        let root = find(parent, i);
        names
            .entry(root)
            .or_insert_with(|| {
                count += 1;
                format!("N{count:03}")
            })
            .clone()
    };
    let mut out = String::from("* Convertido de un esquema .asc\n");
    let mut ground = false;
    for (si, letter, default) in lines_out {
        let s = &syms[si];
        let nodes: Vec<String> = pins[si].iter().map(|p| node(*p, &mut parent)).collect();
        ground |= nodes.iter().any(|n| n == "0");
        let name = s.attrs.get("InstName").cloned().unwrap_or_else(|| format!("{letter}{}", si + 1));
        let name = if name.to_uppercase().starts_with(letter) { name } else { format!("{letter}{name}") };
        let mut value = s.attrs.get("Value").cloned().unwrap_or_else(|| default.to_string());
        if let Some(more) = s.attrs.get("Value2") {
            value = format!("{value} {more}");
        }
        if value.trim().is_empty() {
            return Err(format!("{name} no tiene valor"));
        }
        out.push_str(&format!("{name} {} {value}\n", nodes.join(" ")));
    }
    if !ground {
        return Err("el esquema no tiene toma de tierra".into());
    }
    for d in directives {
        out.push_str(&d);
        out.push('\n');
    }
    Ok(out)
}
