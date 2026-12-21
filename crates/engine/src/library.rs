//! A small library of real parts. The figures are approximate, taken from typical data-sheet
//! values, and only cover what the simple models here use; they are a starting point for class
//! exercises, not a substitute for a maker's model.

pub struct Model {
    pub name: &'static str,
    /// d, npn, pnp, nmos, pmos or opamp.
    pub kind: &'static str,
    pub about: &'static str,
    pub params: &'static [(&'static str, f64)],
}

#[rustfmt::skip]
pub const MODELS: &[Model] = &[
    Model { name: "1N4148", kind: "d", about: "diodo de señal", params: &[("is", 2.5e-9), ("n", 1.75), ("bv", 100.0), ("cjo", 4e-12)] },
    Model { name: "1N4007", kind: "d", about: "rectificador 1 A", params: &[("is", 7.0e-9), ("n", 1.8), ("bv", 1000.0), ("cjo", 2.5e-11)] },
    Model { name: "1N5819", kind: "d", about: "Schottky 1 A", params: &[("is", 3.0e-6), ("n", 1.05), ("bv", 40.0), ("cjo", 1.1e-10)] },
    Model { name: "1N4733", kind: "d", about: "Zener 5,1 V", params: &[("is", 1e-14), ("n", 1.0), ("bv", 5.1), ("cjo", 1.8e-10)] },
    Model { name: "1N4742", kind: "d", about: "Zener 12 V", params: &[("is", 1e-14), ("n", 1.0), ("bv", 12.0), ("cjo", 8e-11)] },
    Model { name: "LED-ROJO", kind: "d", about: "LED rojo (1,8 V a 10 mA)", params: &[("is", 1e-18), ("n", 1.9), ("bv", 0.0), ("cjo", 3e-11)] },
    Model { name: "LED-AZUL", kind: "d", about: "LED azul o blanco (3 V a 10 mA)", params: &[("is", 1e-20), ("n", 2.9), ("bv", 0.0), ("cjo", 5e-11)] },
    Model { name: "2N2222", kind: "npn", about: "NPN de uso general", params: &[("bf", 200.0), ("is", 1.4e-14), ("br", 6.0), ("cje", 2.2e-11), ("cjc", 7.3e-12)] },
    Model { name: "2N3904", kind: "npn", about: "NPN de señal", params: &[("bf", 300.0), ("is", 6.7e-15), ("br", 0.7), ("cje", 4.5e-12), ("cjc", 3.6e-12)] },
    Model { name: "BC547", kind: "npn", about: "NPN de señal", params: &[("bf", 330.0), ("is", 1.8e-14), ("br", 6.0), ("cje", 1.1e-11), ("cjc", 5e-12)] },
    Model { name: "BD139", kind: "npn", about: "NPN de media potencia", params: &[("bf", 100.0), ("is", 1e-13), ("br", 5.0), ("cje", 1.2e-10), ("cjc", 4e-11)] },
    Model { name: "2N3906", kind: "pnp", about: "PNP de señal", params: &[("bf", 180.0), ("is", 1.4e-15), ("br", 4.0), ("cje", 9e-12), ("cjc", 9e-12)] },
    Model { name: "BC557", kind: "pnp", about: "PNP de señal", params: &[("bf", 300.0), ("is", 2.0e-14), ("br", 6.0), ("cje", 1.2e-11), ("cjc", 7e-12)] },
    Model { name: "2N7000", kind: "nmos", about: "MOSFET N de señal", params: &[("kp", 0.09), ("vto", 2.1), ("lambda", 0.0), ("cgs", 5e-11), ("cgd", 5e-12)] },
    Model { name: "BS170", kind: "nmos", about: "MOSFET N de señal", params: &[("kp", 0.12), ("vto", 1.8), ("lambda", 0.0), ("cgs", 4e-11), ("cgd", 6e-12)] },
    Model { name: "IRF540", kind: "nmos", about: "MOSFET N de potencia", params: &[("kp", 20.0), ("vto", 3.5), ("lambda", 0.0), ("cgs", 1.7e-9), ("cgd", 1.2e-10)] },
    Model { name: "BS250", kind: "pmos", about: "MOSFET P de señal", params: &[("kp", 0.1), ("vto", 2.5), ("lambda", 0.0), ("cgs", 6e-11), ("cgd", 1e-11)] },
    Model { name: "IRF9540", kind: "pmos", about: "MOSFET P de potencia", params: &[("kp", 10.0), ("vto", 3.5), ("lambda", 0.0), ("cgs", 1.3e-9), ("cgd", 1.5e-10)] },
    Model { name: "IDEAL", kind: "opamp", about: "operacional ideal", params: &[("gain", 1e6), ("vsat", 13.0), ("gbw", 0.0), ("vos", 0.0), ("ib", 0.0), ("sr", 0.0)] },
    Model { name: "LM741", kind: "opamp", about: "1 MHz", params: &[("gain", 2e5), ("vsat", 13.0), ("gbw", 1e6), ("vos", 1e-3), ("ib", 8e-8), ("sr", 5e5)] },
    Model { name: "TL081", kind: "opamp", about: "entrada JFET, 3 MHz", params: &[("gain", 2e5), ("vsat", 13.5), ("gbw", 3e6), ("vos", 3e-3), ("ib", 3e-11), ("sr", 1.3e7)] },
    Model { name: "LM358", kind: "opamp", about: "alimentación simple, 1 MHz", params: &[("gain", 1e5), ("vsat", 13.5), ("gbw", 1e6), ("vos", 2e-3), ("ib", 4.5e-8), ("sr", 3e5)] },
    Model { name: "NE5532", kind: "opamp", about: "audio, 10 MHz", params: &[("gain", 1e5), ("vsat", 13.0), ("gbw", 1e7), ("vos", 5e-4), ("ib", 2e-7), ("sr", 9e6)] },
];

/// Finds a model by name, whatever its case.
pub fn find(name: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.name.eq_ignore_ascii_case(name.trim()))
}

impl Model {
    pub fn get(&self, key: &str, default: f64) -> f64 {
        self.params.iter().find(|p| p.0 == key).map_or(default, |p| p.1)
    }
}
