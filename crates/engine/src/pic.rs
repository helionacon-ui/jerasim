//! A small PIC16F84A: a forgiving assembler for the common mid-range instruction subset and a
//! simple emulator (W, STATUS with banking, FSR/INDF, an 8-level stack, TMR0 with its prescaler,
//! PORTA/PORTB with TRIS, a TMR0/RB0 interrupt and a basic data EEPROM). It drives a virtual
//! board: the input pins are switches and the output pins are LEDs.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The editable program (just its source text).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pic {
    pub source: String,
}

impl Default for Pic {
    fn default() -> Self {
        Pic {
            source: "        org 0\n        bsf   STATUS,RP0   ; banco 1\n        clrf  TRISB         ; PORTB salidas\n        bcf   STATUS,RP0   ; banco 0\n        clrf  PORTB\nbucle   incf  PORTB,F       ; cuenta en PORTB\n        goto  bucle\n".into(),
        }
    }
}

/// A decoded instruction. `f` is the 7-bit file address in the instruction; `d` true stores the
/// result in the file register, false in W.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Movlw(u8),
    Movwf(u8),
    Movf(u8, bool),
    Clrf(u8),
    Clrw,
    Addlw(u8),
    Sublw(u8),
    Addwf(u8, bool),
    Subwf(u8, bool),
    Andlw(u8),
    Andwf(u8, bool),
    Iorlw(u8),
    Iorwf(u8, bool),
    Xorlw(u8),
    Xorwf(u8, bool),
    Comf(u8, bool),
    Incf(u8, bool),
    Decf(u8, bool),
    Incfsz(u8, bool),
    Decfsz(u8, bool),
    Rlf(u8, bool),
    Rrf(u8, bool),
    Swapf(u8, bool),
    Bcf(u8, u8),
    Bsf(u8, u8),
    Btfsc(u8, u8),
    Btfss(u8, u8),
    Goto(u16),
    Call(u16),
    Return,
    Retlw(u8),
    Retfie,
    Nop,
    Sleep,
}

const PROG: usize = 1024;

/// The assembled program: an instruction (or none) at each word address, the source line each
/// one came from, the labels, and any errors found.
#[derive(Clone, Debug, Default)]
pub struct Program {
    pub code: Vec<Option<Op>>,
    pub line_at: Vec<Option<usize>>,
    pub labels: BTreeMap<String, u16>,
    pub errors: Vec<String>,
}

/// Predefined names (the SFRs and their bits) so programs read like the datasheet.
fn builtins() -> BTreeMap<String, i64> {
    let mut m = BTreeMap::new();
    for (k, v) in [
        ("INDF", 0x00),
        ("TMR0", 0x01),
        ("PCL", 0x02),
        ("STATUS", 0x03),
        ("FSR", 0x04),
        ("PORTA", 0x05),
        ("PORTB", 0x06),
        ("EEDATA", 0x08),
        ("EEADR", 0x09),
        ("PCLATH", 0x0A),
        ("INTCON", 0x0B),
        ("OPTION_REG", 0x81),
        ("TRISA", 0x85),
        ("TRISB", 0x86),
        ("EECON1", 0x88),
        ("EECON2", 0x89),
        // STATUS bits
        ("C", 0),
        ("DC", 1),
        ("Z", 2),
        ("PD", 3),
        ("TO", 4),
        ("RP0", 5),
        ("RP1", 6),
        ("IRP", 7),
        // INTCON bits
        ("RBIF", 0),
        ("INTF", 1),
        ("T0IF", 2),
        ("RBIE", 3),
        ("INTE", 4),
        ("T0IE", 5),
        ("GIE", 7),
        // OPTION bits
        ("PS0", 0),
        ("PS1", 1),
        ("PS2", 2),
        ("PSA", 3),
        ("T0SE", 4),
        ("T0CS", 5),
        ("INTEDG", 6),
        ("W", 0),
        ("F", 1),
    ] {
        m.insert(k.to_string(), v);
    }
    m
}

/// Reads a number: 0x1F, h'1F', b'1010', d'10', .10 (decimal), 'A', or a symbol.
fn number(tok: &str, sym: &BTreeMap<String, i64>) -> Option<i64> {
    let t = tok.trim();
    if t.is_empty() {
        return None;
    }
    let low = t.to_ascii_lowercase();
    let quoted = |s: &str| s.trim_matches(|c| c == '\'' || c == '"').to_string();
    if let Some(h) = low.strip_prefix("0x") {
        i64::from_str_radix(h, 16).ok()
    } else if let Some(h) = low.strip_prefix("h'").or_else(|| low.strip_prefix("h\"")) {
        i64::from_str_radix(&quoted(h), 16).ok()
    } else if let Some(b) = low.strip_prefix("b'").or_else(|| low.strip_prefix("b\"")) {
        i64::from_str_radix(&quoted(b), 2).ok()
    } else if let Some(d) = low.strip_prefix("d'").or_else(|| low.strip_prefix("d\"")) {
        quoted(d).parse().ok()
    } else if let Some(d) = t.strip_prefix('.') {
        d.parse().ok()
    } else if t.starts_with('\'') && t.len() >= 3 {
        t.chars().nth(1).map(|c| c as i64)
    } else if let Ok(n) = t.parse::<i64>() {
        Some(n)
    } else if let Some(v) = sym.get(t) {
        Some(*v)
    } else {
        // Some assemblers write a bare hex like 1Fh.
        low.strip_suffix('h').and_then(|h| i64::from_str_radix(h, 16).ok())
    }
}

/// Evaluate a tiny expression: a number/symbol, optionally `a+b` or `a-b` (used in TRIS masks).
fn expr(tok: &str, sym: &BTreeMap<String, i64>) -> Option<i64> {
    let t = tok.trim();
    for (i, c) in t.char_indices().skip(1) {
        if c == '+' || c == '-' {
            let a = number(&t[..i], sym)?;
            let b = expr(&t[i + 1..], sym)?;
            return Some(if c == '+' { a + b } else { a - b });
        }
    }
    number(t, sym)
}

/// Assembles the source. Unknown directives (list, #include, __config…) are ignored.
pub fn assemble(src: &str) -> Program {
    let mut sym = builtins();
    // Row: (address, source-line, mnemonic lowercased, operand tokens).
    let mut rows: Vec<(u16, usize, String, Vec<String>)> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut addr: u16 = 0;
    let mut in_cblock = false;
    let mut cblock_next: i64 = 0;

    let is_mnemonic = |m: &str| MNEMONICS.contains(&m);

    for (ln, raw) in src.lines().enumerate() {
        let line = raw.split(';').next().unwrap_or("").trim_end();
        let body = line.trim();
        if body.is_empty() {
            continue;
        }
        if in_cblock {
            if body.eq_ignore_ascii_case("endc") {
                in_cblock = false;
                continue;
            }
            for name in body.split([',', ' ', '\t']).filter(|s| !s.is_empty()) {
                if let Some((n, off)) = name.split_once(':') {
                    sym.insert(n.to_string(), cblock_next + off.trim().parse::<i64>().unwrap_or(0));
                } else {
                    sym.insert(name.to_string(), cblock_next);
                }
                cblock_next += 1;
            }
            continue;
        }

        // A label is a leading token with a colon, or a leading name that is not a mnemonic.
        let mut rest = body;
        let had_leading_ws = line.starts_with([' ', '\t']);
        let first = body.split_whitespace().next().unwrap_or("");
        if let Some(lbl) = first.strip_suffix(':') {
            sym.insert(lbl.to_string(), addr as i64);
            rest = body[first.len()..].trim_start();
        } else if !had_leading_ws
            && !is_mnemonic(&first.to_ascii_lowercase())
            && !first.eq_ignore_ascii_case("org")
            && !first.eq_ignore_ascii_case("cblock")
        {
            // `NAME equ value`, `NAME  instr…`, or a bare label on its own line.
            let after = body[first.len()..].trim_start();
            let second = after.split_whitespace().next().unwrap_or("");
            if second.eq_ignore_ascii_case("equ") || second == "=" {
                let val = after[second.len()..].trim();
                match expr(val, &sym) {
                    Some(v) => {
                        sym.insert(first.to_string(), v);
                    }
                    None => errors.push(format!("Línea {}: no entiendo el valor «{val}».", ln + 1)),
                }
                continue;
            }
            sym.insert(first.to_string(), addr as i64);
            rest = after;
        }
        if rest.is_empty() {
            continue;
        }

        let mut it = rest.splitn(2, |c: char| c.is_whitespace());
        let mn = it.next().unwrap_or("").to_ascii_lowercase();
        let args: Vec<String> = it.next().unwrap_or("").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();

        match mn.as_str() {
            "org" => {
                if let Some(v) = args.first().and_then(|a| expr(a, &sym)) {
                    addr = v as u16;
                }
            }
            "cblock" => {
                in_cblock = true;
                cblock_next = args.first().and_then(|a| expr(a, &sym)).unwrap_or(0);
            }
            "end" | "list" | "radix" | "processor" | "__config" | "#include" | "#define" | "errorlevel" | "constant" | "banksel" | "pagesel"
            | "udata" | "code" => {}
            _ if is_mnemonic(&mn) => {
                rows.push((addr, ln, mn, args));
                addr = addr.wrapping_add(1);
            }
            _ => errors.push(format!("Línea {}: no conozco «{mn}».", ln + 1)),
        }
    }

    let mut code = vec![None; PROG];
    let mut line_at = vec![None; PROG];
    for (a, ln, mn, args) in &rows {
        let ai = *a as usize;
        if ai >= PROG {
            errors.push(format!("Línea {}: dirección fuera de memoria.", ln + 1));
            continue;
        }
        match encode(mn, args, &sym) {
            Ok(op) => {
                code[ai] = Some(op);
                line_at[ai] = Some(*ln);
            }
            Err(e) => errors.push(format!("Línea {}: {e}.", ln + 1)),
        }
    }
    // User labels (symbols that are not built-ins) for display.
    let built = builtins();
    let labels = sym.into_iter().filter(|(k, _)| !built.contains_key(k)).map(|(k, v)| (k, v as u16)).collect();
    Program { code, line_at, labels, errors }
}

const MNEMONICS: &[&str] = &[
    "movlw", "movwf", "movf", "clrf", "clrw", "addlw", "sublw", "addwf", "subwf", "andlw", "andwf", "iorlw", "iorwf", "xorlw", "xorwf", "comf",
    "incf", "decf", "incfsz", "decfsz", "rlf", "rrf", "swapf", "bcf", "bsf", "btfsc", "btfss", "goto", "call", "return", "retlw", "retfie", "nop",
    "sleep", "clrwdt",
];

fn encode(mn: &str, args: &[String], sym: &BTreeMap<String, i64>) -> Result<Op, String> {
    let f = |i: usize| -> Result<u8, String> {
        let a = args.get(i).ok_or("falta un operando")?;
        expr(a, sym).map(|v| (v as u8) & 0x7F).ok_or_else(|| format!("no entiendo «{a}»"))
    };
    let k = |i: usize| -> Result<u8, String> {
        let a = args.get(i).ok_or("falta el literal")?;
        expr(a, sym).map(|v| v as u8).ok_or_else(|| format!("no entiendo «{a}»"))
    };
    let bit = |i: usize| -> Result<u8, String> {
        let a = args.get(i).ok_or("falta el número de bit")?;
        expr(a, sym).map(|v| (v as u8) & 7).ok_or_else(|| format!("no entiendo «{a}»"))
    };
    // The destination: w/0 → W, f/1 → file; default is file, as MPASM does.
    let d = |i: usize| -> Result<bool, String> {
        match args.get(i) {
            None => Ok(true),
            Some(a) => {
                let a = a.trim();
                if a.eq_ignore_ascii_case("w") || a == "0" {
                    Ok(false)
                } else if a.eq_ignore_ascii_case("f") || a == "1" {
                    Ok(true)
                } else {
                    Err(format!("el destino debe ser W o F, no «{a}»"))
                }
            }
        }
    };
    Ok(match mn {
        "movlw" => Op::Movlw(k(0)?),
        "movwf" => Op::Movwf(f(0)?),
        "movf" => Op::Movf(f(0)?, d(1)?),
        "clrf" => Op::Clrf(f(0)?),
        "clrw" => Op::Clrw,
        "addlw" => Op::Addlw(k(0)?),
        "sublw" => Op::Sublw(k(0)?),
        "addwf" => Op::Addwf(f(0)?, d(1)?),
        "subwf" => Op::Subwf(f(0)?, d(1)?),
        "andlw" => Op::Andlw(k(0)?),
        "andwf" => Op::Andwf(f(0)?, d(1)?),
        "iorlw" => Op::Iorlw(k(0)?),
        "iorwf" => Op::Iorwf(f(0)?, d(1)?),
        "xorlw" => Op::Xorlw(k(0)?),
        "xorwf" => Op::Xorwf(f(0)?, d(1)?),
        "comf" => Op::Comf(f(0)?, d(1)?),
        "incf" => Op::Incf(f(0)?, d(1)?),
        "decf" => Op::Decf(f(0)?, d(1)?),
        "incfsz" => Op::Incfsz(f(0)?, d(1)?),
        "decfsz" => Op::Decfsz(f(0)?, d(1)?),
        "rlf" => Op::Rlf(f(0)?, d(1)?),
        "rrf" => Op::Rrf(f(0)?, d(1)?),
        "swapf" => Op::Swapf(f(0)?, d(1)?),
        "bcf" => Op::Bcf(f(0)?, bit(1)?),
        "bsf" => Op::Bsf(f(0)?, bit(1)?),
        "btfsc" => Op::Btfsc(f(0)?, bit(1)?),
        "btfss" => Op::Btfss(f(0)?, bit(1)?),
        "goto" => Op::Goto(k_addr(args, sym)?),
        "call" => Op::Call(k_addr(args, sym)?),
        "return" => Op::Return,
        "retlw" => Op::Retlw(k(0)?),
        "retfie" => Op::Retfie,
        "nop" => Op::Nop,
        "clrwdt" => Op::Nop,
        "sleep" => Op::Sleep,
        _ => return Err(format!("«{mn}» no está")),
    })
}

fn k_addr(args: &[String], sym: &BTreeMap<String, i64>) -> Result<u16, String> {
    let a = args.first().ok_or("falta la etiqueta")?;
    expr(a, sym).map(|v| v as u16 & 0x1FFF).ok_or_else(|| format!("etiqueta «{a}» sin definir"))
}

// ---- The processor ----

/// STATUS bits.
const C: u8 = 0;
const DC: u8 = 1;
const Z: u8 = 2;
const RP0: u8 = 5;
/// INTCON bits.
const INTF: u8 = 1;
const T0IF: u8 = 2;
const INTE: u8 = 4;
const T0IE: u8 = 5;
const GIE: u8 = 7;

#[derive(Clone, Debug)]
pub struct Cpu {
    pub w: u8,
    pub pc: u16,
    pub status: u8,
    pub fsr: u8,
    pub pclath: u8,
    pub intcon: u8,
    pub option: u8,
    pub tmr0: u8,
    pub trisa: u8,
    pub trisb: u8,
    pub porta_lat: u8,
    pub portb_lat: u8,
    /// The level on the input pins, set from the board (switches).
    pub porta_pin: u8,
    pub portb_pin: u8,
    pub ram: [u8; 128],
    pub eedata: u8,
    pub eeadr: u8,
    pub eecon1: u8,
    pub eeprom: [u8; 64],
    pub stack: Vec<u16>,
    pub cycles: u64,
    pub presc: u16,
    pub halted: bool,
    pub steps: u64,
}

impl Default for Cpu {
    fn default() -> Self {
        Cpu {
            w: 0,
            pc: 0,
            status: 0,
            fsr: 0,
            pclath: 0,
            intcon: 0,
            option: 0xFF,
            tmr0: 0,
            trisa: 0x1F,
            trisb: 0xFF,
            porta_lat: 0,
            portb_lat: 0,
            porta_pin: 0,
            portb_pin: 0,
            ram: [0; 128],
            eedata: 0,
            eeadr: 0,
            eecon1: 0,
            eeprom: [0; 64],
            stack: Vec::new(),
            cycles: 0,
            presc: 0,
            halted: false,
            steps: 0,
        }
    }
}

fn bit(v: u8, b: u8) -> bool {
    v >> b & 1 == 1
}
fn set_bit(v: &mut u8, b: u8, on: bool) {
    if on {
        *v |= 1 << b;
    } else {
        *v &= !(1 << b);
    }
}

impl Cpu {
    pub fn new() -> Cpu {
        Cpu::default()
    }

    fn flag(&self, b: u8) -> bool {
        bit(self.status, b)
    }
    fn set_flag(&mut self, b: u8, on: bool) {
        set_bit(&mut self.status, b, on);
    }
    fn set_z(&mut self, v: u8) {
        self.set_flag(Z, v == 0);
    }

    /// A PORT as seen by a read: input bits come from the pins, output bits from the latch.
    fn port_read(lat: u8, pin: u8, tris: u8) -> u8 {
        (pin & tris) | (lat & !tris)
    }
    pub fn porta(&self) -> u8 {
        Self::port_read(self.porta_lat, self.porta_pin, self.trisa) & 0x1F
    }
    pub fn portb(&self) -> u8 {
        Self::port_read(self.portb_lat, self.portb_pin, self.trisb)
    }
    /// Whether a port bit is configured as an output (0 in TRIS).
    pub fn is_output(&self, port: u8, b: u8) -> bool {
        let tris = if port == 0 { self.trisa } else { self.trisb };
        !bit(tris, b)
    }

    /// Absolute read of a register by its bank-resolved address.
    fn read_abs(&self, a: u8) -> u8 {
        match a {
            0x00 | 0x80 => {
                if self.fsr == 0 {
                    0
                } else {
                    self.read_abs(self.fsr)
                }
            }
            0x01 => self.tmr0,
            0x81 => self.option,
            0x02 | 0x82 => self.pc as u8,
            0x03 | 0x83 => self.status,
            0x04 | 0x84 => self.fsr,
            0x05 => self.porta(),
            0x85 => self.trisa,
            0x06 => self.portb(),
            0x86 => self.trisb,
            0x08 => self.eedata,
            0x88 => self.eecon1,
            0x09 => self.eeadr,
            0x0A | 0x8A => self.pclath,
            0x0B | 0x8B => self.intcon,
            _ => self.ram[(a & 0x7F) as usize],
        }
    }

    fn write_abs(&mut self, a: u8, v: u8) {
        match a {
            0x00 | 0x80 => {
                if self.fsr != 0 {
                    let f = self.fsr;
                    self.write_abs(f, v);
                }
            }
            0x01 => {
                self.tmr0 = v;
                self.presc = 0;
            }
            0x81 => self.option = v,
            0x02 | 0x82 => self.pc = (self.pc & 0x1F00) | v as u16,
            0x03 | 0x83 => self.status = v,
            0x04 | 0x84 => self.fsr = v,
            0x05 => self.porta_lat = v,
            0x85 => self.trisa = v,
            0x06 => self.portb_lat = v,
            0x86 => self.trisb = v,
            0x08 => self.eedata = v,
            0x88 => {
                self.eecon1 = v;
                if bit(v, 0) {
                    // RD: read EEPROM into EEDATA.
                    self.eedata = self.eeprom[(self.eeadr & 0x3F) as usize];
                }
                if bit(v, 1) {
                    // WR: write EEDATA (simplified: immediate).
                    self.eeprom[(self.eeadr & 0x3F) as usize] = self.eedata;
                }
            }
            0x09 => self.eeadr = v,
            0x0A | 0x8A => self.pclath = v,
            0x0B | 0x8B => self.intcon = v,
            _ => self.ram[(a & 0x7F) as usize] = v,
        }
    }

    /// Read/write a file register named by the 7-bit field in the instruction (bank from RP0).
    fn read_f(&self, f: u8) -> u8 {
        if f == 0 {
            return self.read_abs(0x00);
        }
        let a = if self.flag(RP0) { 0x80 | f } else { f };
        self.read_abs(a)
    }
    fn write_f(&mut self, f: u8, v: u8) {
        if f == 0 {
            self.write_abs(0x00, v);
            return;
        }
        let a = if self.flag(RP0) { 0x80 | f } else { f };
        self.write_abs(a, v);
    }
    /// Where a byte result goes: back to the file register, or to W.
    fn store(&mut self, f: u8, d: bool, v: u8) {
        if d {
            self.write_f(f, v);
        } else {
            self.w = v;
        }
    }

    fn add(&mut self, a: u8, b: u8) -> u8 {
        let sum = a as u16 + b as u16;
        self.set_flag(C, sum > 0xFF);
        self.set_flag(DC, (a & 0xF) + (b & 0xF) > 0xF);
        let r = sum as u8;
        self.set_z(r);
        r
    }
    fn sub(&mut self, a: u8, b: u8) -> u8 {
        // a - b (PIC: C = 1 when there is no borrow).
        self.set_flag(C, a >= b);
        self.set_flag(DC, (a & 0xF) >= (b & 0xF));
        let r = a.wrapping_sub(b);
        self.set_z(r);
        r
    }

    /// Advance TMR0 by `cyc` instruction cycles, honouring the prescaler, and flag an overflow.
    fn tick_tmr0(&mut self, cyc: u16) {
        if bit(self.option, 5) {
            return; // T0CS=1: counting an external pin, not modelled.
        }
        let thr: u16 = if bit(self.option, 3) { 1 } else { 1 << ((self.option & 7) + 1) };
        self.presc += cyc;
        while self.presc >= thr {
            self.presc -= thr;
            let (t, ov) = self.tmr0.overflowing_add(1);
            self.tmr0 = t;
            if ov {
                set_bit(&mut self.intcon, T0IF, true);
            }
        }
    }

    /// One instruction. Returns the source line it ran, for highlighting.
    pub fn step(&mut self, prog: &Program) -> Option<usize> {
        if self.halted {
            return None;
        }
        let pci = self.pc as usize;
        let Some(op) = prog.code.get(pci).copied().flatten() else {
            self.halted = true;
            return None;
        };
        let line = prog.line_at.get(pci).copied().flatten();
        self.pc = self.pc.wrapping_add(1);
        let mut cyc = 1u16;
        match op {
            Op::Movlw(k) => self.w = k,
            Op::Movwf(f) => self.write_f(f, self.w),
            Op::Movf(f, d) => {
                let v = self.read_f(f);
                self.set_z(v);
                self.store(f, d, v);
            }
            Op::Clrf(f) => {
                self.write_f(f, 0);
                self.set_flag(Z, true);
            }
            Op::Clrw => {
                self.w = 0;
                self.set_flag(Z, true);
            }
            Op::Addlw(k) => self.w = self.add(self.w, k),
            Op::Sublw(k) => self.w = self.sub(k, self.w),
            Op::Addwf(f, d) => {
                let v = self.add(self.read_f(f), self.w);
                self.store(f, d, v);
            }
            Op::Subwf(f, d) => {
                let v = self.sub(self.read_f(f), self.w);
                self.store(f, d, v);
            }
            Op::Andlw(k) => {
                self.w &= k;
                self.set_z(self.w);
            }
            Op::Andwf(f, d) => {
                let v = self.read_f(f) & self.w;
                self.set_z(v);
                self.store(f, d, v);
            }
            Op::Iorlw(k) => {
                self.w |= k;
                self.set_z(self.w);
            }
            Op::Iorwf(f, d) => {
                let v = self.read_f(f) | self.w;
                self.set_z(v);
                self.store(f, d, v);
            }
            Op::Xorlw(k) => {
                self.w ^= k;
                self.set_z(self.w);
            }
            Op::Xorwf(f, d) => {
                let v = self.read_f(f) ^ self.w;
                self.set_z(v);
                self.store(f, d, v);
            }
            Op::Comf(f, d) => {
                let v = !self.read_f(f);
                self.set_z(v);
                self.store(f, d, v);
            }
            Op::Incf(f, d) => {
                let v = self.read_f(f).wrapping_add(1);
                self.set_z(v);
                self.store(f, d, v);
            }
            Op::Decf(f, d) => {
                let v = self.read_f(f).wrapping_sub(1);
                self.set_z(v);
                self.store(f, d, v);
            }
            Op::Incfsz(f, d) => {
                let v = self.read_f(f).wrapping_add(1);
                self.store(f, d, v);
                if v == 0 {
                    self.skip();
                    cyc = 2;
                }
            }
            Op::Decfsz(f, d) => {
                let v = self.read_f(f).wrapping_sub(1);
                self.store(f, d, v);
                if v == 0 {
                    self.skip();
                    cyc = 2;
                }
            }
            Op::Rlf(f, d) => {
                let v = self.read_f(f);
                let r = (v << 1) | self.flag(C) as u8;
                self.set_flag(C, bit(v, 7));
                self.store(f, d, r);
            }
            Op::Rrf(f, d) => {
                let v = self.read_f(f);
                let r = (v >> 1) | ((self.flag(C) as u8) << 7);
                self.set_flag(C, bit(v, 0));
                self.store(f, d, r);
            }
            Op::Swapf(f, d) => {
                let v = self.read_f(f);
                self.store(f, d, v.rotate_left(4));
            }
            Op::Bcf(f, b) => {
                let v = self.read_f(f) & !(1 << b);
                self.write_f(f, v);
            }
            Op::Bsf(f, b) => {
                let v = self.read_f(f) | (1 << b);
                self.write_f(f, v);
            }
            Op::Btfsc(f, b) => {
                if !bit(self.read_f(f), b) {
                    self.skip();
                    cyc = 2;
                }
            }
            Op::Btfss(f, b) => {
                if bit(self.read_f(f), b) {
                    self.skip();
                    cyc = 2;
                }
            }
            Op::Goto(a) => {
                self.pc = (a & 0x7FF) | ((self.pclath as u16 & 0x18) << 8);
                cyc = 2;
            }
            Op::Call(a) => {
                self.stack.push(self.pc);
                if self.stack.len() > 8 {
                    self.stack.remove(0);
                }
                self.pc = (a & 0x7FF) | ((self.pclath as u16 & 0x18) << 8);
                cyc = 2;
            }
            Op::Return => {
                self.pc = self.stack.pop().unwrap_or(0);
                cyc = 2;
            }
            Op::Retlw(k) => {
                self.w = k;
                self.pc = self.stack.pop().unwrap_or(0);
                cyc = 2;
            }
            Op::Retfie => {
                self.pc = self.stack.pop().unwrap_or(0);
                set_bit(&mut self.intcon, GIE, true);
                cyc = 2;
            }
            Op::Nop => {}
            Op::Sleep => self.halted = true,
        }
        self.cycles += cyc as u64;
        self.steps += 1;
        self.tick_tmr0(cyc);
        self.service_interrupt();
        line
    }

    fn skip(&mut self) {
        self.pc = self.pc.wrapping_add(1);
    }

    /// If interrupts are enabled and one is pending, jump to the vector at 0x0004.
    fn service_interrupt(&mut self) {
        if !bit(self.intcon, GIE) {
            return;
        }
        let tmr0 = bit(self.intcon, T0IE) && bit(self.intcon, T0IF);
        let int = bit(self.intcon, INTE) && bit(self.intcon, INTF);
        if tmr0 || int {
            self.stack.push(self.pc);
            if self.stack.len() > 8 {
                self.stack.remove(0);
            }
            set_bit(&mut self.intcon, GIE, false);
            self.pc = 0x0004;
        }
    }

    pub fn set_pin(&mut self, port: u8, b: u8, on: bool) {
        let pin = if port == 0 { &mut self.porta_pin } else { &mut self.portb_pin };
        set_bit(pin, b, on);
    }
    pub fn flag_c(&self) -> bool {
        self.flag(C)
    }
    pub fn flag_z(&self) -> bool {
        self.flag(Z)
    }
    pub fn flag_dc(&self) -> bool {
        self.flag(DC)
    }
    pub fn bank(&self) -> u8 {
        self.flag(RP0) as u8
    }
}
