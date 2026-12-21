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
    for name in ["(Mealy)", "(Moore)", "Contador"] {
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
        elems: vec![
            ("V1".into(), Elem::V { p: 1, n: 0, wave: Wave::Dc(5.0), ac: 0.0 }),
            ("R1".into(), Elem::R { a: 1, b: 2, r: 1e3 }),
            ("D1".into(), Elem::D { a: 2, k: 0, is: 1e-14, n: 1.0 }),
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
