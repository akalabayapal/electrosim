use std::rc::Rc;

use crate::graph;
// TODO: adjust these paths to your crate layout
use crate::graph::elements::*;
use crate::validation::component_validation::*;
use crate::validation::node_validation::*;
use crate::validation::op::op_special::validate_lv_loop_connection;
use crate::validation::op::op_special::validate_node_gnd_connection;
use crate::validation::op::*;
use crate::validation::validation_return::*;
use crate::core::spice::*;
use crate::core::spice::reader::*;



// ================= helpers =================

fn errors(issues: &[BaseReturnValidation]) -> usize {
    issues.iter().filter(|i| i.is_error).count()
}


// DUMMY
fn run_test(graph : &Graph) {

}

fn msg(issues: &[BaseReturnValidation]) -> String {
    issues.iter().filter_map(|i| i.error_msg.clone()).collect::<Vec<_>>().join(" | ")
}

/// add_* returns the concrete type (Rc<Resistor>, ...), but validate_basic_ele takes
/// &Rc<dyn Element>. A reference does not coerce, so convert the Rc first.
fn dynamic<E: Element + 'static>(e: &Rc<E>) -> Rc<dyn Element> {
    e.clone()
}

/// V1(n1->gnd)=3000, R1(n1->n2)=10, R2(n2->gnd)=10, ground set.
/// Two IDENTICAL resistors on purpose: this circuit caught a real naming bug.
fn series() -> (Graph, Rc<Node>, Rc<Node>, Rc<Node>) {
    let mut g = Graph::new("series".to_string());
    let (r1, _) = g.add_resistor(10.0);
    let (r2, _) = g.add_resistor(10.0);
    let (v1, _) = g.add_vsource(3000.0);
    let (n1, _) = g.add_node();
    let (n2, _) = g.add_node();
    let (gnd, _) = g.add_node();
    g.attach(&v1, vec![&n1, &gnd]).unwrap();
    g.attach(&r1, vec![&n1, &n2]).unwrap();
    g.attach(&r2, vec![&n2, &gnd]).unwrap();
    g.set_gnd_node(&gnd);
    (g, n1, n2, gnd)
}

/// V1(n1->gnd), R1(n1->n2), C1(n2->n3), R2(n3 -> gnd or n4)
fn with_cap(r2_to_gnd: bool) -> Graph {
    let mut g = Graph::new("cap".to_string());
    let (v1, _) = g.add_vsource(5.0);
    let (r1, _) = g.add_resistor(1000.0);
    let (c1, _) = g.add_capacitor(1e-6);
    let (r2, _) = g.add_resistor(1000.0);
    let (n1, _) = g.add_node();
    let (n2, _) = g.add_node();
    let (n3, _) = g.add_node();
    let (gnd, _) = g.add_node();
    g.attach(&v1, vec![&n1, &gnd]).unwrap();
    g.attach(&r1, vec![&n1, &n2]).unwrap();
    g.attach(&c1, vec![&n2, &n3]).unwrap();
    if r2_to_gnd {
        g.attach(&r2, vec![&n3, &gnd]).unwrap();
    } else {
        let (n4, _) = g.add_node();
        g.attach(&r2, vec![&n3, &n4]).unwrap();
    }
    g.set_gnd_node(&gnd);
    g
}

// ================= graph building =================

#[test]
fn identical_resistors_are_both_kept() {
    // regression: two 10-ohm resistors used to collide and R2 vanished
    let mut g = Graph::new("t".to_string());
    let (r1, _) = g.add_resistor(10.0);
    let (r2, _) = g.add_resistor(10.0);
    assert_eq!(g.elements.len(), 2);
    assert_ne!(r1.name(), r2.name());
    assert!(!Rc::ptr_eq(&r1, &r2));
}

#[test]
fn element_names_are_unique_across_types() {
    let mut g = Graph::new("t".to_string());
    let (a, _) = g.add_resistor(10.0);
    let (b, _) = g.add_capacitor(1e-6);
    let (c, _) = g.add_inductor(1e-3);
    let (d, _) = g.add_vsource(5.0);
    let names = [a.name().to_string(), b.name().to_string(), c.name().to_string(), d.name().to_string()];
    for i in 0..names.len() {
        for j in (i + 1)..names.len() {
            assert_ne!(names[i], names[j]);
        }
    }
    assert_eq!(g.elements.len(), 4);
}

#[test]
fn node_names_are_unique() {
    let mut g = Graph::new("t".to_string());
    let (a, _) = g.add_node();
    let (b, _) = g.add_node();
    let (c, _) = g.add_node();
    assert_ne!(a.name, b.name);
    assert_ne!(b.name, c.name);
    assert_ne!(a.name, c.name);
    assert_eq!(g.nodes.len(), 3);
}

// ================= attach (instant errors) =================

#[test]
fn attach_wrong_terminal_count_is_rejected() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(10.0);
    let (n1, _) = g.add_node();
    assert!(g.attach(&r, vec![&n1]).is_err());
}

#[test]
fn attach_three_terminals_to_resistor_is_rejected() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(10.0);
    let (a, _) = g.add_node();
    let (b, _) = g.add_node();
    let (c, _) = g.add_node();
    assert!(g.attach(&r, vec![&a, &b, &c]).is_err());
}

#[test]
fn attach_same_node_twice_is_rejected() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(10.0);
    let (n1, _) = g.add_node();
    assert!(g.attach(&r, vec![&n1, &n1]).is_err());
}

#[test]
fn attach_twice_is_rejected() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(10.0);
    let (a, _) = g.add_node();
    let (b, _) = g.add_node();
    g.attach(&r, vec![&a, &b]).unwrap();
    assert!(g.attach(&r, vec![&a, &b]).is_err());
}

#[test]
fn failed_attach_changes_nothing() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(10.0);
    let (n1, _) = g.add_node();
    let _ = g.attach(&r, vec![&n1, &n1]);
    assert!(r.core().nodes.borrow().is_empty());
    assert!(n1.elements.borrow().is_empty());
}

#[test]
fn attach_keeps_terminal_order() {
    let mut g = Graph::new("t".to_string());
    let (v, _) = g.add_vsource(5.0);
    let (n1, _) = g.add_node();
    let (gnd, _) = g.add_node();
    g.attach(&v, vec![&n1, &gnd]).unwrap();
    // compare names only; never print a Node with {:?} (it points back at its elements)
    assert_eq!(v.core().nodes.borrow()[0].name, n1.name);
    assert_eq!(v.core().nodes.borrow()[1].name, gnd.name);
}

#[test]
fn attach_registers_element_on_both_nodes() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(10.0);
    let (a, _) = g.add_node();
    let (b, _) = g.add_node();
    g.attach(&r, vec![&a, &b]).unwrap();
    assert_eq!(a.elements.borrow().len(), 1);
    assert_eq!(b.elements.borrow().len(), 1);
}

// ================= validation: ground =================

#[test]
fn missing_ground_is_an_error() {
    let mut g = Graph::new("t".to_string());
    let _ = g.add_node();
    assert!(validate_gnd_node(&g).is_error);
}

#[test]
fn ground_set_is_ok() {
    let (g, _, _, _) = series();
    assert!(!validate_gnd_node(&g).is_error);
}

// ================= validation: elements =================

#[test]
fn valid_series_elements_have_no_issues() {
    let (g, _, _, _) = series();
    for e in g.elements.iter() {
        if e.kind() == ElementType::Resistor {
            assert!(validate_basic_ele(e).is_empty(), "{}", msg(&validate_basic_ele(e)));
        }
    }
}

#[test]
fn zero_resistance_is_an_error() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(0.0);
    let (a, _) = g.add_node();
    let (b, _) = g.add_node();
    g.attach(&r, vec![&a, &b]).unwrap();
    assert!(errors(&validate_basic_ele(&dynamic(&r))) >= 1);
}

#[test]
fn negative_value_is_an_error() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(-5.0);
    let (a, _) = g.add_node();
    let (b, _) = g.add_node();
    g.attach(&r, vec![&a, &b]).unwrap();
    assert!(errors(&validate_basic_ele(&dynamic(&r))) >= 1);
}

#[test]
fn nan_value_is_an_error() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(f64::NAN);
    let (a, _) = g.add_node();
    let (b, _) = g.add_node();
    g.attach(&r, vec![&a, &b]).unwrap();
    assert!(errors(&validate_basic_ele(&dynamic(&r))) >= 1);
}

#[test]
fn unattached_element_is_an_error() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(10.0);
    assert!(errors(&validate_basic_ele(&dynamic(&r))) >= 1);
    assert_eq!(validate_node_existance_and_unused_elements(&g).len(), 1); // Meged to same function to efficiency
}

// ================= validation: nodes =================

#[test]
fn node_from_another_graph_is_detected() {
    let mut g1 = Graph::new("g1".to_string());
    let mut g2 = Graph::new("g2".to_string());
    let (a, _) = g1.add_node();
    let (foreign, _) = g2.add_node(); // same name as `a`, different graph
    let (r, _) = g1.add_resistor(10.0);
    g1.attach(&r, vec![&a, &foreign]).unwrap();
    assert_eq!(validate_node_existance_and_unused_elements(&g1).len(), 1);
}

#[test]
fn own_nodes_pass_existence_check() {
    let (g, _, _, _) = series();
    assert!(validate_node_existance_and_unused_elements(&g).is_empty());
}

#[test]
fn lonely_node_is_a_warning_not_an_error() {
    let (mut g, _, _, _) = series();
    let _ = g.add_node(); // nothing attached
    let issues = get_dangling_nodes(&g);
    assert_eq!(issues.len(), 1);
    assert_eq!(errors(&issues), 0);
}

#[test]
fn series_circuit_has_no_dangling_nodes() {
    let (g, _, _, _) = series();
    assert!(get_dangling_nodes(&g).is_empty());
}

// ================= validation: DC path to ground =================

#[test]
fn nodes_behind_capacitor_are_floating() {
    let g = with_cap(false);
    let issues = validate_node_gnd_connection(&g);
    assert!(errors(&issues) >= 1);
    assert!(msg(&issues).contains("no DC path"), "message was: {}", msg(&issues));
    assert!(msg(&issues).to_lowercase().contains("capacitor"), "message was: {}", msg(&issues));
}

#[test]
fn capacitor_with_dc_path_is_ok() {
    assert!(validate_node_gnd_connection(&with_cap(true)).is_empty());
}

#[test]
fn series_circuit_reaches_ground() {
    let (g, _, _, _) = series();
    assert!(validate_node_gnd_connection(&g).is_empty());
}

// ================= validation: V / L loops =================

#[test]
fn source_and_resistor_in_parallel_is_not_a_loop() {
    let mut g = Graph::new("t".to_string());
    let (v, _) = g.add_vsource(5.0);
    let (r, _) = g.add_resistor(100.0);
    let (n1, _) = g.add_node();
    let (gnd, _) = g.add_node();
    g.attach(&v, vec![&n1, &gnd]).unwrap();
    g.attach(&r, vec![&n1, &gnd]).unwrap();
    assert!(validate_lv_loop_connection(&g).is_empty());
}

#[test]
fn parallel_sources_are_a_loop() {
    let mut g = Graph::new("t".to_string());
    let (v1, _) = g.add_vsource(5.0);
    let (v2, _) = g.add_vsource(3.0);
    let (n1, _) = g.add_node();
    let (gnd, _) = g.add_node();
    g.attach(&v1, vec![&n1, &gnd]).unwrap();
    g.attach(&v2, vec![&n1, &gnd]).unwrap();
    assert_eq!(validate_lv_loop_connection(&g).len(), 1);
}

#[test]
fn inductor_across_source_is_a_loop() {
    let mut g = Graph::new("t".to_string());
    let (v, _) = g.add_vsource(5.0);
    let (l, _) = g.add_inductor(1e-3);
    let (n1, _) = g.add_node();
    let (gnd, _) = g.add_node();
    g.attach(&v, vec![&n1, &gnd]).unwrap();
    g.attach(&l, vec![&n1, &gnd]).unwrap();
    assert_eq!(validate_lv_loop_connection(&g).len(), 1);
}

#[test]
fn triangle_of_sources_without_ground_is_a_loop() {
    let mut g = Graph::new("t".to_string());
    let (v1, _) = g.add_vsource(1.0);
    let (v2, _) = g.add_vsource(1.0);
    let (v3, _) = g.add_vsource(1.0);
    let (n1, _) = g.add_node();
    let (n2, _) = g.add_node();
    let (n3, _) = g.add_node();
    g.attach(&v1, vec![&n1, &n2]).unwrap();
    g.attach(&v2, vec![&n2, &n3]).unwrap();
    g.attach(&v3, vec![&n3, &n1]).unwrap();
    assert_eq!(validate_lv_loop_connection(&g).len(), 1);
}

#[test]
fn inductor_in_series_is_not_a_loop() {
    let mut g = Graph::new("t".to_string());
    let (v, _) = g.add_vsource(5.0);
    let (l, _) = g.add_inductor(1e-3);
    let (r, _) = g.add_resistor(100.0);
    let (n1, _) = g.add_node();
    let (n2, _) = g.add_node();
    let (gnd, _) = g.add_node();
    g.attach(&v, vec![&n1, &gnd]).unwrap();
    g.attach(&l, vec![&n1, &n2]).unwrap();
    g.attach(&r, vec![&n2, &gnd]).unwrap();
    assert!(validate_lv_loop_connection(&g).is_empty());
}

#[test]
fn long_forcer_chain_without_loop_is_ok() {
    let mut g = Graph::new("t".to_string());
    let (v1, _) = g.add_vsource(1.0);
    let (l1, _) = g.add_inductor(1e-3);
    let (v2, _) = g.add_vsource(1.0);
    let (l2, _) = g.add_inductor(1e-3);
    let (n1, _) = g.add_node();
    let (n2, _) = g.add_node();
    let (n3, _) = g.add_node();
    let (n4, _) = g.add_node();
    let (gnd, _) = g.add_node();
    g.attach(&v1, vec![&n1, &n2]).unwrap();
    g.attach(&l1, vec![&n2, &n3]).unwrap();
    g.attach(&v2, vec![&n3, &n4]).unwrap();
    g.attach(&l2, vec![&n4, &gnd]).unwrap();
    assert!(validate_lv_loop_connection(&g).is_empty());
}

#[test]
fn unattached_inductor_does_not_panic() {
    let mut g = Graph::new("t".to_string());
    let _ = g.add_inductor(1e-3);
    let _ = g.add_node();
    assert!(validate_lv_loop_connection(&g).is_empty());
}

#[test]
fn two_separate_loops_give_two_issues() {
    let mut g = Graph::new("t".to_string());
    let (v1, _) = g.add_vsource(5.0);
    let (v2, _) = g.add_vsource(5.0);
    let (v3, _) = g.add_vsource(5.0);
    let (v4, _) = g.add_vsource(5.0);
    let (a, _) = g.add_node();
    let (b, _) = g.add_node();
    let (gnd, _) = g.add_node();
    g.attach(&v1, vec![&a, &gnd]).unwrap();
    g.attach(&v2, vec![&a, &gnd]).unwrap();
    g.attach(&v3, vec![&b, &gnd]).unwrap();
    g.attach(&v4, vec![&b, &gnd]).unwrap();
    assert_eq!(validate_lv_loop_connection(&g).len(), 2);
}

// ================= whole validation entry point =================

#[test]
fn valid_circuit_passes_run_validation() {
    let (g, _, _, _) = series();
    assert!(run_validation_op(&g).is_ok());
}

#[test]
fn floating_circuit_fails_run_validation() {
    assert!(run_validation_op(&with_cap(false)).is_err());
}

#[test]
fn no_ground_fails_run_validation() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(10.0);
    let (a, _) = g.add_node();
    let (b, _) = g.add_node();
    g.attach(&r, vec![&a, &b]).unwrap();
    assert!(run_validation_op(&g).is_err());
}

#[test]
fn several_problems_are_reported_together() {
    // zero resistor AND a floating section: both must show up in one run
    let mut g = with_cap(false);
    let (bad, _) = g.add_resistor(0.0);
    let (x, _) = g.add_node();
    let (y, _) = g.add_node();
    g.attach(&bad, vec![&x, &y]).unwrap();
    match run_validation_op(&g) {
        Err(issues) => assert!(issues.len() >= 2, "got: {}", msg(&issues)),
        Ok(_) => panic!("expected validation to fail"),
    }
}

// ================= SimError =================

#[test]
fn every_sim_error_prints_something() {
    let all = vec![
        SimError::ValidationError(vec![]),
        SimError::SpiceExecutionError("boom".to_string()),
        SimError::ParseError("bad file".to_string()),
        SimError::OpParseError("bad op".to_string()),
    ];
    for e in all {
        assert!(!format!("{}", e).is_empty());
    }
}

#[test]
fn sim_error_message_carries_its_text() {
    let s = format!("{}", SimError::SpiceExecutionError("exit code 3".to_string()));
    assert!(s.contains("exit code 3"), "got: {}", s);
}

// ================= OpResult (no ngspice needed) =================

const SERIES_RAW: &str = "Title: series
Plotname: Operating Point
Flags: real
No. Variables: 5
No. Points: 1
Variables:
\t0\tv(n1)\tvoltage
\t1\tv(n2)\tvoltage
\t2\ti(@r1[i])\tcurrent
\t3\ti(@r2[i])\tcurrent
\t4\ti(v1)\tcurrent
Values:
 0\t3.0e+03
\t1.5e+03
\t1.5e+02
\t1.5e+02
\t-1.5e+02
";

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn op_result_reads_node_voltages() {
    let (g, _, _, _) = series();
    let raw = parse_raw_real(SERIES_RAW).unwrap();
    let op = OpResult::from_raw(raw, &g, "test".to_string()).unwrap();
    assert!(close(op.get_node_voltage(&"N1".to_string()).unwrap(), 3000.0));
    assert!(close(op.get_node_voltage(&"N2".to_string()).unwrap(), 1500.0));
}

#[test]
fn op_result_unknown_node_is_an_error() {
    let (g, _, _, _) = series();
    let raw = parse_raw_real(SERIES_RAW).unwrap();
    let op = OpResult::from_raw(raw, &g, "test".to_string()).unwrap();
    assert!(op.get_node_voltage(&"N99".to_string()).is_err());
}

#[test]
fn op_result_rejects_a_sweep_file() {
    let (g, _, _, _) = series();
    let sweep = SERIES_RAW
        .replace("No. Points: 1", "No. Points: 2")
        .replace(" 0\t3.0e+03", " 0\t3.0e+03\n\t1.0\n\t1.0\n\t1.0\n\t1.0\n 1\t1.0");
    // the parser may reject it first or from_raw may: either way it must not give Ok
    let result = parse_raw_real(&sweep).and_then(|raw| {
        OpResult::from_raw(raw, &g, "t".to_string()).map_err(|e| format!("{}", e))
    });
    assert!(result.is_err());
}

// ================= end to end (needs ngspice; run with `cargo test -- --ignored`) =================

// TODO: set your real ngspice path
const NGSPICE: &str = "Spice64/bin/ngspice_con.exe";
const TEMP: &str = "temp";

#[test]
fn e2e_series_circuit_matches_hand_math() {
    let (g, _, _, _) = series();
    let spice = Spice::new( &NGSPICE.to_string(), &TEMP.to_string());
    let out = spice.simulate(&g, SpiceCompilationMode::OP, 5000, false).unwrap();
    assert!(out.warnings.is_empty());

    match out.result {
        SimOut::Op(op) => {

            assert!(close(op.get_node_voltage(&"N1".to_string()).unwrap(), 3000.0));
            assert!(close(op.get_node_voltage(&"N2".to_string()).unwrap(), 1500.0));
        }
        _=>{}
    }
   
}

#[test]
fn e2e_floating_circuit_is_refused_before_ngspice() {
    let g = with_cap(false);
    let spice = Spice::new( &NGSPICE.to_string(), &TEMP.to_string());
    match spice.simulate(&g, SpiceCompilationMode::OP, 5000, true) {
        Err(SimError::ValidationError(issues)) => assert!(errors(&issues) >= 1),
        other => panic!("expected ValidationError, got {}", if other.is_ok() { "Ok" } else { "another error" }),
    }
}

#[test]
fn e2e_wrong_exe_gives_execution_error() {
    let (g, _, _, _) = series();
    let spice = Spice::new(&"not_a_real_ngspice".to_string(), &TEMP.to_string());
    assert!(matches!(
        spice.simulate(&g, SpiceCompilationMode::OP, 5000, false),
        Err(SimError::SpiceExecutionError(_))
    ));
}

#[test]
fn e2e_tiny_timeout_gives_execution_error() {
    let (g, _, _, _) = series();
    let spice = Spice::new( &NGSPICE.to_string(), &TEMP.to_string());
    // 1 ms is shorter than ngspice needs to start, so this should be killed
    assert!(matches!(
        spice.simulate(&g, SpiceCompilationMode::OP, 1, false),
        Err(SimError::SpiceExecutionError(_))
    ));
}

#[test]
fn elements_keep_insertion_order() {
    let mut g = Graph::new("t".to_string());
    let (a, _) = g.add_resistor(30.0);
    let (b, _) = g.add_resistor(10.0);
    let (c, _) = g.add_resistor(20.0);
    let names: Vec<String> = g.elements.iter().map(|e| e.name().to_string()).collect();
    assert_eq!(names, vec![a.name().to_string(), b.name().to_string(), c.name().to_string()]);
}

#[test]
fn identical_resistors_on_one_node_are_both_counted() {
    let mut g = Graph::new("t".to_string());
    let (r1, _) = g.add_resistor(10.0);
    let (r2, _) = g.add_resistor(10.0);
    let (a, _) = g.add_node();
    let (b, _) = g.add_node();
    g.attach(&r1, vec![&a, &b]).unwrap();
    g.attach(&r2, vec![&a, &b]).unwrap();
    assert_eq!(a.elements.borrow().len(), 2);   // would be 1 if node.elements were still a set
}


// ==================================================
// TEST 1: VOLTAGE SOURCE + INDUCTOR LOOP
// ==================================================

fn test_inductor_source_loop() {
    println!("\n========== TEST 1: INDUCTOR SOURCE LOOP ==========");

    let mut graph = Graph::new("inductor_source_loop".to_string());

    let (v1, _) = graph.add_vsource(12.0);
    let (l1, _) = graph.add_inductor(100e-3);
    let (r1, _) = graph.add_resistor(100.0);

    let (gnd, _) = graph.add_node();
    let (n1, _) = graph.add_node();
    let (n2, _) = graph.add_node();

    graph.attach(&v1, vec![&n1, &gnd]).unwrap();

    // Ideal inductor creates a zero-volt DC connection.
    graph.attach(&l1, vec![&n1, &n2]).unwrap();

    graph.attach(&r1, vec![&n2, &gnd]).unwrap();

    graph.set_gnd_node(&gnd);

    run_test(&graph);
}


// ==================================================
// TEST 2: EXTREME RESISTANCE RATIO
// ==================================================

fn test_ill_conditioned_network() {
    println!("\n========== TEST 2: EXTREME RESISTANCE ==========");

    let mut graph = Graph::new("extreme_resistance".to_string());

    let (v1, _) = graph.add_vsource(12.0);

    let (r1, _) = graph.add_resistor(1e-12);
    let (r2, _) = graph.add_resistor(1e12);
    let (r3, _) = graph.add_resistor(1e-6);
    let (r4, _) = graph.add_resistor(1e9);

    let (gnd, _) = graph.add_node();
    let (n1, _) = graph.add_node();
    let (n2, _) = graph.add_node();
    let (n3, _) = graph.add_node();

    graph.attach(&v1, vec![&n1, &gnd]).unwrap();

    graph.attach(&r1, vec![&n1, &n2]).unwrap();
    graph.attach(&r2, vec![&n2, &gnd]).unwrap();

    graph.attach(&r3, vec![&n2, &n3]).unwrap();
    graph.attach(&r4, vec![&n3, &gnd]).unwrap();

    graph.set_gnd_node(&gnd);

    run_test(&graph);
}


// ==================================================
// TEST 3: FLOATING COMMON-MODE NETWORK
// ==================================================

fn test_floating_common_mode() {
    println!("\n========== TEST 3: FLOATING COMMON MODE ==========");

    let mut graph = Graph::new("floating_common_mode".to_string());

    let (v1, _) = graph.add_vsource(5.0);
    let (r1, _) = graph.add_resistor(1000.0);
    let (r2, _) = graph.add_resistor(2000.0);

    let (gnd, _) = graph.add_node();
    let (n1, _) = graph.add_node();
    let (n2, _) = graph.add_node();
    let (n3, _) = graph.add_node();

    graph.attach(&v1, vec![&n1, &n2]).unwrap();
    graph.attach(&r1, vec![&n2, &n3]).unwrap();
    graph.attach(&r2, vec![&n3, &n1]).unwrap();

    // Ground exists, but this entire network is disconnected from it.
    graph.set_gnd_node(&gnd);

    run_test(&graph);
}


// ==================================================
// TEST 4: SHORTED VOLTAGE SOURCE
// ==================================================

fn test_shorted_voltage_source() {
    println!("\n========== TEST 4: SHORTED SOURCE ==========");

    let mut graph = Graph::new("shorted_source".to_string());

    let (v1, _) = graph.add_vsource(12.0);
    let (r1, _) = graph.add_resistor(100.0);

    let (gnd, _) = graph.add_node();
    let (n1, _) = graph.add_node();

    graph.attach(&v1, vec![&n1, &gnd]).unwrap();
    graph.attach(&r1, vec![&n1, &gnd]).unwrap();

    // The source and resistor are parallel, not a short.
    // This is a valid circuit. It is a control case.

    graph.set_gnd_node(&gnd);

    run_test(&graph);
}


// ==================================================
// TEST 5: DC VALID, AC CAPACITIVE BRANCH
// ==================================================

fn test_dc_valid_ac_branch() {
    println!("\n========== TEST 5: DC/AC BRANCH ==========");

    let mut graph = Graph::new("dc_valid_ac_branch".to_string());

    let (v1, _) = graph.add_vsource(12.0);
    let (r1, _) = graph.add_resistor(1000.0);
    let (r2, _) = graph.add_resistor(1000.0);

    let (c1, _) = graph.add_capacitor(100e-6);
    let (c2, _) = graph.add_capacitor(220e-6);

    let (gnd, _) = graph.add_node();
    let (n1, _) = graph.add_node();
    let (n2, _) = graph.add_node();
    let (n3, _) = graph.add_node();
    let (n4, _) = graph.add_node();

    graph.attach(&v1, vec![&n1, &gnd]).unwrap();

    graph.attach(&r1, vec![&n1, &n2]).unwrap();
    graph.attach(&r2, vec![&n2, &gnd]).unwrap();

    // Capacitive branch is connected to the DC network.
    graph.attach(&c1, vec![&n2, &n3]).unwrap();
    graph.attach(&c2, vec![&n3, &n4]).unwrap();

    graph.set_gnd_node(&gnd);

    run_test(&graph);
}


// ==================================================
// TEST 6: MULTIPLE VOLTAGE SOURCE LOOPS
// ==================================================

fn test_multiple_source_loops() {
    println!("\n========== TEST 6: MULTIPLE SOURCE LOOPS ==========");

    let mut graph = Graph::new("multiple_source_loops".to_string());

    let (v1, _) = graph.add_vsource(12.0);
    let (v2, _) = graph.add_vsource(5.0);
    let (v3, _) = graph.add_vsource(3.0);

    let (r1, _) = graph.add_resistor(100.0);

    let (gnd, _) = graph.add_node();
    let (n1, _) = graph.add_node();
    let (n2, _) = graph.add_node();

    graph.attach(&v1, vec![&n1, &gnd]).unwrap();
    graph.attach(&v2, vec![&n1, &gnd]).unwrap();
    graph.attach(&v3, vec![&n1, &gnd]).unwrap();

    graph.attach(&r1, vec![&n2, &gnd]).unwrap();

    graph.set_gnd_node(&gnd);

    run_test(&graph);
}
