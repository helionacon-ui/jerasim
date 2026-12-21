//! The user's own library, kept as text the way SPICE libraries are: `.model` lines for diodes,
//! transistors and amplifiers, and `.subckt … .ends` blocks for whole parts made of others.

/// A model of the library: its name, its kind (d, npn, pnp, nmos, pmos, opamp) and its figures.
#[derive(Clone, Debug, PartialEq)]
pub struct UserModel {
    pub name: String,
    pub kind: String,
    pub params: Vec<(String, f64)>,
}

/// A part made of others: its name, the names of its pins and its text (from `.subckt` to
/// `.ends`, both included).
#[derive(Clone, Debug, PartialEq)]
pub struct UserPart {
    pub name: String,
    pub pins: Vec<String>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct UserLib {
    pub models: Vec<UserModel>,
    pub parts: Vec<UserPart>,
}

/// The parameters a model of each kind has here, in the order the parts of the sheet keep them.
pub fn keys(kind: &str) -> &'static [&'static str] {
    match kind {
        "d" => &["is", "n", "bv", "cjo"],
        "npn" | "pnp" => &["bf", "is", "br", "cje", "cjc"],
        "nmos" | "pmos" => &["kp", "vto", "lambda", "cgs", "cgd"],
        "opamp" => &["gain", "vsat", "gbw", "vos", "ib", "sr"],
        _ => &[],
    }
}

impl UserLib {
    /// Reads a library: every `.model` and every `.subckt`. Anything else is left out. A
    /// name that comes twice keeps its last definition.
    pub fn parse(text: &str) -> UserLib {
        let mut lib = UserLib::default();
        // Lines joined where the next one starts with +, as SPICE files continue them.
        let mut lines: Vec<String> = Vec::new();
        for raw in text.lines() {
            let line = raw.split(';').next().unwrap_or("").trim();
            match (line.strip_prefix('+'), lines.last_mut()) {
                (Some(more), Some(last)) => {
                    last.push(' ');
                    last.push_str(more.trim());
                }
                _ => lines.push(line.to_string()),
            }
        }
        let mut open: Option<UserPart> = None;
        for line in lines {
            let words: Vec<String> = line.replace(['(', ')', ',', '='], " ").split_whitespace().map(str::to_lowercase).collect();
            match (words.first().map(String::as_str), &mut open) {
                (Some(".subckt"), _) if words.len() >= 3 => {
                    let pins = line
                        .split_whitespace()
                        .skip(2)
                        .take_while(|t| !t.contains('=') && !t.eq_ignore_ascii_case("params:"))
                        .map(str::to_string)
                        .collect();
                    open = Some(UserPart { name: line.split_whitespace().nth(1).unwrap_or("").to_string(), pins, text: format!("{line}\n") });
                }
                (Some(".ends"), Some(part)) => {
                    part.text.push_str(".ends\n");
                    let done = open.take().expect("just matched");
                    lib.parts.retain(|p| !p.name.eq_ignore_ascii_case(&done.name));
                    lib.parts.push(done);
                }
                (_, Some(part)) => {
                    if !line.is_empty() {
                        part.text.push_str(&line);
                        part.text.push('\n');
                    }
                }
                (Some(".model"), None) if words.len() >= 3 => {
                    let params = words[3..].chunks(2).filter_map(|pair| Some((pair[0].clone(), crate::analog::parse_value(pair.get(1)?)?))).collect();
                    let name = line.split_whitespace().nth(1).unwrap_or("").to_string();
                    lib.models.retain(|m| !m.name.eq_ignore_ascii_case(&name));
                    lib.models.push(UserModel { name, kind: words[2].clone(), params });
                }
                _ => {}
            }
        }
        lib
    }

    /// The library as text, to keep it or to take it to another program.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for m in &self.models {
            // Plain numbers where they read well, powers of ten for the very small and very big.
            let number = |v: f64| if v == 0.0 || (1e-3..1e6).contains(&v.abs()) { format!("{v}") } else { format!("{v:e}") };
            let params: Vec<String> = m.params.iter().map(|(k, v)| format!("{}={}", k.to_uppercase(), number(*v))).collect();
            out.push_str(&format!(".model {} {}({})\n", m.name, m.kind.to_uppercase(), params.join(" ")));
        }
        for p in &self.parts {
            out.push_str(&p.text);
        }
        out
    }

    /// Adds what another library has, over anything of the same name. Says how many models
    /// and parts came in.
    pub fn merge(&mut self, other: UserLib) -> (usize, usize) {
        let count = (other.models.len(), other.parts.len());
        for m in other.models {
            self.models.retain(|x| !x.name.eq_ignore_ascii_case(&m.name));
            self.models.push(m);
        }
        for p in other.parts {
            self.parts.retain(|x| !x.name.eq_ignore_ascii_case(&p.name));
            self.parts.push(p);
        }
        count
    }

    /// A part ready to put on a sheet: with the models of the library before it, in case its
    /// lines use any of them.
    pub fn standalone(&self, part: &UserPart) -> UserPart {
        let models = UserLib { models: self.models.clone(), parts: Vec::new() }.text();
        UserPart { name: part.name.clone(), pins: part.pins.clone(), text: format!("{models}{}", part.text) }
    }

    pub fn model(&self, name: &str) -> Option<&UserModel> {
        self.models.iter().find(|m| m.name.eq_ignore_ascii_case(name.trim()))
    }
}

impl UserModel {
    pub fn get(&self, key: &str) -> Option<f64> {
        self.params.iter().find(|p| p.0 == key).map(|p| p.1)
    }
}
