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
