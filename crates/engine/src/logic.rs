//! Boolean functions: expressions, truth tables, minimisation (Quine–McCluskey with an exact
//! cover for the sizes a Karnaugh map handles) and the layout of the map itself.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A cell of a truth table: 0, 1 or «don't care».
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Val {
    #[default]
    Zero,
    One,
    X,
}

impl Val {
    pub fn next(self) -> Val {
        match self {
            Val::Zero => Val::One,
            Val::One => Val::X,
            Val::X => Val::Zero,
        }
    }
    pub fn symbol(self) -> &'static str {
        match self {
            Val::Zero => "0",
            Val::One => "1",
            Val::X => "X",
        }
    }
}

/// A product term: the minterms that agree with `value` on every bit not in `mask`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Implicant {
    pub value: u32,
    pub mask: u32,
}

impl Implicant {
    pub fn covers(&self, m: u32) -> bool {
        m & !self.mask == self.value
    }
    /// How many cells of the map the group takes.
    pub fn size(&self) -> u32 {
        1 << self.mask.count_ones()
    }
    pub fn literals(&self, n: usize) -> u32 {
        n as u32 - self.mask.count_ones()
    }
    /// The minterms of the group, in order.
    pub fn cells(&self, n: usize) -> Vec<u32> {
        (0..1u32 << n).filter(|&m| self.covers(m)).collect()
    }
}

/// Every prime implicant of the function that is 1 on `ones` and free on `dc`.
pub fn prime_implicants(ones: &[u32], dc: &[u32]) -> Vec<Implicant> {
    let mut level: BTreeSet<Implicant> = ones.iter().chain(dc).map(|&m| Implicant { value: m, mask: 0 }).collect();
    let mut primes = BTreeSet::new();
    while !level.is_empty() {
        let items: Vec<Implicant> = level.iter().copied().collect();
        let mut used = vec![false; items.len()];
        let mut next = BTreeSet::new();
        for i in 0..items.len() {
            for j in i + 1..items.len() {
                let (a, b) = (items[i], items[j]);
                let diff = a.value ^ b.value;
                if a.mask == b.mask && diff.count_ones() == 1 {
                    used[i] = true;
                    used[j] = true;
                    next.insert(Implicant { value: a.value & !diff, mask: a.mask | diff });
                }
            }
        }
        for (k, it) in items.iter().enumerate() {
            if !used[k] {
                primes.insert(*it);
            }
        }
        level = next;
    }
    // A group made only of don't-cares is of no use.
    primes.into_iter().filter(|p| ones.iter().any(|&m| p.covers(m))).collect()
}

/// The smallest sum of products: fewest groups, then fewest literals. `n` is the number of
/// variables. An empty answer is the constant 0; one group with every bit masked is the constant 1.
pub fn minimize(n: usize, ones: &[u32], dc: &[u32]) -> Vec<Implicant> {
    let primes = prime_implicants(ones, dc);
    let mut chosen: Vec<Implicant> = Vec::new();
    let mut left: Vec<u32> = ones.to_vec();
    left.sort_unstable();
    left.dedup();
    // Essential groups: the only one that covers some 1.
    loop {
        let essential = left.iter().find_map(|&m| {
            let mut covering = primes.iter().filter(|p| p.covers(m));
            match (covering.next(), covering.next()) {
                (Some(p), None) => Some(*p),
                _ => None,
            }
        });
        let Some(p) = essential else { break };
        chosen.push(p);
        left.retain(|&m| !p.covers(m));
    }
    if !left.is_empty() {
        let candidates: Vec<Implicant> = primes.iter().copied().filter(|p| !chosen.contains(p) && left.iter().any(|&m| p.covers(m))).collect();
        let mut best: Option<Vec<Implicant>> = None;
        let mut budget = 200_000u32;
        cover(n, &candidates, &left, &mut Vec::new(), &mut best, &mut budget);
        chosen.extend(best.unwrap_or_default());
    }
    chosen.sort_by_key(|p| (p.value, p.mask));
    chosen
}

fn cost(n: usize, set: &[Implicant]) -> (usize, u32) {
    (set.len(), set.iter().map(|p| p.literals(n)).sum())
}

/// Branch and bound over the 1s still uncovered, always on the one with the fewest options.
fn cover(n: usize, primes: &[Implicant], left: &[u32], picked: &mut Vec<Implicant>, best: &mut Option<Vec<Implicant>>, budget: &mut u32) {
    if left.is_empty() {
        if best.as_ref().is_none_or(|b| cost(n, picked) < cost(n, b)) {
            *best = Some(picked.clone());
        }
        return;
    }
    if let Some(b) = best
        && (picked.len() + 1 > b.len() || *budget == 0)
    {
        return;
    }
    *budget = budget.saturating_sub(1);
    let Some(&m) = left.iter().min_by_key(|&&m| primes.iter().filter(|p| p.covers(m)).count()) else { return };
    let mut options: Vec<Implicant> = primes.iter().copied().filter(|p| p.covers(m)).collect();
    options.sort_by_key(|p| std::cmp::Reverse(left.iter().filter(|&&x| p.covers(x)).count()));
    for p in options {
        let rest: Vec<u32> = left.iter().copied().filter(|&x| !p.covers(x)).collect();
        picked.push(p);
        cover(n, primes, &rest, picked, best, budget);
        picked.pop();
    }
}

/// One product as text: `A'B` (variables in order, the first is the most significant bit).
pub fn product_text(p: &Implicant, vars: &[String]) -> String {
    let n = vars.len();
    let mut s = String::new();
    for (i, v) in vars.iter().enumerate() {
        let bit = 1u32 << (n - 1 - i);
        if p.mask & bit == 0 {
            if !s.is_empty() && (v.chars().count() > 1 || s.chars().last().is_some_and(|c| c.is_ascii_digit())) {
                s.push('·');
            }
            s.push_str(v);
            if p.value & bit == 0 {
                s.push('\'');
            }
        }
    }
    if s.is_empty() { "1".into() } else { s }
}

/// A sum of products as text.
pub fn sop_text(groups: &[Implicant], vars: &[String]) -> String {
    if groups.is_empty() {
        return "0".into();
    }
    groups.iter().map(|g| product_text(g, vars)).collect::<Vec<_>>().join(" + ")
}

/// A product of sums from the groups of 0s (each group of 0s gives one sum).
pub fn pos_text(zero_groups: &[Implicant], vars: &[String]) -> String {
    if zero_groups.is_empty() {
        return "1".into();
    }
    let n = vars.len();
    let sums: Vec<String> = zero_groups
        .iter()
        .map(|g| {
            let lits: Vec<String> = vars
                .iter()
                .enumerate()
                .filter(|(i, _)| g.mask & (1 << (n - 1 - i)) == 0)
                .map(|(i, v)| if g.value & (1 << (n - 1 - i)) != 0 { format!("{v}'") } else { v.clone() })
                .collect();
            if lits.is_empty() { "0".to_string() } else { format!("({})", lits.join(" + ")) }
        })
        .collect();
    sums.join("·")
}

/// The 1s and the don't-cares of a table.
pub fn split(cells: &[Val]) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
    let pick = |v: Val| cells.iter().enumerate().filter(|(_, c)| **c == v).map(|(i, _)| i as u32).collect::<Vec<_>>();
    (pick(Val::One), pick(Val::Zero), pick(Val::X))
}

/// How a Karnaugh map of `n` variables is drawn: `maps` 4×4 (or smaller) maps side by side, the
/// first `map_vars` variables choosing the map, then the row variables, then the column ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KLayout {
    pub map_vars: usize,
    pub row_vars: usize,
    pub col_vars: usize,
}

impl KLayout {
    pub fn new(n: usize) -> KLayout {
        let (map_vars, row_vars, col_vars) = match n {
            0 | 1 => (0, 0, n),
            2 => (0, 1, 1),
            3 => (0, 1, 2),
            4 => (0, 2, 2),
            _ => (n - 4, 2, 2),
        };
        KLayout { map_vars, row_vars, col_vars }
    }
    pub fn maps(&self) -> usize {
        1 << self.map_vars
    }
    pub fn rows(&self) -> usize {
        1 << self.row_vars
    }
    pub fn cols(&self) -> usize {
        1 << self.col_vars
    }
    /// The minterm in a cell: rows and columns go in Gray order (00, 01, 11, 10).
    pub fn minterm(&self, map: usize, row: usize, col: usize) -> u32 {
        ((map << (self.row_vars + self.col_vars)) | (gray(row) << self.col_vars) | gray(col)) as u32
    }
}

pub fn gray(i: usize) -> usize {
    i ^ (i >> 1)
}

/// `value` as `bits` binary digits.
pub fn bits_text(value: u32, bits: usize) -> String {
    (0..bits).rev().map(|b| if value >> b & 1 == 1 { '1' } else { '0' }).collect()
}

/// A Boolean expression as written in class: `A'B + C(D ⊕ E)`.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Const(bool),
    Var(String),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Xor(Box<Expr>, Box<Expr>),
}

impl Expr {
    pub fn eval(&self, get: &dyn Fn(&str) -> bool) -> bool {
        match self {
            Expr::Const(b) => *b,
            Expr::Var(v) => get(v),
            Expr::Not(a) => !a.eval(get),
            Expr::And(a, b) => a.eval(get) && b.eval(get),
            Expr::Or(a, b) => a.eval(get) || b.eval(get),
            Expr::Xor(a, b) => a.eval(get) ^ b.eval(get),
        }
    }
    fn collect(&self, out: &mut BTreeSet<String>) {
        match self {
            Expr::Const(_) => {}
            Expr::Var(v) => {
                out.insert(v.clone());
            }
            Expr::Not(a) => a.collect(out),
            Expr::And(a, b) | Expr::Or(a, b) | Expr::Xor(a, b) => {
                a.collect(out);
                b.collect(out);
            }
        }
    }
    /// The variables, in alphabetical order (the first is the most significant).
    pub fn vars(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        self.collect(&mut set);
        set.into_iter().collect()
    }
    /// The whole truth table over `vars`.
    pub fn table(&self, vars: &[String]) -> Vec<Val> {
        let n = vars.len();
        (0..1u32 << n)
            .map(|m| {
                let get = |name: &str| vars.iter().position(|v| v == name).is_some_and(|i| m >> (n - 1 - i) & 1 == 1);
                if self.eval(&get) { Val::One } else { Val::Zero }
            })
            .collect()
    }
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

/// Reads an expression. NOT is `A'`, `!A`, `~A` or `¬A`; AND is `AB`, `A·B`, `A*B` or `A&B`;
/// OR is `A+B` or `A|B`; XOR is `A^B` or `A⊕B`. A name is one letter and, if wanted, digits
/// (`Q1`), so `AB` is A and B. Anything before an `=` is taken as the name of the function.
pub fn parse(src: &str) -> Result<Expr, String> {
    let body = src.rsplit('=').next().unwrap_or(src);
    let mut p = Parser { chars: body.chars().filter(|c| !c.is_whitespace()).collect(), pos: 0 };
    if p.chars.is_empty() {
        return Err("escribe una expresión, por ejemplo A'B + C".into());
    }
    let e = p.or()?;
    match p.peek() {
        None => Ok(e),
        Some(c) => Err(format!("no se esperaba «{c}» en la posición {}", p.pos + 1)),
    }
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn eat(&mut self, options: &[char]) -> bool {
        if self.peek().is_some_and(|c| options.contains(&c)) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn or(&mut self) -> Result<Expr, String> {
        let mut left = self.xor()?;
        while self.eat(&['+', '|']) {
            left = Expr::Or(Box::new(left), Box::new(self.xor()?));
        }
        Ok(left)
    }
    fn xor(&mut self) -> Result<Expr, String> {
        let mut left = self.and()?;
        while self.eat(&['^', '⊕']) {
            left = Expr::Xor(Box::new(left), Box::new(self.and()?));
        }
        Ok(left)
    }
    fn and(&mut self) -> Result<Expr, String> {
        let mut left = self.unary()?;
        loop {
            let explicit = self.eat(&['*', '·', '&', '.']);
            let starts = self.peek().is_some_and(|c| c.is_alphanumeric() || ['(', '!', '~', '¬'].contains(&c));
            if !explicit && !starts {
                return Ok(left);
            }
            left = Expr::And(Box::new(left), Box::new(self.unary()?));
        }
    }
    fn unary(&mut self) -> Result<Expr, String> {
        if self.eat(&['!', '~', '¬']) {
            return Ok(Expr::Not(Box::new(self.unary()?)));
        }
        let mut e = self.primary()?;
        while self.eat(&['\'', '’']) {
            e = Expr::Not(Box::new(e));
        }
        Ok(e)
    }
    fn primary(&mut self) -> Result<Expr, String> {
        match self.peek() {
            Some('(') => {
                self.pos += 1;
                let e = self.or()?;
                if !self.eat(&[')']) {
                    return Err("falta cerrar un paréntesis".into());
                }
                Ok(e)
            }
            Some('0') => {
                self.pos += 1;
                Ok(Expr::Const(false))
            }
            Some('1') => {
                self.pos += 1;
                Ok(Expr::Const(true))
            }
            Some(c) if c.is_alphabetic() => {
                let mut name = String::from(c);
                self.pos += 1;
                while let Some(d) = self.peek().filter(|d| d.is_ascii_digit() || *d == '_') {
                    name.push(d);
                    self.pos += 1;
                }
                Ok(Expr::Var(name))
            }
            Some(c) => Err(format!("no se esperaba «{c}» en la posición {}", self.pos + 1)),
            None => Err("la expresión termina a medias".into()),
        }
    }
}

/// The circuit of a minimal function in two levels: a switch for each variable, an inverter
/// for each one used negated, a gate for each group and one more that joins them, into a LED.
/// From groups of 1s it is a sum of products (ANDs into an OR); from groups of 0s, a product
/// of sums (ORs into an AND), as `pos_text` writes it.
pub fn two_level(vars: &[String], groups: &[Implicant], product_of_sums: bool) -> crate::circuit::Circuit {
    use crate::circuit::{Circuit, Kind};
    let n = vars.len();
    let mut c = Circuit::default();
    let switches: Vec<u32> = vars.iter().enumerate().map(|(i, v)| c.add(Kind::Switch, [40.0, 60.0 + 100.0 * i as f32], v)).collect();
    let led = c.add(Kind::Led, [760.0, 60.0 + 50.0 * groups.len().max(1) as f32], "F");
    // A gate over these sources, or several in a row when there are more than a gate takes.
    fn join(c: &mut Circuit, make: fn(u8) -> Kind, mut sources: Vec<(u32, u8)>, at: [f32; 2]) -> (u32, u8) {
        let mut x = at[0];
        while sources.len() > 1 {
            let mut next = Vec::new();
            for (k, chunk) in sources.chunks(8).enumerate() {
                if chunk.len() == 1 {
                    next.push(chunk[0]);
                    continue;
                }
                let gate = c.add(make(chunk.len() as u8), [x, at[1] + 200.0 * k as f32], "");
                for (pin, source) in chunk.iter().enumerate() {
                    c.connect(*source, (gate, pin as u8));
                }
                next.push((gate, 0));
            }
            sources = next;
            x += 140.0;
        }
        sources[0]
    }
    type Gate = fn(u8) -> Kind;
    let (inner, outer): (Gate, Gate) = if product_of_sums { (Kind::Or, Kind::And) } else { (Kind::And, Kind::Or) };
    let mut inverted: Vec<Option<u32>> = vec![None; n];
    let mut terms: Vec<(u32, u8)> = Vec::new();
    for (k, g) in groups.iter().enumerate() {
        let mut literals = Vec::new();
        for i in 0..n {
            let bit = 1 << (n - 1 - i);
            if g.mask & bit != 0 {
                continue;
            }
            // In a product the variable goes plain where the group has a 1; in a sum, where it has a 0.
            let plain = (g.value & bit != 0) != product_of_sums;
            literals.push(if plain {
                (switches[i], 0)
            } else {
                let not = *inverted[i].get_or_insert_with(|| {
                    let id = c.add(Kind::Not, [190.0, 100.0 + 100.0 * i as f32], "");
                    c.connect((switches[i], 0), (id, 0));
                    id
                });
                (not, 0)
            });
        }
        if literals.is_empty() {
            // A group that covers the whole map: the function is a constant.
            literals.push((c.add(if product_of_sums { Kind::Zero } else { Kind::One }, [340.0, 60.0], ""), 0));
        }
        terms.push(join(&mut c, inner, literals, [360.0, 50.0 + 100.0 * k as f32]));
    }
    let out = if terms.is_empty() {
        (c.add(if product_of_sums { Kind::One } else { Kind::Zero }, [360.0, 60.0], ""), 0)
    } else {
        join(&mut c, outer, terms, [560.0, 60.0 + 50.0 * (groups.len() as f32 - 1.0)])
    };
    c.connect(out, (led, 0));
    c
}
