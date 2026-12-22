//! What the engine must get right, checked against results worked out by hand.

use jerasim_engine::circuit::{Circuit, Kind as P, Sim, truth_table};
use jerasim_engine::fsm::{Encoding, FlipFlop};
use jerasim_engine::logic::{self, Val};
use jerasim_engine::{Project, examples};

fn vars(n: usize) -> Vec<String> {
    (0..n).map(|i| ((b'A' + i as u8) as char).to_string()).collect()
}

fn example(name: &str) -> Project {
    examples().into_iter().map(|e| e.1).find(|p| p.name.contains(name)).expect(name)
}

/// The minimised function gives back exactly the 1s and none of the 0s.
fn agrees(n: usize, ones: &[u32], dc: &[u32]) {
    let groups = logic::minimize(n, ones, dc);
    for m in 0..1u32 << n {
        let got = groups.iter().any(|g| g.covers(m));
        if ones.contains(&m) {
            assert!(got, "minterm {m} lost");
        } else if !dc.contains(&m) {
            assert!(!got, "minterm {m} added");
        }
    }
}

#[test]
fn karnaugh_textbook_cases() {
    // F(A,B,C,D) = Σm(0,1,2,5,8,9,10) = B'D' + B'C' + A'C'D
    let ones = [0, 1, 2, 5, 8, 9, 10];
    let g = logic::minimize(4, &ones, &[]);
    assert_eq!(g.len(), 3);
    assert_eq!(g.iter().map(|x| x.literals(4)).sum::<u32>(), 7);
    agrees(4, &ones, &[]);
    // Segment «a» of the BCD display with don't-cares: A + C + BD + B'D'
    let k = example("Segmento").kmap;
    let (ones, _, dc) = logic::split(&k.cells);
    let g = logic::minimize(4, &ones, &dc);
    assert_eq!(logic::sop_text(&g, &vars(4)).split(" + ").count(), 4);
    assert_eq!(g.iter().map(|x| x.literals(4)).sum::<u32>(), 6);
    // Constants.
    assert_eq!(logic::sop_text(&logic::minimize(2, &[], &[]), &vars(2)), "0");
    assert_eq!(logic::sop_text(&logic::minimize(2, &[0, 1, 2, 3], &[]), &vars(2)), "1");
    // A cyclic map (no essential groups) still gets the smallest cover: 3 groups.
    let cyclic = [0, 1, 2, 5, 6, 7];
    assert_eq!(logic::minimize(3, &cyclic, &[]).len(), 3);
    agrees(3, &cyclic, &[]);
    // Five and six variables.
    agrees(5, &[0, 1, 4, 5, 16, 17, 20, 21, 31], &[30]);
    agrees(6, &(0..64).filter(|m| m % 3 == 0).collect::<Vec<_>>(), &[1, 2]);
}

#[test]
fn product_of_sums_from_the_zeros() {
    // F = Σm(1,2,3) over A,B is A + B.
    let zeros = logic::minimize(2, &[0], &[]);
    assert_eq!(logic::pos_text(&zeros, &vars(2)), "(A + B)");
}

#[test]
fn expressions_as_written_in_class() {
    let e = logic::parse("F = A'B + C(A ⊕ B)").unwrap();
    assert_eq!(e.vars(), vars(3));
    let t = e.table(&vars(3));
    // m: ABC. A'B → 010, 011; C(A⊕B) → 011, 101.
    let ones: Vec<usize> = t.iter().enumerate().filter(|(_, v)| **v == Val::One).map(|(i, _)| i).collect();
    assert_eq!(ones, vec![2, 3, 5]);
    assert_eq!(logic::parse("!(A+B)").unwrap().table(&vars(2))[0], Val::One);
    assert!(logic::parse("A + (B").is_err());
    assert!(logic::parse("A + ").is_err());
    // Names with digits stay whole: Q1Q0' is two variables.
    assert_eq!(logic::parse("Q1Q0'").unwrap().vars(), vec!["Q0".to_string(), "Q1".to_string()]);
}

#[test]
fn karnaugh_cells_are_in_gray_order() {
    let l = logic::KLayout::new(4);
    assert_eq!((0..4).map(|c| l.minterm(0, 0, c)).collect::<Vec<_>>(), vec![0, 1, 3, 2]);
    assert_eq!((0..4).map(|r| l.minterm(0, r, 0)).collect::<Vec<_>>(), vec![0, 4, 12, 8]);
    let l = logic::KLayout::new(5);
    assert_eq!((l.maps(), l.rows(), l.cols()), (2, 4, 4));
    assert_eq!(l.minterm(1, 0, 0), 16);
}

#[test]
fn sequence_detectors_find_101_with_overlap() {
    let input = [1, 0, 1, 0, 1, 1, 0, 1];
    let mealy = example("(Mealy)").fsm;
    assert!(mealy.check().is_empty());
    let z: String = mealy.run(&input).iter().map(|s| s.output.clone()).collect();
    assert_eq!(z, "00101001");
    // Moore: the same 1s, one clock later (the output is that of the state the step starts in).
    let moore = example("(Moore)").fsm;
    let z: String = moore.run(&[1, 0, 1, 0, 1, 1, 0, 1, 0]).iter().map(|s| s.output.clone()).collect();
    assert_eq!(z, "000101001");
    // Moore → Mealy gives the Mealy outputs.
    let z: String = moore.to_mealy().run(&input).iter().map(|s| s.output.clone()).collect();
    assert_eq!(z, "00101001");
    // … and that Mealy machine reduces to the three states of the hand-made one.
    assert_eq!(moore.to_mealy().reduce().0.states.len(), 3);
    // Mealy → Moore behaves the same, one clock later.
    let back = mealy.to_moore();
    assert!(back.check().is_empty(), "{:?}", back.check());
    let z: String = back.run(&[1, 0, 1, 0, 1, 1, 0, 1, 0]).iter().map(|s| s.output.clone()).collect();
    assert_eq!(z, "000101001");
}

#[test]
fn a_missing_transition_is_reported() {
    let mut m = example("(Mealy)").fsm;
    m.transitions.remove(0);
    assert!(m.check().iter().any(|w| w.contains("S0") && w.contains("falta")));
}

#[test]
fn design_equations_of_the_mealy_detector() {
    // By hand, binary codes and D flip-flops: D1 = Q0·X', D0 = X, Z = Q1·X.
    let m = example("(Mealy)").fsm;
    let s = m.synthesize(Encoding::Binary, FlipFlop::D).unwrap();
    let eq = |name: &str| s.equations.iter().find(|e| e.name == name).unwrap().text.clone();
    assert_eq!(eq("D1"), "Q0·X'");
    assert_eq!(eq("D0"), "X");
    assert_eq!(eq("Z"), "Q1·X");
}

/// The generated circuit, clocked with the same inputs, gives what the machine gives.
#[test]
fn the_generated_circuit_behaves_as_the_machine() {
    for name in ["(Mealy)", "(Moore)", "Contador módulo"] {
        let m = example(name).fsm;
        for ff in [FlipFlop::D, FlipFlop::Jk, FlipFlop::T] {
            for enc in [Encoding::Binary, Encoding::Gray] {
                let s = m.synthesize(enc, ff).unwrap();
                let mut c = s.to_circuit(&m);
                let input = [1u32, 0, 1, 1, 0, 1, 0, 0, 1, 0, 1];
                let expected = m.run(&input);
                let switch = c.comps.iter().position(|x| x.kind == P::Switch).unwrap();
                let leds: Vec<usize> = m.outputs.iter().map(|o| c.comps.iter().position(|x| x.kind == P::Led && x.label == *o).unwrap()).collect();
                let mut sim = Sim::new(&c);
                for (k, &x) in input.iter().enumerate() {
                    c.comps[switch].on = x == 1;
                    sim.propagate(&c);
                    let got: String = leds.iter().map(|&l| if sim.input(l, 0) { '1' } else { '0' }).collect();
                    assert_eq!(got, expected[k].output, "{name} {ff:?} {enc:?} step {k}");
                    sim.step(&c); // clock rises
                    sim.step(&c); // clock falls
                }
            }
        }
    }
}

#[test]
fn half_adder_truth_table() {
    let t = truth_table(&example("Semisumador").circuit).unwrap();
    assert_eq!(t.inputs, vec!["A", "B"]);
    assert_eq!(t.outputs, vec!["C", "S"]);
    assert_eq!(t.rows, vec![vec![false, false], vec![false, true], vec![false, true], vec![true, false]]);
}

#[test]
fn t_counter_counts_and_is_recorded() {
    let c = example("Contador síncrono").circuit;
    let mut sim = Sim::new(&c);
    let (f0, f1) = (2, 3);
    let mut seen = Vec::new();
    for _ in 0..8 {
        sim.step(&c);
        seen.push(sim.state(f1) * 2 + sim.state(f0));
    }
    assert_eq!(seen, vec![1, 1, 2, 2, 3, 3, 0, 0]);
    assert!(sim.traces.iter().any(|t| t.name == "CLK" && t.samples.len() == 9));
    assert!(truth_table(&c).is_err());
}

#[test]
fn memories_and_blocks() {
    // ROM: the table of squares.
    let mut c = example("ROM").circuit;
    c.comps[0].on = true;
    c.comps[1].on = true;
    let sim = Sim::new(&c);
    let seg = c.comps.iter().position(|x| x.kind == P::Seg7).unwrap();
    assert_eq!((0..4).map(|p| sim.input(seg, p) as u8).collect::<Vec<_>>(), vec![1, 0, 0, 1]);

    // RAM 4×2: write 3 at address 2, read it back; address 0 still holds 0.
    let mut c = Circuit::default();
    let ram = c.add(P::Ram { addr: 2, data: 2 }, [0.0, 0.0], "");
    let pins: Vec<u32> = (0..6).map(|i| c.add(P::Switch, [0.0, 40.0 * i as f32], &format!("p{i}"))).collect();
    for (i, id) in pins.iter().enumerate() {
        c.connect((*id, 0), (ram, i as u8));
    }
    let set = |c: &mut Circuit, vals: [u8; 6]| {
        for (i, v) in vals.iter().enumerate() {
            c.comps[1 + i].on = *v == 1;
        }
    };
    let mut sim = Sim::new(&c);
    set(&mut c, [1, 0, 1, 1, 1, 0]); // A=10, DI=11, WE=1, CLK=0
    sim.propagate(&c);
    set(&mut c, [1, 0, 1, 1, 1, 1]); // clock rises
    sim.propagate(&c);
    assert_eq!(sim.ram_words(0), &[0, 0, 3, 0]);
    assert!(sim.output(0, 0) && sim.output(0, 1));
    set(&mut c, [0, 0, 0, 0, 0, 0]);
    sim.propagate(&c);
    assert!(!sim.output(0, 0) && !sim.output(0, 1));

    // 4-bit adder: 9 + 8 + 1 = 18 → sum 0010, carry 1.
    let mut c = Circuit::default();
    let add = c.add(P::Adder(4), [0.0, 0.0], "");
    for (pin, v) in [1, 0, 0, 1, 1, 0, 0, 0, 1].iter().enumerate() {
        let id = c.add(if *v == 1 { P::One } else { P::Zero }, [0.0, 0.0], "");
        c.connect((id, 0), (add, pin as u8));
    }
    let sim = Sim::new(&c);
    assert_eq!((0..5).map(|p| sim.output(0, p) as u8).collect::<Vec<_>>(), vec![0, 0, 1, 0, 1]);

    // A ring of three inverters never settles, and says so.
    let mut c = Circuit::default();
    let n: Vec<u32> = (0..3).map(|_| c.add(P::Not, [0.0, 0.0], "")).collect();
    for i in 0..3 {
        c.connect((n[i], 0), (n[(i + 1) % 3], 0));
    }
    assert!(Sim::new(&c).unstable);
}

#[test]
fn projects_survive_saving_and_opening() {
    for (_, p) in examples() {
        let text = p.to_json().unwrap();
        assert_eq!(Project::from_json(&text).unwrap(), p);
        // As a file saved on Windows: byte-order mark and CRLF.
        let windows = format!("\u{feff}{}", text.replace('\n', "\r\n"));
        assert_eq!(Project::from_json(&jerasim_engine::decode_text(windows.as_bytes())).unwrap(), p);
    }
    assert!(Project::from_json("hola").is_err());
}

// ---------------------------------------------------------------- analog

use jerasim_engine::analog::{Elem, Netlist, Wave, format_value, parse_value};
use jerasim_engine::schematic::{AnKind, Output};
use jerasim_engine::spice;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn analog(name: &str) -> jerasim_engine::schematic::Schematic {
    example(name).analog
}

fn trace<'a>(out: &'a Output, name: &str) -> (&'a [f64], &'a [f64]) {
    match out {
        Output::Plot { x, traces, .. } => (x, &traces.iter().find(|t| t.name == name).expect(name).y),
        _ => panic!("not a plot"),
    }
}

fn volts(text: &str) -> f64 {
    parse_value(&text.replace(' ', "")).unwrap()
}

#[test]
fn values_as_engineers_write_them() {
    for (text, v) in [
        ("4.7k", 4700.0),
        ("100n", 1e-7),
        ("2.2u", 2.2e-6),
        ("1Meg", 1e6),
        ("10m", 0.01),
        ("3M", 3e6),
        ("1e-14", 1e-14),
        ("-5", -5.0),
        ("0,5", 0.5),
        ("10kΩ", 1e4),
        ("47µ", 47e-6),
    ] {
        assert!(close(parse_value(text).unwrap() / v, 1.0, 1e-12), "{text}");
    }
    assert!(parse_value("k").is_none() && parse_value("").is_none());
    assert_eq!(format_value(4700.0, "Ω"), "4.7 kΩ");
    assert_eq!(format_value(-0.0123, "V"), "-12.3 mV");
    assert_eq!(format_value(5.0, "V"), "5 V");
}

#[test]
fn divider_and_superposition_by_hand() {
    let Output::Op { lines, .. } = analog("Divisor").run().unwrap() else { panic!() };
    assert_eq!(lines[0], ("V(sal)".to_string(), "5 V".to_string()));
    assert!(lines.contains(&("I(V1)".to_string(), "5 mA".to_string())), "{lines:?}");
    // 10 V through 1k and 2 mA into a node with 1k to ground: (10/1k + 2m) / (2/1k) = 6 V.
    let net = Netlist {
        nodes: 3,
        temp: 27.0,
        blocks: Vec::new(),
        elems: vec![
            ("V1".into(), Elem::V { p: 1, n: 0, wave: Wave::Dc(10.0), ac: 0.0 }),
            ("R1".into(), Elem::R { a: 1, b: 2, r: 1e3 }),
            ("R2".into(), Elem::R { a: 2, b: 0, r: 1e3 }),
            ("I1".into(), Elem::I { p: 0, n: 2, wave: Wave::Dc(2e-3) }),
        ],
    };
    assert!(close(net.volt(&net.op().unwrap(), 2), 6.0, 1e-6));
}

#[test]
fn rc_step_reaches_63_percent_at_one_time_constant() {
    let mut s = analog("Filtro RC");
    let out = s.run().unwrap();
    let (t, v) = trace(&out, "V(sal)");
    // R·C = 1 ms; the pulse is 5 V.
    let k = t.iter().position(|x| *x >= 1e-3).unwrap();
    assert!(close(v[k], 5.0 * (1.0 - (-t[k] / 1e-3_f64).exp()), 0.02), "{}", v[k]);
    // Bode: −3 dB and −45° at 1/(2πRC) = 159 Hz, −20 dB per decade above.
    s.analysis.kind = AnKind::Ac;
    let Output::Plot { x, traces, phase, .. } = s.run().unwrap() else { panic!() };
    let sal = traces.iter().position(|t| t.name == "V(sal)").unwrap();
    let at = |f: f64| x.iter().position(|x| *x >= f).unwrap();
    assert!(close(traces[sal].y[at(159.15)], -3.01, 0.2), "{}", traces[sal].y[at(159.15)]);
    assert!(close(phase[sal].y[at(159.15)], -45.0, 2.0));
    assert!(close(traces[sal].y[at(1e4)] - traces[sal].y[at(99e3)], 20.0, 0.6));
}

#[test]
fn diode_and_rectifier() {
    // 5 V, 1k and a diode: about 0.7 V across it, and Kirchhoff holds.
    let net = Netlist {
        nodes: 3,
        temp: 27.0,
        blocks: Vec::new(),
        elems: vec![
            ("V1".into(), Elem::V { p: 1, n: 0, wave: Wave::Dc(5.0), ac: 0.0 }),
            ("R1".into(), Elem::R { a: 1, b: 2, r: 1e3 }),
            ("D1".into(), Elem::D { a: 2, k: 0, is: 1e-14, n: 1.0, bv: 0.0 }),
        ],
    };
    let x = net.op().unwrap();
    let vd = net.volt(&x, 2);
    assert!(vd > 0.6 && vd < 0.75, "{vd}");
    assert!(close(net.current(&x, 1).unwrap(), net.current(&x, 2).unwrap(), 1e-8));
    // Rectifier: the output stays near the peak less a diode drop, with ripple, never negative.
    let out = analog("Rectificador").run().unwrap();
    let (t, v) = trace(&out, "V(sal)");
    let late: Vec<f64> = t.iter().zip(v).filter(|(t, _)| **t > 0.03).map(|(_, v)| *v).collect();
    let (lo, hi) = (late.iter().cloned().fold(f64::MAX, f64::min), late.iter().cloned().fold(f64::MIN, f64::max));
    assert!(hi > 9.0 && hi < 9.6 && lo > 7.0 && lo < hi - 0.5, "{lo} {hi}");
    assert!(v.iter().all(|v| *v > -0.01));
}

#[test]
fn transistor_amplifiers() {
    // Common emitter, the bias by hand: Vth = 12·10/57 = 2.1 V, Rth = 8.25k,
    // Ie ≈ (Vth − 0.65)/(1k + Rth/101) ≈ 1.34 mA → Vc ≈ 12 − 4.7k·1.33m ≈ 5.75 V.
    let mut s = analog("emisor común");
    s.analysis.kind = AnKind::Op;
    let Output::Op { lines, .. } = s.run().unwrap() else { panic!() };
    let vc = volts(&lines.iter().find(|l| l.0 == "V(sal)").unwrap().1);
    assert!(close(vc, 5.75, 0.4), "{vc}");
    // Gain about −gm·Rc ≈ −240: 10 mV in, a few volts of swing out, inverted.
    s.analysis.kind = AnKind::Tran;
    let out = s.run().unwrap();
    let (_, vo) = trace(&out, "V(sal)");
    let (_, vi) = trace(&out, "V(ent)");
    let n = vo.len();
    let swing = vo[n / 2..].iter().cloned().fold(f64::MIN, f64::max) - vo[n / 2..].iter().cloned().fold(f64::MAX, f64::min);
    assert!(swing > 2.5 && swing < 6.0, "{swing}");
    let k = (n / 2..n).max_by(|a, b| vi[*a].total_cmp(&vi[*b])).unwrap();
    assert!(vo[k] < vc - 1.0, "inverts");
    // MOSFET in saturation: Id = Kp/2·(Vgs − Vt)² = 1m·(3 − 1)² = 4 mA → Vd = 10 − 1k·4m = 6 V.
    let net = Netlist {
        nodes: 4,
        temp: 27.0,
        blocks: Vec::new(),
        elems: vec![
            ("VDD".into(), Elem::V { p: 1, n: 0, wave: Wave::Dc(10.0), ac: 0.0 }),
            ("VG".into(), Elem::V { p: 2, n: 0, wave: Wave::Dc(3.0), ac: 0.0 }),
            ("RD".into(), Elem::R { a: 1, b: 3, r: 1e3 }),
            ("M1".into(), Elem::Mos { d: 3, g: 2, s: 0, pch: false, kp: 2e-3, vt: 1.0, lambda: 0.0 }),
        ],
    };
    assert!(close(net.volt(&net.op().unwrap(), 3), 6.0, 1e-4));
}

#[test]
fn opamp_inverts_with_gain_ten_and_saturates() {
    let mut s = analog("inversor con operacional");
    let out = s.run().unwrap();
    let (_, vo) = trace(&out, "V(sal)");
    let (_, vi) = trace(&out, "V(ent)");
    for k in (0..vo.len()).step_by(37) {
        assert!(close(vo[k], -10.0 * vi[k], 0.02), "{} {}", vo[k], vi[k]);
    }
    // 2 V in would ask for −20 V: it stays at the −13 V rail.
    s.parts.iter_mut().find(|p| p.label == "V1").unwrap().params[0] = "2".into();
    let out = s.run().unwrap();
    let (_, vo) = trace(&out, "V(sal)");
    let min = vo.iter().cloned().fold(f64::MAX, f64::min);
    assert!(close(min, -13.0, 0.05), "{min}");
}

#[test]
fn rlc_resonates_where_it_should() {
    // f0 = 1/(2π√(LC)) = 1591.5 Hz; at resonance all the source falls on the resistor (0 dB, 0°).
    let Output::Plot { x, traces, phase, .. } = analog("RLC").run().unwrap() else { panic!() };
    let k = (0..x.len()).max_by(|a, b| traces[0].y[*a].total_cmp(&traces[0].y[*b])).unwrap();
    assert!(close(x[k], 1591.5, 40.0), "{}", x[k]);
    assert!(close(traces[0].y[k], 0.0, 0.2) && close(phase[0].y[k], 0.0, 12.0));
    // In time: an LC with no loss keeps swinging at that frequency, without fading.
    let step = Wave::Pulse { v1: 0.0, v2: 1e-3, delay: 0.0, rise: 1e-6, fall: 1e-6, width: 1.0, period: 0.0 };
    let net = Netlist {
        nodes: 2,
        temp: 27.0,
        blocks: Vec::new(),
        elems: vec![
            ("C1".into(), Elem::C { a: 1, b: 0, c: 1e-6 }),
            ("L1".into(), Elem::L { a: 1, b: 0, l: 10e-3 }),
            ("I1".into(), Elem::I { p: 0, n: 1, wave: step }),
        ],
    };
    let sweep = net.tran(5e-3, 2000).unwrap();
    let v: Vec<f64> = sweep.sol.iter().map(|s| net.volt(s, 1)).collect();
    let crossings = v.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!((7..=9).contains(&crossings), "{crossings}");
    let peak = |r: std::ops::Range<usize>| v[r].iter().cloned().fold(f64::MIN, f64::max);
    assert!(close(peak(0..500), peak(1500..2000), 0.02 * peak(0..500)));
}

#[test]
fn lists_of_connections_are_read_and_run() {
    let out = spice::run(spice::EXAMPLE).unwrap();
    let (t, v) = trace(&out, "V(sal)");
    let k = t.iter().position(|x| *x >= 1e-3).unwrap();
    assert!(close(v[k], 3.16, 0.03));
    // Models, continuation lines, comments and upper case.
    let text = "* amplificador\nVCC vcc 0 DC 12\nVIN ent 0 SIN(0 10m 1k) AC 1\nC1 ent b 10u\nR1 vcc b 47k\nR2 b 0 10k\nRC vcc c 4.7k\nRE e 0 1k\nCE e 0 100u\nQ1 c b e BC\n.model BC NPN(BF=100\n+ IS=1e-14)\n.op\n.end\n";
    let p = spice::parse(text).unwrap();
    assert_eq!(p.net.elems.len(), 9);
    assert!(matches!(p.net.elems[8].1, Elem::Bjt { pnp: false, bf, .. } if bf == 100.0));
    let Output::Op { lines, .. } = spice::run(text).unwrap() else { panic!() };
    let vc = volts(&lines.iter().find(|l| l.0 == "V(c)").unwrap().1);
    assert!(close(vc, 5.75, 0.4), "{vc}");
    let dc = spice::run("V1 a 0 0\nR1 a b 1k\nD1 b 0\n.dc V1 0 5 0.1").unwrap();
    let (x, vb) = trace(&dc, "V(b)");
    assert!(close(x[x.len() - 1], 5.0, 1e-9) && vb[vb.len() - 1] > 0.6 && vb[vb.len() - 1] < 0.75 && close(vb[10], x[10], 1e-3));
    assert!(spice::parse("X1 a b c").unwrap_err().contains("línea 1"));
    assert!(spice::run("R1 a 0 abc").is_err());
}

#[test]
fn a_schematic_needs_a_ground_and_good_values() {
    let mut s = analog("Divisor");
    s.parts.iter_mut().find(|p| p.label == "R1").unwrap().params[0] = "mil".into();
    assert!(s.run().unwrap_err().contains("R1"));
    let mut s = analog("Divisor");
    let g = s.parts.iter().find(|p| p.label.is_empty()).unwrap().id;
    s.remove(g);
    assert!(s.run().unwrap_err().contains("tierra"));
}

// ---------------------------------------------------------------- more parts, libraries, files

use jerasim_engine::analog::{measure, spectrum};
use jerasim_engine::schematic::{PartKind, Schematic};

fn op_line(text: &str, name: &str) -> f64 {
    let Output::Op { lines, .. } = spice::run(text).unwrap() else { panic!() };
    volts(&lines.iter().find(|l| l.0 == name).unwrap_or_else(|| panic!("{name} in {lines:?}")).1)
}

#[test]
fn zener_controlled_sources_and_triangle() {
    // 12 V, 1k and a 5.1 V Zener backwards: it holds about 5.1 V.
    let vz = op_line("V1 a 0 12\nR1 a k 1k\nD1 0 k 1N4733\n.op", "V(k)");
    assert!(close(vz, 5.1, 0.25), "{vz}");
    // A voltage-controlled voltage source of gain 4 on a 2:1 divider of 6 V → 4·3 = 12 V.
    assert!(close(op_line("V1 a 0 6\nR1 a b 1k\nR2 b 0 1k\nE1 o 0 b 0 4\nR3 o 0 1k\n.op", "V(o)"), 12.0, 1e-6));
    // A transconductance of 2 mS driven by 3 V pushes 6 mA out of node o into 1k → −6 V.
    assert!(close(op_line("V1 a 0 3\nG1 o 0 a 0 2m\nR3 o 0 1k\n.op", "V(o)"), -6.0, 1e-6));
    let tri = Wave::Triangle { offset: 1.0, amp: 2.0, freq: 1.0 };
    for (t, v) in [(0.0, 1.0), (0.25, 3.0), (0.5, 1.0), (0.75, -1.0), (1.125, 2.0)] {
        assert!(close(tri.at(t), v, 1e-9), "{t}");
    }
}

#[test]
fn transformer_steps_the_voltage_down_by_its_turns_ratio() {
    // L1 = 100 mH, L2 = 1 mH → turns ratio 10:1 → −20 dB on the secondary, well above the corner.
    let text = "V1 p 0 SIN(0 10 1k) AC 1\nR1 p a 1\nL1 a 0 100m\nL2 s 0 1m\nK1 L1 L2 0.999\nRL s 0 100\n.ac dec 20 1k 10k";
    let out = spice::run(text).unwrap();
    let (_, db) = trace(&out, "V(s)");
    assert!(close(db[db.len() / 2], -20.0, 0.5), "{}", db[db.len() / 2]);
    // And in time: 10 V of peak in, about 1 V of peak out.
    let out = spice::run(&text.replace(".ac dec 20 1k 10k", ".tran 5m")).unwrap();
    let (t, v) = trace(&out, "V(s)");
    let m = measure(&t[400..], &v[400..]).unwrap();
    assert!(close(m.max, 1.0, 0.06) && close(m.freq.unwrap(), 1000.0, 20.0), "{m:?}");
}

#[test]
fn subcircuits_and_the_library() {
    // A divider as a subcircuit, used twice in a row with a buffer between.
    let text = ".subckt mitad ent sal\nR1 ent sal 1k\nR2 sal 0 1k\n.ends\nV1 a 0 8\nX1 a b mitad\nE1 c 0 b 0 1\nX2 c d MITAD\n.op";
    assert!(close(op_line(text, "V(b)"), 4.0, 1e-6) && close(op_line(text, "V(d)"), 2.0, 1e-6));
    assert!(spice::run("V1 a 0 1\nX1 a b nada\n.op").unwrap_err().contains("nada"));
    // A library transistor with no .model line: the 2N2222 has beta 200.
    let p = spice::parse("Q1 c b 0 2N2222\nV1 c 0 5\nI1 0 b 10u").unwrap();
    assert!(matches!(p.net.elems[0].1, Elem::Bjt { bf, pnp: false, .. } if bf == 200.0));
    assert!(matches!(spice::parse("Q1 c b 0 PNP\nR1 c 0 1k").unwrap().net.elems[0].1, Elem::Bjt { pnp: true, .. }));
    // A library amplifier wired for a gain of +10: flat at low frequency (20 dB), and 3 dB down
    // near GBW/10 = 300 kHz for the TL081.
    let amp = "V1 e 0 SIN(0 0.1 1k) AC 1\nX1 e m s TL081\nR1 m 0 1k\nR2 s m 9k\n.ac dec 40 100 10Meg";
    let out = spice::run(amp).unwrap();
    let (f, db) = trace(&out, "V(s)");
    assert!(close(db[0], 20.0, 0.05), "{}", db[0]);
    let corner = f[db.iter().position(|d| *d < 17.0).unwrap()];
    assert!(corner > 2.4e5 && corner < 3.7e5, "{corner}");
}

#[test]
fn a_schematic_file_from_a_spice_editor_becomes_a_list() {
    // A source, a resistor lying down (R90) and a capacitor, with labels and a directive.
    let asc = "Version 4\nSHEET 1 880 680\nWIRE 160 96 80 96\nWIRE 336 96 240 96\nWIRE 80 128 80 96\nWIRE 336 144 336 96\nWIRE 80 256 80 208\nWIRE 336 256 336 208\nWIRE 336 256 80 256\nFLAG 80 256 0\nFLAG 336 96 sal\nFLAG 80 96 ent\nSYMBOL voltage 80 112 R0\nSYMATTR InstName V1\nSYMATTR Value PULSE(0 5 0 1u 1u 5m 10m)\nSYMBOL res 256 80 R90\nSYMATTR InstName R1\nSYMATTR Value 1k\nSYMBOL cap 320 144 R0\nSYMATTR InstName C1\nSYMATTR Value 1µ\nTEXT 80 300 Left 2 !.tran 20m\n";
    let list = jerasim_engine::asc::to_netlist(asc).unwrap();
    assert!(list.contains("R1 sal ent 1k") || list.contains("R1 ent sal 1k"), "{list}");
    assert!(list.contains("C1 sal 0 1µ") && list.contains("V1 ent 0 PULSE") && list.contains(".tran 20m"), "{list}");
    let out = spice::run(&list).unwrap();
    let (t, v) = trace(&out, "V(sal)");
    assert!(close(v[t.iter().position(|x| *x >= 1e-3).unwrap()], 3.16, 0.03));
    // The same file as some editors save it: two bytes per character.
    let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain(asc.encode_utf16().flat_map(|u| u.to_le_bytes())).collect();
    assert_eq!(jerasim_engine::decode_text(&wide), asc);
    assert!(jerasim_engine::asc::to_netlist("SYMBOL Opamps\\\\UniversalOpamp2 0 0 R0").unwrap_err().contains("UniversalOpamp2"));
}

#[test]
fn harmonics_and_measurements() {
    // A square wave of ±1: its fundamental is 4/π, no even harmonics, the third is a third of it.
    let n = 1000;
    let y: Vec<f64> = (0..=n).map(|i| if (i * 4 / n) % 2 == 0 { 1.0 } else { -1.0 }).collect();
    let (f, a) = spectrum(&y, 2e-3, 10);
    assert!(close(f[2], 1000.0, 1e-9));
    assert!(close(a[2], 4.0 / std::f64::consts::PI, 0.01) && a[4] < 0.01 && close(a[6], 4.0 / (3.0 * std::f64::consts::PI), 0.01), "{a:?}");
    // A sine of 2 V on 1 V at 50 Hz.
    let t: Vec<f64> = (0..=2000).map(|i| i as f64 * 5e-5).collect();
    let y: Vec<f64> = t.iter().map(|t| 1.0 + 2.0 * (2.0 * std::f64::consts::PI * 50.0 * t).sin()).collect();
    let m = measure(&t, &y).unwrap();
    assert!(close(m.max, 3.0, 1e-3) && close(m.min, -1.0, 1e-3) && close(m.mean, 1.0, 1e-3) && close(m.rms, 3.0_f64.sqrt(), 1e-3));
    assert!(close(m.freq.unwrap(), 50.0, 0.05));
    assert!(measure(&t, &vec![2.0; t.len()]).unwrap().freq.is_none());
}

#[test]
fn the_time_step_shrinks_where_the_signal_is_fast() {
    // A 50 µs time constant seen with 20 µs between points: still right to a part in a thousand.
    let out = spice::run("V1 a 0 PULSE(0 1 0 1n 1n 1 2)\nR1 a b 50\nC1 b 0 1u\n.tran 20m").unwrap();
    let (t, v) = trace(&out, "V(b)");
    for k in [1, 2, 5, 10] {
        assert!(close(v[k], 1.0 - (-t[k] / 50e-6_f64).exp(), 2e-3), "{k}: {}", v[k]);
    }
}

#[test]
fn new_parts_in_the_schematic() {
    use PartKind as K;
    // 10 V on a potentiometer at 30 %, a differential probe across its upper part, a switch to a load.
    let mut s = Schematic::default();
    let v = s.add(K::Vdc, [0.0, 0.0]);
    let pot = s.add(K::Pot, [100.0, 0.0]);
    let g = s.add(K::Ground, [0.0, 200.0]);
    let sw = s.add(K::Switch, [200.0, 100.0]);
    let r = s.add(K::Resistor, [300.0, 100.0]);
    let probe = s.add(K::ProbeDiff, [200.0, 0.0]);
    let single = s.add(K::Probe, [300.0, 0.0]);
    s.part_mut(v).unwrap().params[0] = "10".into();
    s.part_mut(pot).unwrap().params = vec!["10k".into(), "30".into()];
    s.part_mut(r).unwrap().params[0] = "7k".into();
    for (a, b) in [
        ((v, 0), (pot, 0)),
        ((pot, 1), (g, 0)),
        ((v, 1), (g, 0)),
        ((pot, 2), (sw, 0)),
        ((sw, 1), (r, 0)),
        ((r, 1), (g, 0)),
        ((probe, 0), (pot, 0)),
        ((probe, 1), (pot, 2)),
        ((single, 0), (pot, 2)),
    ] {
        s.connect(a, b);
    }
    let read = |s: &Schematic, name: &str| {
        let Output::Op { lines, .. } = s.run().unwrap() else { panic!() };
        volts(&lines.iter().find(|l| l.0 == name).unwrap().1)
    };
    // Switch closed: the lower 7k has 7k across it → 3.5k; the cursor is at 10·3.5/(3+3.5) V.
    let cursor = 10.0 * 3.5 / 6.5;
    assert!(close(read(&s, "V(S2)"), cursor, 1e-3) && close(read(&s, "V(S1)"), 10.0 - cursor, 1e-3));
    // Open: the plain divider, 7 V at the cursor.
    s.part_mut(sw).unwrap().params[0] = "0".into();
    assert!(close(read(&s, "V(S2)"), 7.0, 1e-3) && close(read(&s, "V(S1)"), 3.0, 1e-3));
    // Projects saved before these parts had fewer values per part: they still run.
    let mut old = analog("Rectificador");
    for p in &mut old.parts {
        p.params.truncate(2);
    }
    assert!(old.run().is_ok());
}

#[test]
fn the_newer_examples_give_what_they_should() {
    // Zener regulator swept from 0 to 15 V: follows the divider at first, then holds near 5.1 V.
    let out = analog("Zener").run().unwrap();
    let (x, v) = trace(&out, "V(sal)");
    let at = |volts: f64| v[x.iter().position(|x| *x >= volts).unwrap()];
    assert!(
        close(at(3.0), 3.0 * 1000.0 / 1470.0, 0.02) && close(at(12.0), 5.1, 0.2) && close(at(15.0) - at(12.0), 0.0, 0.08),
        "{} {}",
        at(3.0),
        at(15.0)
    );
    // Transformer 10:1 from 100 V of peak: about 10 V on the secondary, 9 V and a bit after the diode.
    let out = analog("Transformador, rect").run().unwrap();
    let (t, sec) = trace(&out, "V(sec)");
    let (_, sal) = trace(&out, "V(sal)");
    let k = t.iter().position(|t| *t >= 0.04).unwrap();
    let peak = sec[k..].iter().cloned().fold(f64::MIN, f64::max);
    assert!(peak > 9.0 && peak < 10.3, "{peak}");
    assert!(sal[k..].iter().all(|v| *v > 7.5 && *v < 9.8), "{:?}", &sal[k..k + 3]);
}

// ---------------------------------------------------------------- the examples of the guides

fn op_of(name: &str) -> Vec<(String, f64)> {
    let mut s = analog(name);
    s.analysis.kind = AnKind::Op;
    let Output::Op { lines, .. } = s.run().unwrap() else { panic!() };
    lines.into_iter().map(|(n, v)| (n, volts(&v))).collect()
}

fn line(lines: &[(String, f64)], name: &str) -> f64 {
    lines.iter().find(|l| l.0 == name).unwrap_or_else(|| panic!("{name} in {lines:?}")).1
}

fn span(v: &[f64]) -> (f64, f64) {
    v.iter().fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(*x), hi.max(*x)))
}

#[test]
fn every_example_has_its_guide_and_runs() {
    let all = examples();
    assert!(all.len() >= 38, "{}", all.len());
    for (subject, p) in &all {
        let g = jerasim_engine::guide(&p.name).unwrap_or_else(|| panic!("no guide for {}", p.name));
        assert_eq!(g.subject, *subject);
        assert!(g.url.starts_with("https://helionacon-ui.github.io/") && g.url.ends_with(".html"));
        if p.tool == jerasim_engine::Tool::Analog {
            p.analog.run().unwrap_or_else(|e| panic!("{}: {e}", p.name));
        }
    }
    // No two with the same name: they are opened by it.
    let mut names: Vec<&str> = all.iter().map(|e| e.1.name.as_str()).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all.len());
}

#[test]
fn circuit_analysis_examples_match_the_hand_calculation() {
    // Current divider: 6 mA splits 4 mA through 1k and 2 mA through 2k; the node sits at 4 V.
    let l = op_of("Divisor de corriente");
    assert!(close(line(&l, "I(A1)"), 4e-3, 1e-7) && close(line(&l, "I(A2)"), 2e-3, 1e-7) && close(line(&l, "V(n)"), 4.0, 1e-4), "{l:?}");
    // Node voltages: 2.5·Va − Vb = 10 and −Va + 2·Vb = 2 → Va = 5.5 V, Vb = 3.75 V.
    let l = op_of("Método de nudos");
    assert!(close(line(&l, "V(a)"), 5.5, 1e-5) && close(line(&l, "V(b)"), 3.75, 1e-5), "{l:?}");
    // RL: i = 0.1·(1 − e^(−t/0.1 ms)) A.
    let out = analog("Circuito RL").run().unwrap();
    let (t, i) = trace(&out, "I(A1)");
    for k in [20, 50, 150] {
        assert!(close(i[k], 0.1 * (1.0 - (-t[k] / 1e-4_f64).exp()), 6e-4), "{k}: {}", i[k]);
    }
    // Second order with damping 0.1: the overshoot is e^(−π·0.1/√0.99) = 73 %.
    let out = analog("segundo orden").run().unwrap();
    let (_, v) = trace(&out, "V(sal)");
    assert!(close(span(v).1, 1.729, 0.02), "{}", span(v).1);
    // The diode's curve: nothing below 0.4 V, tens of mA by 0.8 V.
    let out = analog("Curva característica").run().unwrap();
    let (_, vd) = trace(&out, "V(d)");
    let (_, id) = trace(&out, "I(A1)");
    let at = |v: f64| id[vd.iter().position(|x| *x >= v).unwrap()];
    assert!(at(0.4) < 2e-4 && at(0.75) > 0.02, "{} {}", at(0.4), at(0.75));
}

#[test]
fn electronics_examples_match_the_hand_calculation() {
    // Bridge: 10 V of peak less two diodes; both half-waves charge the capacitor (100 Hz ripple).
    let out = analog("Rectificador en puente").run().unwrap();
    let (t, v) = trace(&out, "V(sal)");
    let k = t.iter().position(|t| *t >= 0.03).unwrap();
    let (lo, hi) = span(&v[k..]);
    assert!(hi > 8.4 && hi < 9.0 && lo > 7.4, "{lo} {hi}");
    let m = measure(&t[k..], &v[k..]).unwrap();
    assert!(close(m.freq.unwrap(), 100.0, 6.0), "{:?}", m.freq);
    // LED: about (5 − 1.8)/330 ≈ 10 mA.
    let l = op_of("LED con resistencia");
    assert!(close(line(&l, "I(A1)"), 9.7e-3, 8e-4) && close(line(&l, "V(led)"), 1.8, 0.15), "{l:?}");
    // Switches: saturated near 0 V when driven, up at the supply when not.
    let (lo, hi) = span(trace(&analog("Transistor en conmutación").run().unwrap(), "V(sal)").1);
    assert!(lo < 0.25 && hi > 4.0, "{lo} {hi}");
    let (lo, hi) = span(trace(&analog("MOSFET como interruptor").run().unwrap(), "V(sal)").1);
    assert!(lo < 0.7 && close(hi, 12.0, 0.01), "{lo} {hi}");
    // Non-inverting: 1 + 10k/1k = 11.
    let out = analog("Amplificador no inversor").run().unwrap();
    let (vi, vo) = (trace(&out, "V(ent)").1, trace(&out, "V(sal)").1);
    assert!((0..vo.len()).step_by(41).all(|k| close(vo[k], 11.0 * vi[k], 0.01)));
    // The same with a TL081: 20.8 dB flat, 3 dB down near 3 MHz / 11 = 273 kHz.
    let out = analog("Operacional real").run().unwrap();
    let (f, db) = trace(&out, "V(sal)");
    let corner = f[db.iter().position(|d| *d < db[0] - 3.0).unwrap()];
    assert!(close(db[0], 20.83, 0.05) && corner > 2.2e5 && corner < 3.3e5, "{} {corner}", db[0]);
    // Summer: −(sin + 1): mean −1 V, 2 V peak to peak.
    let out = analog("Sumador inversor").run().unwrap();
    let (t, v) = trace(&out, "V(sal)");
    let m = measure(t, v).unwrap();
    assert!(close(m.mean, -1.0, 0.01) && close(m.max - m.min, 2.0, 0.01), "{m:?}");
    // Integrator: ±1 V for 0.5 ms into 10k·10n → a triangle of 5 V peak to peak.
    let out = analog("Integrador").run().unwrap();
    let (_, v) = trace(&out, "V(sal)");
    let (lo, hi) = span(&v[900..]);
    assert!(close(hi - lo, 5.0, 0.35), "{}", hi - lo);
    // Schmitt: the output is at a rail, and it changes when the input passes ±1.18 V.
    let out = analog("Comparador con histéresis").run().unwrap();
    let (vi, vo) = (trace(&out, "V(ent)").1, trace(&out, "V(sal)").1);
    assert!(vo[50..].iter().filter(|v| v.abs() < 12.5).count() < 8);
    let falls: Vec<f64> = (200..vo.len()).filter(|k| vo[k - 1] > 0.0 && vo[*k] < 0.0).map(|k| vi[k]).collect();
    let rises: Vec<f64> = (200..vo.len()).filter(|k| vo[k - 1] < 0.0 && vo[*k] > 0.0).map(|k| vi[k]).collect();
    assert!(!falls.is_empty() && falls.iter().all(|v| close(*v, 1.18, 0.15)), "{falls:?}");
    assert!(!rises.is_empty() && rises.iter().all(|v| close(*v, -1.18, 0.15)), "{rises:?}");
    // Active low-pass: unity gain, −3 dB at 1.59 kHz.
    let out = analog("Filtro activo").run().unwrap();
    let (f, db) = trace(&out, "V(sal)");
    assert!(close(db[0], 0.0, 0.01) && close(db[f.iter().position(|f| *f >= 1591.5).unwrap()], -3.0, 0.2));
    // Class B: follows less a diode drop, and gives nothing while the input is within ±0.4 V.
    let out = analog("clase B").run().unwrap();
    let (vi, vo) = (trace(&out, "V(ent)").1, trace(&out, "V(sal)").1);
    assert!(close(span(vo).1, 2.3, 0.15) && close(span(vo).0, -2.3, 0.15), "{:?}", span(vo));
    assert!(vi.iter().zip(vo).filter(|(i, _)| i.abs() < 0.4).all(|(_, o)| o.abs() < 0.03));
    // Transformer 10:1 and the lead network: −20.8 dB at low frequency, +56° at 528 Hz.
    let out = analog("Transformador: relación").run().unwrap();
    assert!(close(span(&trace(&out, "V(sec)").1[500..]).1, 32.5, 1.0), "{:?}", span(trace(&out, "V(sec)").1));
    let Output::Plot { x, traces, phase, .. } = analog("Red de adelanto").run().unwrap() else { panic!() };
    let k = (0..x.len()).max_by(|a, b| phase[0].y[*a].total_cmp(&phase[0].y[*b])).unwrap();
    assert!(close(traces[0].y[0], -20.83, 0.05) && close(phase[0].y[k], 56.4, 0.5) && close(x[k], 528.0, 30.0), "{} {}", phase[0].y[k], x[k]);
}

#[test]
fn digital_examples_do_what_their_names_say() {
    // Full adder: the two outputs are the sum of the three inputs in binary.
    let t = truth_table(&example("Sumador completo").circuit).unwrap();
    assert_eq!((t.inputs.clone(), t.outputs.clone()), (vec!["A".to_string(), "B".into(), "Cin".into()], vec!["Cout".to_string(), "S".into()]));
    for (m, row) in t.rows.iter().enumerate() {
        assert_eq!(row[0] as u32 * 2 + row[1] as u32, (m as u32).count_ones(), "{m}");
    }
    // Multiplexer: Y is the data input that S1 S0 point at.
    let t = truth_table(&example("Multiplexor").circuit).unwrap();
    assert_eq!(t.inputs, vec!["D0", "D1", "D2", "D3", "S0", "S1"]);
    for (m, row) in t.rows.iter().enumerate() {
        let (s0, s1) = (m >> 1 & 1, m & 1);
        assert_eq!(row[0], m >> (5 - (s1 * 2 + s0)) & 1 == 1, "{m}");
    }
    // Shift register: a 1 at D walks through Q0, Q1, Q2, one clock each.
    let mut c = example("Registro de desplazamiento").circuit;
    c.comps[0].on = true;
    let mut sim = Sim::new(&c);
    let ffs: Vec<usize> = c.comps.iter().enumerate().filter(|(_, x)| x.kind == P::FfD).map(|(i, _)| i).collect();
    let mut seen = Vec::new();
    for _ in 0..3 {
        sim.step(&c);
        sim.step(&c);
        seen.push(ffs.iter().map(|f| sim.state(*f)).collect::<Vec<_>>());
    }
    assert_eq!(seen, vec![vec![1, 0, 0], vec![1, 1, 0], vec![1, 1, 1]]);
    // RAM: write 9 at address 1, look at address 0 and come back.
    let mut c = example("RAM: escribir").circuit;
    let sw = |c: &Circuit, name: &str| c.comps.iter().position(|x| x.label == name).unwrap();
    for name in ["A0", "DI3", "DI0", "WE"] {
        let i = sw(&c, name);
        c.comps[i].on = true;
    }
    let mut sim = Sim::new(&c);
    let clk = sw(&c, "CLK");
    c.comps[clk].on = true;
    sim.propagate(&c);
    assert_eq!(sim.ram_words(0), &[0, 9, 0, 0]);
    let a0 = sw(&c, "A0");
    c.comps[a0].on = false;
    sim.propagate(&c);
    assert!(!sim.output(0, 0) && !sim.output(0, 3));
    c.comps[a0].on = true;
    sim.propagate(&c);
    assert!(sim.output(0, 0) && sim.output(0, 3));
    // Majority of three: AB + AC + BC.
    let k = example("mayoría").kmap;
    let (ones, _, dc) = logic::split(&k.cells);
    let g = logic::minimize(3, &ones, &dc);
    assert_eq!(logic::sop_text(&g, &vars(3)).split(" + ").count(), 3);
    assert_eq!(g.iter().map(|x| x.literals(3)).sum::<u32>(), 6);
}

#[test]
fn copies_keep_their_wires_and_labels_join_nodes() {
    use PartKind as K;
    // Copying the divider's two resistors and pasting them: two new parts, wired the same way.
    let mut s = analog("Divisor de tensión");
    let ids: Vec<u32> = s.parts.iter().filter(|p| p.kind == K::Resistor).map(|p| p.id).collect();
    let clip = s.copy(&ids);
    assert_eq!((clip.parts.len(), clip.wires.len()), (2, 1));
    let (parts, wires) = (s.parts.len(), s.wires.len());
    let new = s.paste(&clip, [40.0, 40.0]);
    assert_eq!((s.parts.len(), s.wires.len(), new.len()), (parts + 2, wires + 1, 2));
    let labels: Vec<&str> = s.parts.iter().filter(|p| p.kind == K::Resistor).map(|p| p.label.as_str()).collect();
    assert_eq!(labels, vec!["R1", "R2", "R3", "R4"]);
    assert!(s.run().is_ok());
    // Node labels: a divider with no wire between the source and the first resistor, only the name «vcc».
    let mut s = Schematic::default();
    let v = s.add(K::Vdc, [0.0, 0.0]);
    let (r1, r2, g) = (s.add(K::Resistor, [100.0, 0.0]), s.add(K::Resistor, [200.0, 0.0]), s.add(K::Ground, [0.0, 100.0]));
    let (l1, l2, other) = (s.add(K::Label, [0.0, 0.0]), s.add(K::Label, [0.0, 0.0]), s.add(K::Label, [0.0, 0.0]));
    for (id, name) in [(l1, "vcc"), (l2, "vcc"), (other, "medio")] {
        s.part_mut(id).unwrap().label = name.into();
    }
    s.part_mut(v).unwrap().params[0] = "9".into();
    for (a, b) in [((v, 0), (l1, 0)), ((l2, 0), (r1, 0)), ((r1, 1), (r2, 0)), ((r2, 1), (g, 0)), ((v, 1), (g, 0)), ((other, 0), (r1, 1))] {
        s.connect(a, b);
    }
    let Output::Op { lines, .. } = s.run().unwrap() else { panic!() };
    assert!(
        lines.contains(&("V(vcc)".to_string(), "9 V".to_string())) && lines.contains(&("V(medio)".to_string(), "4.5 V".to_string())),
        "{lines:?}"
    );
    // Digital: a pasted copy of the half adder is a second half adder, with names of its own.
    let mut c = example("Semisumador").circuit;
    let all: Vec<u32> = c.comps.iter().map(|x| x.id).collect();
    let clip = c.copy(&all);
    c.paste(&clip, [0.0, 300.0]);
    let t = truth_table(&c).unwrap();
    assert_eq!((t.inputs.len(), t.outputs.len()), (4, 4));
    assert!(t.inputs.contains(&"A2".to_string()) && t.outputs.contains(&"S2".to_string()));
}

// ---------------------------------------------------------------- buses and blocks

#[test]
fn buses_carry_numbers() {
    // Accumulator: adds 3 on every clock, 4 bits: 3, 6, 9, 12, 15, 2 (with carry on the way to 2).
    let c = example("Acumulador").circuit;
    let reg = c.comps.iter().position(|x| x.kind == P::RegBus(4)).unwrap();
    let carry = c.comps.iter().position(|x| x.label == "Cout").unwrap();
    let mut sim = Sim::new(&c);
    let mut seen = Vec::new();
    for _ in 0..6 {
        let before = sim.input(carry, 0);
        sim.step(&c);
        sim.step(&c);
        seen.push((sim.state(reg), before));
    }
    assert_eq!(seen.iter().map(|s| s.0).collect::<Vec<_>>(), vec![3, 6, 9, 12, 15, 2]);
    assert!(seen[5].1 && !seen[0].1, "carry when 15 + 3 overflows");
    // The viewer's signal is recorded as a number.
    let t = sim.traces.iter().find(|t| t.name == "ACC").unwrap();
    assert_eq!((t.bits, *t.samples.last().unwrap()), (4, 2));
    // Counter with a comparator: counts 0…9 and starts again.
    let c = example("módulo ajustable").circuit;
    let ctr = c.comps.iter().position(|x| x.kind == P::CountBus(4)).unwrap();
    let mut sim = Sim::new(&c);
    let mut seen = Vec::new();
    for _ in 0..12 {
        sim.step(&c);
        sim.step(&c);
        seen.push(sim.state(ctr));
    }
    assert_eq!(seen, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 1, 2]);
    // Widths: a bus cannot go into a one-bit pin.
    let (num, led) = (c.comps.iter().find(|x| x.label == "LIM").unwrap().id, c.comps.iter().find(|x| x.label == "FIN").unwrap().id);
    assert_eq!(c.widths((num, 0), (led, 0)), Some((4, 1)));
    // Join and split, the load of the counter, counting down, the shift register and the up/down counter.
    let mut c = Circuit::default();
    let bits: Vec<u32> = (0..4).map(|k| c.add(P::Switch, [0.0, 0.0], &format!("b{k}"))).collect();
    let join = c.add(P::Join(4), [0.0, 0.0], "");
    let split = c.add(P::Split(4), [0.0, 0.0], "");
    let (load, up, clk) = (c.add(P::Switch, [0.0, 0.0], "load"), c.add(P::Switch, [0.0, 0.0], "up"), c.add(P::Switch, [0.0, 0.0], "clk"));
    let ctr = c.add(P::CountBus(4), [0.0, 0.0], "");
    let (srg, ud) = (c.add(P::ShiftReg(4), [0.0, 0.0], ""), c.add(P::UpDown(4), [0.0, 0.0], ""));
    for (k, b) in bits.iter().enumerate() {
        c.connect((*b, 0), (join, k as u8));
    }
    for (from, to) in [
        ((join, 0), (split, 0)),
        ((join, 0), (ctr, 0)),
        ((load, 0), (ctr, 1)),
        ((up, 0), (ctr, 2)),
        ((clk, 0), (ctr, 5)),
        ((bits[3], 0), (srg, 0)),
        ((clk, 0), (srg, 1)),
        ((clk, 0), (ud, 0)),
        ((up, 0), (ud, 1)),
    ] {
        c.connect(from, to);
    }
    let at = |c: &Circuit, id: u32| c.comps.iter().position(|x| x.id == id).unwrap();
    let set = |c: &mut Circuit, id: u32, v: bool| {
        let i = c.comps.iter().position(|x| x.id == id).unwrap();
        c.comps[i].on = v;
    };
    // b0 is the first (most significant) pin: 1011 = 11.
    for (k, v) in [true, false, true, true].iter().enumerate() {
        set(&mut c, bits[k], *v);
    }
    let mut sim = Sim::new(&c);
    assert_eq!(sim.output_word(at(&c, join), 0), 11);
    assert_eq!((0..4).map(|p| sim.output(at(&c, split), p) as u8).collect::<Vec<_>>(), vec![1, 0, 1, 1]);
    let tick = |c: &mut Circuit, sim: &mut Sim| {
        set(c, clk, true);
        sim.propagate(c);
        set(c, clk, false);
        sim.propagate(c);
    };
    set(&mut c, load, true);
    tick(&mut c, &mut sim);
    assert_eq!(sim.state(at(&c, ctr)), 11);
    set(&mut c, load, false);
    tick(&mut c, &mut sim);
    tick(&mut c, &mut sim);
    // «up» is 0: both counters go down; the shift register has taken three 1s.
    assert_eq!((sim.state(at(&c, ctr)), sim.state(at(&c, ud)), sim.state(at(&c, srg))), (9, 13, 0b111));
    set(&mut c, up, true);
    tick(&mut c, &mut sim);
    assert_eq!((sim.state(at(&c, ctr)), sim.state(at(&c, ud))), (10, 14));
}

#[test]
fn a_circuit_works_as_a_part_of_another() {
    // Two full adders as blocks: the three LEDs read A + B for every pair of 2-bit numbers.
    let p = example("Sumador de 2 bits");
    let t = truth_table(&p.circuit).unwrap();
    assert_eq!(t.inputs, vec!["A0", "A1", "B0", "B1"]);
    for (m, row) in t.rows.iter().enumerate() {
        let (a0, a1, b0, b1) = (m >> 3 & 1, m >> 2 & 1, m >> 1 & 1, m & 1);
        // The LEDs come in the order of their names: S0, S1, S2.
        let sum = row.iter().rev().fold(0, |acc, b| acc << 1 | *b as usize);
        assert_eq!(sum, (a1 * 2 + a0) + (b1 * 2 + b0), "{m}");
    }
    // The block shows the names of its circuit's ports, and survives saving.
    let block = p.circuit.comps.iter().find(|x| matches!(x.kind, P::Sub { .. })).unwrap();
    assert_eq!(block.pin_names(), (vec!["A".to_string(), "B".into(), "Cin".into()], vec!["Cout".to_string(), "S".into()]));
    assert_eq!(Project::from_json(&p.to_json().unwrap()).unwrap(), p);
    // A block that remembers: a T flip-flop inside divides the clock by two outside.
    let mut inner = Circuit::default();
    let (one, clk, ff, q) = (
        inner.add(P::One, [0.0, 0.0], ""),
        inner.add(P::Switch, [0.0, 0.0], "CLK"),
        inner.add(P::FfT, [0.0, 0.0], ""),
        inner.add(P::Led, [0.0, 0.0], "Q"),
    );
    for (from, to) in [((one, 0), (ff, 0)), ((clk, 0), (ff, 1)), ((ff, 0), (q, 0))] {
        inner.connect(from, to);
    }
    let block = jerasim_engine::circuit::Block { name: "divisor".into(), circuit: inner };
    let mut c = Circuit::default();
    let clock = c.add(P::Clock, [0.0, 0.0], "CLK");
    let (d1, d2) = (c.add_block(&block, [0.0, 0.0]), c.add_block(&block, [0.0, 0.0]));
    let led = c.add(P::Led, [0.0, 0.0], "f/4");
    for (from, to) in [((clock, 0), (d1, 0)), ((d1, 0), (d2, 0)), ((d2, 0), (led, 0))] {
        c.connect(from, to);
    }
    assert!(truth_table(&c).is_err());
    let mut sim = Sim::new(&c);
    let mut seen = Vec::new();
    for _ in 0..16 {
        sim.step(&c);
        seen.push(sim.input(3, 0) as u8);
    }
    // The output changes every four steps: a period of eight, four times the clock's two.
    let changes: Vec<usize> = (1..seen.len()).filter(|k| seen[*k] != seen[k - 1]).collect();
    assert_eq!(changes.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>(), vec![4, 4]);
}

// ---------------------------------------------------------------- instruments

#[test]
fn instruments_read_what_a_hand_calculation_gives() {
    use jerasim_engine::schematic::{AnKind, PartKind as K, Schematic};
    let reading = |s: &Schematic, id: u32| {
        let out = s.run().unwrap();
        s.readings(&out).into_iter().find(|r| r.part == id).map(|r| (r.main, r.more)).unwrap()
    };
    let set = |s: &mut Schematic, id: u32, values: &[&str]| s.part_mut(id).unwrap().params = values.iter().map(|v| v.to_string()).collect();
    // A divider of 10 V, 1k over 3k, then a multimeter in each mode.
    let mut s = Schematic::default();
    let (v, r1, r2, g, mm) = (
        s.add(K::Vdc, [0.0, 0.0]),
        s.add(K::Resistor, [0.0, 0.0]),
        s.add(K::Resistor, [0.0, 0.0]),
        s.add(K::Ground, [0.0, 0.0]),
        s.add(K::Multimeter, [0.0, 0.0]),
    );
    set(&mut s, v, &["10"]);
    set(&mut s, r2, &["3k"]);
    for (a, b) in [((v, 0), (r1, 0)), ((r1, 1), (r2, 0)), ((r2, 1), (g, 0)), ((v, 1), (g, 0)), ((mm, 0), (r2, 0)), ((mm, 1), (g, 0))] {
        s.connect(a, b);
    }
    assert_eq!(reading(&s, mm).0, "7.5 V");
    // In series, as an ammeter: 10 V / 4k.
    s.wires.retain(|w| !(w.a.0 == mm || w.b.0 == mm) && *w != jerasim_engine::schematic::Link { a: (r1, 1), b: (r2, 0) });
    s.connect((r1, 1), (mm, 0));
    s.connect((mm, 1), (r2, 0));
    set(&mut s, mm, &["3"]);
    assert_eq!(reading(&s, mm).0, "2.5 mA");
    // As an ohmmeter on its own: 1k in series with 3k.
    let mut s = Schematic::default();
    let (r1, r2, g, mm) =
        (s.add(K::Resistor, [0.0, 0.0]), s.add(K::Resistor, [0.0, 0.0]), s.add(K::Ground, [0.0, 0.0]), s.add(K::Multimeter, [0.0, 0.0]));
    set(&mut s, r2, &["3k"]);
    set(&mut s, mm, &["5"]);
    for (a, b) in [((mm, 0), (r1, 0)), ((r1, 1), (r2, 0)), ((r2, 1), (g, 0)), ((mm, 1), (g, 0))] {
        s.connect(a, b);
    }
    assert_eq!(reading(&s, mm).0, "4 kΩ");

    // The generator's square wave of ±2 V around 1 V: mean 1 V, and 2 V RMS without it.
    // A wattmeter on a 100 Ω load fed with a 10 V sine: 0.5 W, power factor 1.
    let mut s = Schematic::default();
    let (fg, r, g, mm, w, osc) = (
        s.add(K::Generator, [0.0, 0.0]),
        s.add(K::Resistor, [0.0, 0.0]),
        s.add(K::Ground, [0.0, 0.0]),
        s.add(K::Multimeter, [0.0, 0.0]),
        s.add(K::Wattmeter, [0.0, 0.0]),
        s.add(K::Scope, [0.0, 0.0]),
    );
    set(&mut s, r, &["100"]);
    for (a, b) in [
        ((fg, 0), (w, 2)),
        ((w, 3), (r, 0)),
        ((r, 1), (g, 0)),
        ((fg, 1), (g, 0)),
        ((w, 0), (r, 0)),
        ((w, 1), (g, 0)),
        ((mm, 0), (fg, 0)),
        ((mm, 1), (g, 0)),
        ((osc, 0), (r, 0)),
    ] {
        s.connect(a, b);
    }
    s.analysis.kind = AnKind::Tran;
    s.analysis.stop = "4m".into();
    set(&mut s, fg, &["2", "2", "1k", "1", "50"]);
    set(&mut s, mm, &["1"]);
    let close = |text: &str, want: f64, unit: &str| {
        let (number, u) = text.split_once(' ').unwrap();
        assert!(u == unit && (number.parse::<f64>().unwrap() - want).abs() < want.abs() * 0.02, "{text} is not {want} {unit}");
    };
    close(&reading(&s, mm).0, 1.0, "V");
    set(&mut s, mm, &["2"]);
    close(&reading(&s, mm).0, 2.0, "V");
    set(&mut s, fg, &["1", "10", "1k", "0", "50"]);
    let (power, more) = reading(&s, w);
    close(&power, 500.0, "mW");
    assert_eq!(more.last().unwrap(), "fp = 1.000");
    // The scope's channel A is plotted under its name; channel B has no wire and is left out.
    let Ok(jerasim_engine::schematic::Output::Plot { traces, .. }) = s.run() else { panic!() };
    let names: Vec<&str> = traces.iter().map(|t| t.name.as_str()).collect();
    assert!(names.contains(&"V(OSC1.A)") && !names.contains(&"V(OSC1.B)"), "{names:?}");
    // With a capacitor instead, the current leads by 90°: no mean power.
    s.part_mut(r).unwrap().kind = K::Capacitor;
    set(&mut s, r, &["1u"]);
    s.analysis.stop = "10m".into();
    let (power, more) = reading(&s, w);
    let factor: f64 = more.last().unwrap().trim_start_matches("fp = ").parse().unwrap();
    assert!(factor.abs() < 0.05, "{power} {more:?}");

    // The Bode analyser gives output over input: an RC low-pass at its corner is -3 dB and -45°,
    // even when the source is not 1 V.
    let mut s = Schematic::default();
    let (fg, r, c, g, ab) = (
        s.add(K::Generator, [0.0, 0.0]),
        s.add(K::Resistor, [0.0, 0.0]),
        s.add(K::Capacitor, [0.0, 0.0]),
        s.add(K::Ground, [0.0, 0.0]),
        s.add(K::BodeMeter, [0.0, 0.0]),
    );
    let rs = s.add(K::Resistor, [0.0, 0.0]);
    set(&mut s, c, &["159.155n"]);
    for (a, b) in [((fg, 0), (rs, 0)), ((rs, 1), (r, 0)), ((r, 1), (c, 0)), ((c, 1), (g, 0)), ((fg, 1), (g, 0)), ((ab, 0), (r, 0)), ((ab, 1), (c, 0))]
    {
        s.connect(a, b);
    }
    s.analysis.kind = AnKind::Ac;
    s.analysis.f1 = "10".into();
    s.analysis.f2 = "100k".into();
    let Ok(jerasim_engine::schematic::Output::Plot { x, traces, phase, .. }) = s.run() else { panic!() };
    let k = x.iter().position(|f| *f >= 1000.0).unwrap();
    let (gain, angle) =
        (traces.iter().find(|t| t.name.starts_with("AB1")).unwrap().y[k], phase.iter().find(|t| t.name.starts_with("AB1")).unwrap().y[k]);
    assert!((gain + 3.01).abs() < 0.1 && (angle + 45.0).abs() < 1.0, "{gain} dB, {angle}°");
}

#[test]
fn the_examples_with_instruments_give_the_textbook_numbers() {
    let read = |name: &str, kind: jerasim_engine::schematic::PartKind| {
        let s = analog(name);
        let out = s.run().unwrap();
        let id = s.parts.iter().find(|p| p.kind == kind).unwrap().id;
        s.readings(&out).into_iter().find(|r| r.part == id).unwrap()
    };
    use jerasim_engine::schematic::PartKind as K;
    assert_eq!(read("Multímetro: resistencia", K::Multimeter).main, "2 kΩ");
    // 230 V on 100 + j100 Ω: 1.626 A, P = 264.5 W, S = 374 VA, power factor 0.707.
    let w = read("Potencia en alterna", K::Wattmeter);
    let number = |text: &str| text.trim_start_matches(|c: char| !c.is_ascii_digit()).split(' ').next().unwrap().parse::<f64>().unwrap();
    assert!((number(&w.main) - 264.5).abs() < 1.5, "{}", w.main);
    assert!((number(&w.more[0]) - 374.0).abs() < 2.0 && (number(&w.more[1]) - 0.707).abs() < 0.004, "{:?}", w.more);
    // The multimeter on the coil, in AC: 1.626 A · 100 Ω.
    assert!((number(&read("Potencia en alterna", K::Multimeter).main) - 162.6).abs() < 1.0);
    // The bench: both channels of the oscilloscope are there, and B stays inside A.
    let Ok(jerasim_engine::schematic::Output::Plot { traces, .. }) = analog("Laboratorio: filtro RC").run() else { panic!() };
    let peak = |name: &str| traces.iter().find(|t| t.name == name).unwrap().y.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    assert!((peak("V(OSC1.A)") - 1.0).abs() < 0.01 && peak("V(OSC1.B)") > 0.9 && peak("V(OSC1.B)") < 1.0);
}

// ---------------------------------------------------------------- digital among analog

#[test]
fn digital_parts_work_among_analog_ones() {
    let run = |name: &str| analog(name).run().unwrap();
    let freq = |out: &Output, name: &str| {
        let (x, y) = trace(out, name);
        jerasim_engine::analog::measure(x, y).unwrap()
    };
    // The timer: f = 1/(ln2·(Ra + 2Rb)·C) = 5841 Hz, high (Ra + Rb)/(Ra + 2Rb) of the time,
    // and the capacitor swings between one and two thirds of the supply.
    let out = run("Temporizador 555");
    // The first cycle is longer (the capacitor starts empty): measure after it.
    let (x, y) = trace(&out, "V(sal)");
    let from = x.iter().position(|t| *t > 0.24e-3).unwrap();
    let m = jerasim_engine::analog::measure(&x[from..], &y[from..]).unwrap();
    assert!((m.freq.unwrap() - 5841.0).abs() < 60.0, "{:?}", m.freq);
    let cycles: Vec<f64> = x[from..].iter().zip(&y[from..]).filter(|(t, _)| **t <= x[from] + 4.0 / m.freq.unwrap()).map(|(_, v)| *v / 5.0).collect();
    let duty = cycles.iter().sum::<f64>() / cycles.len() as f64;
    assert!((duty - 0.595).abs() < 0.02, "{duty}");
    let (x, vc) = trace(&out, "V(vc)");
    let late: Vec<f64> = x.iter().zip(vc).filter(|(t, _)| **t > 0.3e-3).map(|(_, v)| *v).collect();
    let (lo, hi) = late.iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    assert!((lo - 5.0 / 3.0).abs() < 0.05 && (hi - 10.0 / 3.0).abs() < 0.05, "{lo} {hi}");
    // The inverter with hysteresis: f = 1/(2·ln2·R·C) = 721 Hz.
    let out = run("Oscilador con inversor");
    let (x, y) = trace(&out, "V(sal)");
    let from = x.iter().position(|t| *t > 2e-3).unwrap();
    let m = jerasim_engine::analog::measure(&x[from..], &y[from..]).unwrap();
    assert!((m.freq.unwrap() - 721.3).abs() < 8.0, "{:?}", m.freq);
    // The ladder: after n clock edges the output is 5·n/16 V.
    let out = run("Contador con conversor R-2R");
    let (x, y) = trace(&out, "V(sal)");
    for n in [1usize, 5, 10, 15] {
        // Edges come at 0, 1 ms, 2 ms…: the middle of the n-th high time.
        let k = x.iter().position(|t| *t >= (n as f64 - 0.5) * 1e-3 - 1e-9).unwrap();
        assert!((y[k] - 5.0 * n as f64 / 16.0).abs() < 0.02, "n = {n}: {}", y[k]);
    }
    // The flip-flop halves the clock: 1 kHz in, 500 Hz out.
    let out = run("Divisor de frecuencia");
    assert!((freq(&out, "V(Q)").freq.unwrap() - 500.0).abs() < 5.0);
    assert!((freq(&out, "V(reloj)").freq.unwrap() - 1000.0).abs() < 10.0);

    // Gates read voltages: a NAND of a 3 V and a 1 V input gives 5 V; with both at 3 V, 0 V.
    // And a sweep through the inverter with hysteresis switches at 2/3 on the way up.
    use jerasim_engine::schematic::{AnKind, PartKind as K, Schematic};
    let mut s = Schematic::default();
    let (va, vb, g, u, pr) = (
        s.add(K::Vdc, [0.0, 0.0]),
        s.add(K::Vdc, [0.0, 0.0]),
        s.add(K::Ground, [0.0, 0.0]),
        s.add(K::GateNand, [0.0, 0.0]),
        s.add(K::Probe, [0.0, 0.0]),
    );
    let sch = s.add(K::Schmitt, [0.0, 0.0]);
    let pr2 = s.add(K::Probe, [0.0, 0.0]);
    s.part_mut(pr).unwrap().label = "y".into();
    s.part_mut(pr2).unwrap().label = "h".into();
    for (a, b) in
        [((va, 0), (u, 0)), ((vb, 0), (u, 1)), ((va, 1), (g, 0)), ((vb, 1), (g, 0)), ((u, 2), (pr, 0)), ((va, 0), (sch, 0)), ((sch, 1), (pr2, 0))]
    {
        s.connect(a, b);
    }
    let y = |s: &Schematic| match s.run().unwrap() {
        Output::Op { lines, .. } => lines.iter().find(|l| l.0 == "V(y)").unwrap().1.clone(),
        _ => panic!(),
    };
    s.part_mut(va).unwrap().params = vec!["3".into()];
    s.part_mut(vb).unwrap().params = vec!["1".into()];
    assert_eq!(y(&s), "5 V");
    s.part_mut(vb).unwrap().params = vec!["3".into()];
    assert_eq!(y(&s), "0 V");
    s.analysis.kind = AnKind::Dc;
    s.analysis.source = s.part(va).unwrap().label.clone();
    s.analysis.from = "0".into();
    s.analysis.to = "5".into();
    let out = s.run().unwrap();
    let (x, h) = trace(&out, "V(h)");
    let flip = x[h.iter().position(|v| *v < 2.5).unwrap()];
    assert!((flip - 10.0 / 3.0).abs() < 0.06, "{flip}");
}

// ---------------------------------------------------------------- a more faithful engine

#[test]
fn the_engine_knows_temperature_parameters_and_current_controlled_sources() {
    let op = |text: &str| match spice::run(text).unwrap() {
        Output::Op { lines, .. } => lines,
        _ => panic!(),
    };
    let value =
        |lines: &[(String, String)], name: &str| lines.iter().find(|l| l.0 == name).unwrap_or_else(|| panic!("{name} in {lines:?}")).1.clone();
    // F and H follow the current of a voltage source: 1 mA in, 5 mA and 2 V out.
    let lines = op("V1 1 0 1\nR1 1 2 1k\nVs 2 0 0\nF1 0 3 Vs 5\nR2 3 0 1k\nH1 4 0 Vs 2k\nR3 4 0 1k\n.op");
    assert_eq!((value(&lines, "V(3)"), value(&lines, "V(4)")), ("5 V".to_string(), "2 V".to_string()));
    // Parameters and expressions in braces: a divider of R over 2R gives two thirds.
    let lines = op(".param R=1k Vin={2*3}\nV1 a 0 {Vin}\nR1 a b {R}\nR2 b 0 {2*R}\n.op");
    assert_eq!(value(&lines, "V(b)"), "4 V");
    // .step tries each value and names the results.
    let lines = op(".param R=1k\n.step param R list 1k 3k\nV1 a 0 8\nR1 a b 1k\nR2 b 0 {R}\n.op");
    assert_eq!((value(&lines, "V(b) [r=1k]"), value(&lines, "V(b) [r=3k]")), ("4 V".to_string(), "6 V".to_string()));
    // A diode at 1 mA drops about 2 mV less for each degree.
    let drop = |temp: &str| {
        let lines = op(&format!("I1 0 a 1m\nD1 a 0 D\n.temp {temp}\n.op"));
        parse_value(&value(&lines, "V(a)").replace(' ', "")).unwrap() * 1e3
    };
    let per_degree = (drop("77") - drop("27")) / 50.0;
    assert!((-2.6..=-1.4).contains(&per_degree), "{per_degree} mV/°C ({} at 27 °C)", drop("27"));

    // On the sheet: the same divider tried with two values, and a current mirror made of a
    // current-controlled source.
    use jerasim_engine::schematic::{PartKind as K, Schematic};
    let mut s = Schematic::default();
    let (v, r1, r2, g, f, r3) = (
        s.add(K::Vdc, [0.0, 0.0]),
        s.add(K::Resistor, [0.0, 0.0]),
        s.add(K::Resistor, [0.0, 0.0]),
        s.add(K::Ground, [0.0, 0.0]),
        s.add(K::Cccs, [0.0, 0.0]),
        s.add(K::Resistor, [0.0, 0.0]),
    );
    let pr = s.add(K::Probe, [0.0, 0.0]);
    s.part_mut(pr).unwrap().label = "sal".into();
    s.part_mut(v).unwrap().params = vec!["8".into()];
    s.part_mut(f).unwrap().params = vec!["2".into()];
    // 8 V over R1 + R2 through the sensing pins; twice that current into R3.
    for (a, b) in [
        ((v, 0), (r1, 0)),
        ((r1, 1), (f, 0)),
        ((f, 1), (r2, 0)),
        ((r2, 1), (g, 0)),
        ((v, 1), (g, 0)),
        ((f, 2), (g, 0)),
        ((f, 3), (r3, 0)),
        ((r3, 1), (g, 0)),
        ((pr, 0), (r3, 0)),
    ] {
        s.connect(a, b);
    }
    let Output::Op { lines, .. } = s.run().unwrap() else { panic!() };
    assert_eq!(value(&lines, "V(sal)"), "8 V");
    s.analysis.step_part = "R2".into();
    s.analysis.step_values = "1k 3k".into();
    let Output::Op { lines, .. } = s.run().unwrap() else { panic!() };
    assert_eq!((value(&lines, "V(sal) [R2=1k]"), value(&lines, "V(sal) [R2=3k]")), ("8 V".to_string(), "4 V".to_string()));
    // Temperature on the sheet, and a capacitance inside a transistor that takes gain away
    // at high frequency.
    let mut amp = analog("emisor común");
    amp.analysis.kind = jerasim_engine::schematic::AnKind::Ac;
    amp.analysis.f1 = "1k".into();
    amp.analysis.f2 = "10Meg".into();
    let top = |s: &Schematic| match s.run().unwrap() {
        Output::Plot { traces, .. } => (traces.last().unwrap().y[0], *traces.last().unwrap().y.last().unwrap()),
        _ => panic!(),
    };
    let plain = top(&amp);
    let q = amp.parts.iter().position(|p| p.kind == K::Npn).unwrap();
    amp.parts[q].params.resize(5, "0".into());
    amp.parts[q].params[4] = "100p".into();
    let slow = top(&amp);
    assert!((plain.0 - slow.0).abs() < 0.5 && slow.1 < plain.1 - 6.0, "{plain:?} {slow:?}");
    amp.analysis.temp = "caliente".into();
    assert!(amp.run().unwrap_err().contains("temperatura"));
}

#[test]
fn the_steps_of_a_nodal_analysis_and_the_newer_mixed_parts() {
    // Two nodes, a voltage source and a current source: Va = 5.5 V, Vb = 3.75 V.
    let steps = analog("Método de nudos").steps().unwrap();
    assert!(steps.last().unwrap().contains("V(a) = 5.5 V") && steps.last().unwrap().contains("V(b) = 3.75 V"), "{steps:#?}");
    // Node a: (1/1k + 1/2k + 1/1k)·Va − (1/1k)·Vb − (1/1k)·V1 = 0, written in mS and mA.
    assert!(steps.iter().any(|l| l.starts_with("Nudo a:") && l.contains("2.5·V(a)") && l.contains("- V(b)")), "{steps:#?}");
    // A circuit with a diode has no such page.
    assert!(analog("Rectificador de media onda").steps().is_none());

    // A/D then D/A: 3.3 V of 5 is 10 sixteenths (3.125 V); a JK with both inputs at 1 halves
    // the clock; a comparator says which input is higher.
    use jerasim_engine::schematic::{PartKind as K, Schematic};
    let mut s = Schematic::default();
    let (v, g, adc, dac, pr) = (
        s.add(K::Vdc, [0.0, 0.0]),
        s.add(K::Ground, [0.0, 0.0]),
        s.add(K::Adc4, [0.0, 0.0]),
        s.add(K::Dac4, [0.0, 0.0]),
        s.add(K::Probe, [0.0, 0.0]),
    );
    let (cmp, pr2, text) = (s.add(K::Comparator, [0.0, 0.0]), s.add(K::Probe, [0.0, 0.0]), s.add(K::Text, [0.0, 0.0]));
    s.part_mut(v).unwrap().params = vec!["3.3".into()];
    s.part_mut(pr).unwrap().label = "sal".into();
    s.part_mut(pr2).unwrap().label = "mayor".into();
    s.part_mut(text).unwrap().label = "Una nota no cambia nada".into();
    for (a, b) in [((v, 0), (adc, 0)), ((v, 1), (g, 0)), ((dac, 4), (pr, 0)), ((cmp, 0), (v, 0)), ((cmp, 1), (dac, 4)), ((cmp, 2), (pr2, 0))] {
        s.connect(a, b);
    }
    for k in 0..4 {
        s.connect((adc, 1 + k), (dac, k));
    }
    let Output::Op { lines, .. } = s.run().unwrap() else { panic!() };
    let value = |name: &str| lines.iter().find(|l| l.0 == name).unwrap().1.clone();
    assert_eq!((value("V(sal)"), value("V(mayor)")), ("3.125 V".to_string(), "5 V".to_string()));
    let mut s = Schematic::default();
    let (clk, one, g, jk, pr) = (
        s.add(K::Vpulse, [0.0, 0.0]),
        s.add(K::Vdc, [0.0, 0.0]),
        s.add(K::Ground, [0.0, 0.0]),
        s.add(K::FlipJk, [0.0, 0.0]),
        s.add(K::Probe, [0.0, 0.0]),
    );
    s.part_mut(pr).unwrap().label = "q".into();
    for (a, b) in [((clk, 0), (jk, 2)), ((one, 0), (jk, 0)), ((one, 0), (jk, 1)), ((clk, 1), (g, 0)), ((one, 1), (g, 0)), ((jk, 3), (pr, 0))] {
        s.connect(a, b);
    }
    s.analysis.kind = AnKind::Tran;
    s.analysis.stop = "8m".into();
    let out = s.run().unwrap();
    let (x, y) = trace(&out, "V(q)");
    assert!((jerasim_engine::analog::measure(x, y).unwrap().freq.unwrap() - 500.0).abs() < 5.0);
}

#[test]
fn the_word_generator_plays_its_words_and_the_analyser_draws_them() {
    let c = example("Generador de palabras").circuit;
    let hex = c.comps.iter().position(|x| x.kind == P::Hex(4)).unwrap();
    let mut sim = Sim::new(&c);
    let mut seen = vec![sim.input_word(hex, 0)];
    for _ in 0..8 {
        sim.step(&c);
        sim.step(&c);
        seen.push(sim.input_word(hex, 0));
    }
    // Six words, and round again.
    assert_eq!(seen, vec![1, 2, 4, 8, 4, 2, 1, 2, 4]);
    // The analyser has a line for each of its four wired channels, and the first word (0001,
    // split with the heaviest bit first) shows on the last of them.
    let lines: Vec<&str> = sim.traces.iter().filter(|t| t.name.starts_with('L')).map(|t| t.name.as_str()).collect();
    assert_eq!(lines, vec!["L0", "L1", "L2", "L3"]);
    let first = |name: &str| sim.traces.iter().find(|t| t.name == name).unwrap().samples[0];
    assert_eq!((first("L0"), first("L3")), (0, 1));
}

#[test]
fn a_digital_block_works_as_a_part_of_an_analog_sheet() {
    use jerasim_engine::circuit::Block;
    use jerasim_engine::schematic::{PartKind as K, Schematic};
    // The full adder among sources: 5 V + 5 V + 0 V is 10 in binary, so Cout = 5 V and S = 0 V.
    let block = Block { name: "Sumador completo".into(), circuit: example("Sumador completo").circuit };
    let mut s = Schematic::default();
    let (v, g, x) = (s.add(K::Vdc, [0.0, 0.0]), s.add(K::Ground, [0.0, 0.0]), s.add_block(&block, [0.0, 0.0]));
    let (cout, sum) = (s.add(K::Probe, [0.0, 0.0]), s.add(K::Probe, [0.0, 0.0]));
    s.part_mut(cout).unwrap().label = "cout".into();
    s.part_mut(sum).unwrap().label = "s".into();
    assert_eq!((0..5).map(|k| s.part(x).unwrap().pin_name(k)).collect::<Vec<_>>(), vec!["A", "B", "Cin", "Cout", "S"]);
    for (a, b) in [((v, 0), (x, 0)), ((v, 0), (x, 1)), ((v, 1), (g, 0)), ((x, 3), (cout, 0)), ((x, 4), (sum, 0))] {
        s.connect(a, b);
    }
    let Output::Op { lines, .. } = s.run().unwrap() else { panic!() };
    let value = |name: &str| lines.iter().find(|l| l.0 == name).unwrap().1.clone();
    assert_eq!((value("V(cout)"), value("V(s)")), ("5 V".to_string(), "0 V".to_string()));
    // It survives saving with its circuit inside.
    let text = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<Schematic>(&text).unwrap(), s);

    // A block that remembers: a T flip-flop always at 1 halves a 1 kHz clock from a pulse source.
    let mut inner = Circuit::default();
    let (one, clk, ff, q) = (
        inner.add(P::One, [0.0, 0.0], ""),
        inner.add(P::Switch, [0.0, 0.0], "CLK"),
        inner.add(P::FfT, [0.0, 0.0], ""),
        inner.add(P::Led, [0.0, 0.0], "Q"),
    );
    for (from, to) in [((one, 0), (ff, 0)), ((clk, 0), (ff, 1)), ((ff, 0), (q, 0))] {
        inner.connect(from, to);
    }
    let mut s = Schematic::default();
    let (v, g, x, pr) = (
        s.add(K::Vpulse, [0.0, 0.0]),
        s.add(K::Ground, [0.0, 0.0]),
        s.add_block(&Block { name: "divisor".into(), circuit: inner }, [0.0, 0.0]),
        s.add(K::Probe, [0.0, 0.0]),
    );
    s.part_mut(pr).unwrap().label = "q".into();
    for (a, b) in [((v, 0), (x, 0)), ((v, 1), (g, 0)), ((x, 1), (pr, 0))] {
        s.connect(a, b);
    }
    s.analysis.kind = AnKind::Tran;
    s.analysis.stop = "8m".into();
    let out = s.run().unwrap();
    let (t, y) = trace(&out, "V(q)");
    assert!((jerasim_engine::analog::measure(t, y).unwrap().freq.unwrap() - 500.0).abs() < 5.0);
}

#[test]
fn the_timer_as_a_one_shot_gives_a_pulse_of_ln3_times_rc() {
    // R = 10k, C = 100n: 1.0986 ms high out of every 5 ms, whatever the 0.1 ms trigger lasts.
    let out = analog("Temporizador 555 monoestable").run().unwrap();
    let (x, y) = trace(&out, "V(sal)");
    let high: f64 = x.windows(2).zip(y.windows(2)).filter(|(_, v)| v[0] > 2.5).map(|(t, _)| t[1] - t[0]).sum();
    assert!((high / 2.0 - 1.0986e-3).abs() < 0.03e-3, "{high}");
    // And the capacitor never goes past two thirds of the supply.
    let (_, vc) = trace(&out, "V(vc)");
    assert!(vc.iter().fold(0.0f64, |m, v| m.max(*v)) < 10.0 / 3.0 + 0.05);
}

#[test]
fn the_boxes_for_the_guides_are_up_to_date() {
    // docs/guias holds, for each page of the guides, the box that links to its examples. Run
    // `cargo run -p jerasim-engine --example recuadros` after adding or renaming an example.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/guias");
    let boxes = jerasim_engine::guide_boxes();
    assert!(boxes.len() >= 20);
    for (page, html) in &boxes {
        let saved = std::fs::read_to_string(root.join(page)).unwrap_or_default();
        assert_eq!(&saved, html, "docs/guias/{page} is out of date");
    }
    // Every example is in one box, and its link names it in a way a browser sends whole.
    let all: String = boxes.iter().map(|b| b.1.as_str()).collect();
    for (_, p) in examples() {
        assert!(all.contains(&jerasim_engine::example_link(&p.name)), "{}", p.name);
    }
    assert_eq!(jerasim_engine::example_link("Filtro RC: paso bajo"), "https://helionacon-ui.github.io/jerasim/?ejemplo=Filtro%20RC%3A%20paso%20bajo");
}

#[test]
fn thevenin_real_amplifiers_power_and_distortion() {
    use jerasim_engine::schematic::{PartKind as K, Schematic};
    let set = |s: &mut Schematic, id: u32, values: &[&str]| {
        let p = s.part_mut(id).unwrap();
        for (k, v) in values.iter().enumerate() {
            p.params[k] = v.to_string();
        }
    };
    // 10 V with 1k over 3k, seen from the middle: 7.5 V behind 750 Ω, or 10 mA beside them.
    let mut s = Schematic::default();
    let (v, r1, r2, g) = (s.add(K::Vdc, [0.0, 0.0]), s.add(K::Resistor, [0.0, 0.0]), s.add(K::Resistor, [0.0, 0.0]), s.add(K::Ground, [0.0, 0.0]));
    set(&mut s, v, &["10"]);
    set(&mut s, r2, &["3k"]);
    for (a, b) in [((v, 0), (r1, 0)), ((r1, 1), (r2, 0)), ((r2, 1), (g, 0)), ((v, 1), (g, 0))] {
        s.connect(a, b);
    }
    let steps = s.thevenin((r2, 0), (g, 0)).unwrap();
    assert!(steps[0].ends_with("Vth = 7.5 V") && steps[1].ends_with("Rth = 750 Ω") && steps[2].contains("In = Vth / Rth = 10 mA"), "{steps:#?}");
    // The source gives 25 mW and the resistors take it: 6.25 mW and 18.75 mW.
    let Output::Op { lines, .. } = s.run().unwrap() else { panic!() };
    let value = |name: &str| lines.iter().find(|l| l.0 == name).unwrap().1.clone();
    assert_eq!((value("P(V1)"), value("P(R1)"), value("P(R2)")), ("25 mW".to_string(), "6.25 mW".to_string(), "18.75 mW".to_string()));

    // A real amplifier as a follower: its offset shows at the output, and a step comes out
    // as a ramp of its slew rate (0.5 V/µs: 2.5 V after 5 µs).
    let mut s = Schematic::default();
    let (v, u, g, pr) = (s.add(K::Vpulse, [0.0, 0.0]), s.add(K::OpAmp, [0.0, 0.0]), s.add(K::Ground, [0.0, 0.0]), s.add(K::Probe, [0.0, 0.0]));
    s.part_mut(pr).unwrap().label = "sal".into();
    set(&mut s, v, &["0", "5", "1", "0.5", "1n"]);
    for (a, b) in [((v, 0), (u, 1)), ((v, 1), (g, 0)), ((u, 2), (u, 0)), ((u, 2), (pr, 0))] {
        s.connect(a, b);
    }
    set(&mut s, u, &["100k", "13", "1Meg", "0", "0", "500k"]);
    s.analysis.kind = AnKind::Tran;
    s.analysis.stop = "20u".into();
    let out = s.run().unwrap();
    let (x, y) = trace(&out, "V(sal)");
    let at = |t: f64| y[x.iter().position(|v| *v >= t).unwrap()];
    assert!((at(5e-6) - 2.5).abs() < 0.3 && (at(19e-6) - 5.0).abs() < 0.1, "{} {}", at(5e-6), at(19e-6));
    // With an offset of 2 mV and the input at 0 V, 2 mV come out.
    let mut s2 = s.clone();
    s2.part_mut(v).unwrap().kind = K::Vdc;
    set(&mut s2, v, &["0"]);
    set(&mut s2, u, &["100k", "13", "0", "2m", "0", "0"]);
    s2.analysis.kind = AnKind::Op;
    let Output::Op { lines, .. } = s2.run().unwrap() else { panic!() };
    let out_v = parse_value(&lines.iter().find(|l| l.0 == "V(sal)").unwrap().1.replace(' ', "")).unwrap();
    assert!((out_v - 2e-3).abs() < 1e-5, "{out_v}");

    // A sine has no distortion; a square wave has 46 % counting up to harmonic 20.
    let t: Vec<f64> = (0..=4000).map(|k| k as f64 * 1e-5).collect();
    let sine: Vec<f64> = t.iter().map(|t| (2.0 * std::f64::consts::PI * 1000.0 * t).sin()).collect();
    let square: Vec<f64> = sine.iter().map(|v| v.signum()).collect();
    assert!(jerasim_engine::analog::thd(&t, &sine).unwrap() < 0.01);
    assert!((jerasim_engine::analog::thd(&t, &square).unwrap() - 0.457).abs() < 0.03);
}

#[test]
fn exercises_correct_themselves() {
    use jerasim_engine::exercise::{EXERCISES, check};
    for ex in EXERCISES {
        // Every exercise can be made and answered, and a new try is a different problem.
        let seeds: Vec<Vec<f64>> = (0..6).map(|seed| ex.answers(&ex.project(seed).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", ex.name))).collect();
        assert!(seeds.iter().all(|a| a.len() == ex.questions.len() && a.iter().all(|v| v.is_finite())), "{}", ex.name);
        assert!(seeds.iter().any(|a| *a != seeds[0]), "{} never changes", ex.name);
        assert_eq!(ex.answers(&ex.project(3).unwrap()).unwrap(), seeds[3]);
    }
    // The divider with the values of the example: 5 V, 5 mA, 25 mW; and how answers are read.
    let ex = &EXERCISES[0];
    let mut p = ex.project(0).unwrap();
    for (label, value) in [("V1", "10"), ("R1", "1k"), ("R2", "1k")] {
        p.analog.parts.iter_mut().find(|x| x.label == label).unwrap().params[0] = value.into();
    }
    let right = ex.answers(&p).unwrap();
    assert!((right[0] - 5.0).abs() < 1e-3 && (right[1] - 5e-3).abs() < 1e-6 && (right[2] - 25e-3).abs() < 1e-5, "{right:?}");
    assert_eq!(check("5", right[0], 0.02), Some(true));
    assert_eq!(check("5,05", right[0], 0.02), Some(true));
    assert_eq!(check("5m", right[1], 0.02), Some(true));
    assert_eq!(check("0.5", right[0], 0.02), Some(false));
    assert_eq!(check("cinco", right[0], 0.02), None);
}

#[test]
fn a_minimal_function_becomes_a_circuit_that_gives_the_same_table() {
    // For maps of 2 to 5 variables with every kind of cell, both ways of writing the answer
    // give a circuit whose truth table is the map (wherever the map says 0 or 1).
    for n in 2..=5usize {
        for seed in 0..6u32 {
            let cells: Vec<Val> = (0..1u32 << n)
                .map(|m| match (m.wrapping_mul(2_654_435_761).wrapping_add(seed * 97) >> 13) % 5 {
                    0 | 1 => Val::One,
                    2 => Val::X,
                    _ => Val::Zero,
                })
                .collect();
            let vars: Vec<String> = (0..n).map(|i| ((b'A' + i as u8) as char).to_string()).collect();
            let (ones, zeros, dc) = logic::split(&cells);
            for pos in [false, true] {
                let groups = logic::minimize(n, if pos { &zeros } else { &ones }, &dc);
                let circuit = logic::two_level(&vars, &groups, pos);
                let table = truth_table(&circuit).unwrap();
                for (m, row) in table.rows.iter().enumerate() {
                    match cells[m] {
                        Val::One => assert!(row[0], "n={n} seed={seed} pos={pos} m={m}"),
                        Val::Zero => assert!(!row[0], "n={n} seed={seed} pos={pos} m={m}"),
                        Val::X => {}
                    }
                }
            }
        }
    }
    // The constants: a map of all 0s and one of all 1s.
    let vars = vec!["A".to_string(), "B".to_string()];
    assert!(truth_table(&logic::two_level(&vars, &[], false)).unwrap().rows.iter().all(|r| !r[0]));
    let all = logic::minimize(2, &[0, 1, 2, 3], &[]);
    assert!(truth_table(&logic::two_level(&vars, &all, false)).unwrap().rows.iter().all(|r| r[0]));
}

#[test]
fn three_phases_are_a_third_of_a_turn_apart() {
    use jerasim_engine::schematic::PartKind as K;
    // Balanced star: 398 V between lines (√3 times 230 V) and no current in the neutral.
    let s = analog("Trifásica: carga en estrella");
    let out = s.run().unwrap();
    let reading = |kind: K| {
        let id = s.parts.iter().find(|p| p.kind == kind).unwrap().id;
        s.readings(&out).into_iter().find(|r| r.part == id).unwrap().main
    };
    let number = |text: &str| text.split(' ').next().unwrap().parse::<f64>().unwrap();
    assert!((number(&reading(K::Multimeter)) - 398.4).abs() < 2.0, "{}", reading(K::Multimeter));
    let (_, neutral) = trace(&out, "I(A1)");
    assert!(neutral.iter().all(|i| i.abs() < 1e-6));
    let (x, r) = trace(&out, "V(R)");
    let (_, t) = trace(&out, "V(T)");
    let (_, sp) = trace(&out, "V(S)");
    // A twelfth of a period in (30°): R and T are at half their peak and S at its lowest.
    let k = x.iter().position(|v| *v >= 20e-3 / 12.0).unwrap();
    assert!((sp[k] + 325.27).abs() < 1.0 && (r[k] - 162.6).abs() < 3.0 && (t[k] - 162.6).abs() < 3.0, "{} {} {}", r[k], sp[k], t[k]);
    // RL star: one phase takes 264.5 W with a power factor of 0.707.
    let s = analog("Potencia trifásica");
    let out = s.run().unwrap();
    let w = s.readings(&out).into_iter().next().unwrap();
    assert!((number(&w.main) - 264.5).abs() < 2.0 && w.more[1] == "fp = 0.707", "{} {:?}", w.main, w.more);
    // A sine source with a phase of 90° starts at its peak.
    let mut one = jerasim_engine::schematic::Schematic::default();
    let (v, g, p) = (one.add(K::Vsine, [0.0, 0.0]), one.add(K::Ground, [0.0, 0.0]), one.add(K::Probe, [0.0, 0.0]));
    one.part_mut(p).unwrap().label = "a".into();
    one.part_mut(v).unwrap().params = vec!["2".into(), "1k".into(), "0".into(), "90".into()];
    one.connect((v, 0), (p, 0));
    one.connect((v, 1), (g, 0));
    let Output::Op { lines, .. } = one.run().unwrap() else { panic!() };
    assert_eq!(lines[0].1, "2 V");
}

#[test]
fn a_part_in_a_mirror_has_its_pins_on_the_other_side() {
    use jerasim_engine::schematic::{PartKind as K, Schematic};
    let mut s = Schematic::default();
    let d = s.add(K::Diode, [0.0, 0.0]);
    let pins = K::Diode.pins();
    // As drawn: anode on the left, pointing left. In the mirror: on the right, pointing right.
    assert_eq!((s.part(d).unwrap().turned(pins[0].at), s.part(d).unwrap().turned_dir(pins[0].dir)), ([0.0, 10.0], 1));
    s.part_mut(d).unwrap().flip = true;
    assert_eq!((s.part(d).unwrap().turned(pins[0].at), s.part(d).unwrap().turned_dir(pins[0].dir)), ([60.0, 10.0], 0));
    // Turned a quarter after the mirror, the anode ends at the bottom, pointing down.
    s.part_mut(d).unwrap().rot = 1;
    assert_eq!((s.part(d).unwrap().turned(pins[0].at), s.part(d).unwrap().turned_dir(pins[0].dir)), ([10.0, 60.0], 2));
    // And it is saved only when it is set, so older files stay as they were.
    assert!(serde_json::to_string(&s).unwrap().contains("\"flip\":true"));
    s.part_mut(d).unwrap().flip = false;
    assert!(!serde_json::to_string(&s).unwrap().contains("flip"));
}

#[test]
fn the_users_library_gives_models_and_parts_of_their_own() {
    use jerasim_engine::schematic::{PartKind as K, Schematic};
    use jerasim_engine::userlib::UserLib;
    let text = "* mi biblioteca\n.model MiZener D(IS=1e-14 N=1\n+ BV=3.3)\n.subckt RECORTE ent sal masa\nR1 ent sal 1k\nD1 masa sal MiZener\n.ends\n.model BC999 NPN(BF=420 IS=2e-14)\n";
    let mut lib = UserLib::parse(text);
    assert_eq!((lib.models.len(), lib.parts.len()), (2, 1));
    assert_eq!(lib.model("mizener").unwrap().get("bv"), Some(3.3));
    assert_eq!(lib.parts[0].pins, vec!["ent", "sal", "masa"]);
    // Written and read again it is the same library; a name that comes again replaces the old one.
    assert_eq!(UserLib::parse(&lib.text()), lib);
    assert_eq!(lib.merge(UserLib::parse(".model BC999 NPN(BF=100)")), (1, 0));
    assert_eq!((lib.models.len(), lib.model("BC999").unwrap().get("bf")), (2, Some(100.0)));

    // The part on a sheet: 10 V through its 1k into its 3.3 V Zener leaves 3.3 V at «sal».
    let mut s = Schematic::default();
    let (v, g, x, pr) = (
        s.add(K::Vdc, [0.0, 0.0]),
        s.add(K::Ground, [0.0, 0.0]),
        s.add_custom(&lib.standalone(&lib.parts[0]), [0.0, 0.0]),
        s.add(K::Probe, [0.0, 0.0]),
    );
    s.part_mut(v).unwrap().params = vec!["10".into()];
    s.part_mut(pr).unwrap().label = "sal".into();
    assert_eq!((0..3).map(|k| s.part(x).unwrap().pin_name(k)).collect::<Vec<_>>(), vec!["ent", "sal", "masa"]);
    for (a, b) in [((v, 0), (x, 0)), ((v, 1), (g, 0)), ((x, 2), (g, 0)), ((x, 1), (pr, 0))] {
        s.connect(a, b);
    }
    let Output::Op { lines, .. } = s.run().unwrap() else { panic!() };
    let out = parse_value(&lines.iter().find(|l| l.0 == "V(sal)").unwrap().1.replace(' ', "")).unwrap();
    assert!((out - 3.3).abs() < 0.1, "{out}");
    // Two of them on the same sheet keep their inner parts apart, and the project is whole
    // after saving: the part carries its text.
    let y = s.add_custom(&lib.standalone(&lib.parts[0]), [0.0, 0.0]);
    for (a, b) in [((v, 0), (y, 0)), ((y, 2), (g, 0))] {
        s.connect(a, b);
    }
    assert!(s.run().is_ok());
    assert_eq!(serde_json::from_str::<Schematic>(&serde_json::to_string(&s).unwrap()).unwrap(), s);
}

#[test]
fn the_digital_exercises_generate_and_correct_themselves() {
    use jerasim_engine::exercise::{EXERCISES, ExKind, check};
    let digital: Vec<_> = EXERCISES.iter().filter(|e| e.subject == "Electrónica digital").collect();
    assert!(digital.len() >= 2, "there should be digital exercises");
    for ex in &digital {
        // Six seeds all make a solvable problem; the answers are whole, finite numbers.
        let answers: Vec<Vec<f64>> = (0..6).map(|s| ex.answers(&ex.project(s).unwrap()).unwrap()).collect();
        for a in &answers {
            assert_eq!(a.len(), ex.questions.len());
            assert!(a.iter().all(|v| v.is_finite() && *v >= 0.0 && (v.fract()).abs() < 1e-9), "{}: {a:?}", ex.name);
        }
        // Different seeds give different problems at least sometimes.
        assert!(answers.iter().any(|a| *a != answers[0]), "{} never changes", ex.name);
        // The same seed is reproducible.
        assert_eq!(ex.answers(&ex.project(2).unwrap()).unwrap(), answers[2]);
    }
    // Karnaugh: on a map built by hand, the counts match a hand simplification.
    let karnaugh = digital.iter().find(|e| matches!(e.kind, ExKind::Karnaugh { .. })).unwrap();
    let mut p = karnaugh.project(0).unwrap();
    // F = 1 only on the four minterms with A=1,B=1 (a 4-cell group): one product term, A·B.
    for (m, cell) in p.kmap.cells.iter_mut().enumerate() {
        *cell = if (m >> 3) & 1 == 1 && (m >> 2) & 1 == 1 { Val::One } else { Val::Zero };
    }
    let a = karnaugh.answers(&p).unwrap();
    assert_eq!(a[0], 1.0, "one group of ones (A·B)");
    // Counter: after 9 clocks the value is 9 mod (LIM+1); for LIM=5 that is 3.
    let counter = digital.iter().find(|e| matches!(e.kind, ExKind::Counter)).unwrap();
    let mut p = counter.project(0).unwrap();
    for c in p.circuit.comps.iter_mut().filter(|c| c.label == "LIM") {
        c.mem = vec![5];
    }
    assert_eq!(counter.answers(&p).unwrap()[0], 3.0);
    // And the grader accepts the exact integer, rejects a wrong one.
    assert_eq!(check("3", 3.0, 0.02), Some(true));
    assert_eq!(check("4", 3.0, 0.02), Some(false));
}

#[test]
fn ladder_and_grafcet_run_as_worked_by_hand() {
    use jerasim_engine::ladder::Sim;

    // Self-holding start: pressing «m» latches K1 (and the motor); it stays when «m» is
    // released and only drops when the stop «p» is pressed.
    let p = example("Arranque directo con enclavamiento");
    let l = &p.ladder;
    let mut s = Sim::new(l);
    s.set_input("m", true);
    s.scan(l, 0);
    assert!(s.value("K1") && s.value("M"), "arranca con m");
    s.set_input("m", false);
    s.scan(l, 0);
    assert!(s.value("K1"), "se mantiene sin m (enclavamiento)");
    s.set_input("p", true);
    s.scan(l, 0);
    assert!(!s.value("K1") && !s.value("M"), "para con p");

    // Star-delta: star while the timer runs, delta after 3 s.
    let p = example("Arranque estrella-triángulo");
    let l = &p.ladder;
    let mut s = Sim::new(l);
    s.set_input("m", true);
    s.scan(l, 0);
    assert!(s.value("Y") && !s.value("D"), "arranca en estrella");
    s.scan(l, 1000);
    assert!(s.value("Y") && !s.value("D"), "sigue en estrella antes de 3 s");
    s.scan(l, 2000);
    assert!(!s.value("Y") && s.value("D"), "pasa a triángulo a los 3 s");

    // Up counter: the lamp lights after five pieces and clears on reset.
    let p = example("Cinta con contador de piezas");
    let l = &p.ladder;
    let mut s = Sim::new(l);
    for _ in 0..5 {
        s.set_input("s", true);
        s.scan(l, 0);
        s.set_input("s", false);
        s.scan(l, 0);
    }
    assert_eq!(s.count("C1"), 5);
    assert!(s.value("L"), "lote completo a las 5 piezas");
    s.set_input("r", true);
    s.scan(l, 0);
    assert!(!s.value("L") && s.count("C1") == 0, "el reset borra la cuenta");

    // GRAFCET start/stop: «m» moves to the working step (motor on), «p» back to rest.
    let p = example("GRAFCET de marcha y paro");
    let l = &p.ladder;
    let mut s = Sim::new(l);
    assert!(s.active(0) && !s.active(1), "empieza en la etapa inicial");
    s.set_input("m", true);
    s.scan(l, 0);
    assert!(s.active(1) && !s.active(0) && s.value("M"), "franquea con m y acciona M");
    s.set_input("m", false);
    s.set_input("p", true);
    s.scan(l, 0);
    assert!(s.active(0) && !s.value("M"), "vuelve con p");

    // Timed GRAFCET: it returns on its own 3 s after the step becomes active.
    let p = example("GRAFCET temporizado");
    let l = &p.ladder;
    let mut s = Sim::new(l);
    s.set_input("m", true);
    s.scan(l, 0);
    assert!(s.active(1), "franquea con m");
    s.set_input("m", false);
    s.scan(l, 1000);
    assert!(s.active(1), "aún no, antes de 3 s");
    s.scan(l, 2000);
    s.scan(l, 0);
    assert!(s.active(0) && !s.value("M"), "vuelve solo a los 3 s");
}

#[test]
fn pic_assembles_and_runs() {
    use jerasim_engine::pic::{Cpu, Pic, assemble};

    // The default program counts on PORTB. It assembles cleanly and, after the four setup
    // instructions, each loop (incf + goto) adds one to the port latch.
    let prog = assemble(&Pic::default().source);
    assert!(prog.errors.is_empty(), "{:?}", prog.errors);
    let mut cpu = Cpu::new();
    for _ in 0..(4 + 2 * 7) {
        cpu.step(&prog);
    }
    assert!(cpu.is_output(1, 0), "TRISB puso PORTB como salida");
    assert_eq!(cpu.portb(), 7, "siete incrementos en PORTB");

    // addwf with a carry out of bit 7.
    let prog = assemble("movlw 0xF0\n movwf 0x20\n movlw 0x20\n addwf 0x20,W\n");
    assert!(prog.errors.is_empty(), "{:?}", prog.errors);
    let mut cpu = Cpu::new();
    for _ in 0..4 {
        cpu.step(&prog);
    }
    assert_eq!(cpu.w, 0x10);
    assert!(cpu.flag_c(), "0xF0 + 0x20 lleva acarreo");

    // btfss / btfsc skip the next instruction as the datasheet says.
    let prog = assemble("movlw 0\n movwf 0x20\n btfss 0x20,0\n movlw 0x11\n btfsc 0x20,0\n movlw 0x22\n");
    assert!(prog.errors.is_empty(), "{:?}", prog.errors);
    let mut cpu = Cpu::new();
    for _ in 0..8 {
        cpu.step(&prog);
    }
    assert_eq!(cpu.w, 0x11, "btfss no salta (bit 0), btfsc sí salta el movlw 0x22");
}

#[test]
fn every_pic_example_assembles() {
    use jerasim_engine::Tool;
    use jerasim_engine::pic::assemble;
    let picks: Vec<_> = examples().into_iter().map(|e| e.1).filter(|p| p.tool == Tool::Pic).collect();
    assert!(picks.len() >= 4, "deberia haber ejemplos de PIC");
    for p in picks {
        let prog = assemble(&p.pic.source);
        assert!(prog.errors.is_empty(), "{}: {:?}", p.name, prog.errors);
        assert!(prog.code.iter().any(|c| c.is_some()), "{}: sin instrucciones", p.name);
    }
}

#[test]
fn every_exercise_corrects_itself() {
    use jerasim_engine::exercise::EXERCISES;
    for ex in EXERCISES {
        for seed in 0..6u32 {
            let p = ex.project(seed).unwrap_or_else(|| panic!("{}: no se genera (semilla {seed})", ex.name));
            let a = ex.answers(&p).unwrap_or_else(|e| panic!("{}: no se corrige (semilla {seed}): {e}", ex.name));
            assert_eq!(a.len(), ex.questions.len(), "{}", ex.name);
            assert!(a.iter().all(|v| v.is_finite()), "{}: respuesta no finita {a:?}", ex.name);
        }
    }
}
