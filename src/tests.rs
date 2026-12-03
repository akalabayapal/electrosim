use std::rc::Rc;

use crate::core::modes::helpers::SimError;
use crate::core::modes::op_mode::OpResult;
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
    assert!(run_validation_dc(&g,false).is_ok());
}

#[test]
fn floating_circuit_fails_run_validation() {
    assert!(run_validation_dc(&with_cap(false),false).is_err());
}

#[test]
fn no_ground_fails_run_validation() {
    let mut g = Graph::new("t".to_string());
    let (r, _) = g.add_resistor(10.0);
    let (a, _) = g.add_node();
    let (b, _) = g.add_node();
    g.attach(&r, vec![&a, &b]).unwrap();
    assert!(run_validation_dc(&g,false).is_err());
}

#[test]
fn several_problems_are_reported_together() {
    // zero resistor AND a floating section: both must show up in one run
    let mut g = with_cap(false);
    let (bad, _) = g.add_resistor(0.0);
    let (x, _) = g.add_node();
    let (y, _) = g.add_node();
    g.attach(&bad, vec![&x, &y]).unwrap();
    match run_validation_dc(&g,false) {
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
        SimError::RuntimeParseError("bad op".to_string()),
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

// Tests for the DC sweep.
//
//   register_*  : registration rules and refusal paths. No ngspice needed, run fast.
//   e2e_*       : full pipeline through ngspice, every value checked against hand math.
//
// Run subsets with:
//   cargo test register_      (fast, no ngspice)
//   cargo test e2e_           (needs ngspice; add `-- --test-threads=1` if launches collide)
//
// Add to the crate with:  #[cfg(test)] mod tests_dc_sweep;
//
// Conventions used (taken from your API):
//   - terminal numbers and step numbers are both 1-based in the getters
//   - a terminal current is the current flowing INTO the element at that terminal
//   - a source that delivers power therefore reads negative at terminal 1

// TODO: adjust these paths to your crate layout
use crate::core::modes::dc_sweep_mode::DCSweepResult;
use crate::core::modes::helpers::*; // SimError, QueryError, ...
use crate::core::spice::*; // Spice, SpiceCompilationMode, SimOut
use crate::graph::elements::*; // Graph, Node



// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------


fn assert_close(label: &str, got: f64, expected: f64) {
    assert!(
        close(got, expected),
        "{}: got {:e}, expected {:e}",
        label,
        got,
        expected
    );
}

fn spice() -> Spice {
    Spice::new(&NGSPICE.to_string(), &TEMP.to_string())
}

/// Simulate in DC sweep mode and hand back the sweep result. Panics with ngspice's
/// message if the simulation fails, so a failing test shows why.
fn run_dc(g: &Graph) -> DCSweepResult {
    let out = spice()
        .simulate(g, SpiceCompilationMode::DCSweep, 5000, false)
        .unwrap_or_else(|e| panic!("DC simulation failed: {}", e));
    match out.result {
        SimOut::DcSweep(r) => r,
        _ => panic!("expected a DC sweep result"),
    }
}

/// graph with ground and one other node, no elements yet
fn base() -> (Graph, Rc<Node>, Rc<Node>) {
    let mut g = Graph::new("registration".to_string());
    let (gnd, _) = g.add_node();
    let (n1, _) = g.add_node();
    g.set_gnd_node(&gnd);
    (g, gnd, n1)
}

// ---------------------------------------------------------------------------
// circuit 1: divider.   V (5 V) n_in->gnd,  R1 (1k) n_in->n_mid,  R2 (1k) n_mid->gnd
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Target {
    Vin, // sweep the source
    R1,  // sweep the top resistor
}

struct Div {
    g: Graph,
    gnd: String,
    mid: String,
    r1: String,
    r2: String,
    src: String,
}

fn divider(target: Target, start: f64, stop: f64, step: f64) -> Div {
    let mut g = Graph::new("divider sweep".to_string());

    let (gnd, gnd_name) = g.add_node();
    let (n_in, _) = g.add_node();
    let (n_mid, mid) = g.add_node();

    let (src, src_name) = g.add_vsource(5.0);
    let (r1, r1_name) = g.add_resistor(1000.0);
    let (r2, r2_name) = g.add_resistor(1000.0);

    g.attach(&src, vec![&n_in, &gnd]).unwrap();
    g.attach(&r1, vec![&n_in, &n_mid]).unwrap();
    g.attach(&r2, vec![&n_mid, &gnd]).unwrap();
    g.set_gnd_node(&gnd);

    match target {
        Target::Vin => g.register_dc_sweep(src, start, stop, step).unwrap(),
        Target::R1 => g.register_dc_sweep(r1, start, stop, step).unwrap(),
    };

    Div {
        g,
        gnd: gnd_name,
        mid,
        r1: r1_name,
        r2: r2_name,
        src: src_name,
    }
}

/// Runs the divider sweep and checks everything at every step against hand math.
fn check_divider(target: Target, start: f64, stop: f64, step: f64) {
    let c = divider(target, start, stop, step);
    let r = run_dc(&c.g);
    let axis = r.get_sweep_axis();

    // axis = start, start+step, ... computed here, independent of ngspice
    let n = ((stop - start) / step + 1e-9).floor() as usize + 1;
    assert_eq!(axis.len(), n, "number of sweep points");
    for (i, x) in axis.iter().enumerate() {
        assert_close(&format!("axis[{}]", i), *x, start + step * i as f64);
    }

    for k in 1..=n {
        let x = axis[k - 1];
        let (vin, r1v) = match target {
            Target::Vin => (x, 1000.0),
            Target::R1 => (5.0, x),
        };
        let i = vin / (r1v + 1000.0); // series current
        let v_mid = i * 1000.0;

        let v = |name: &String| r.get_node_voltage(name, k).unwrap();
        let cur = |name: &String, t: usize| r.get_terminal_current(name, t, k).unwrap();
        let at = |what: &str| format!("{} at step {} (x = {})", what, k, x);

        assert_close(&at("V(mid)"), v(&c.mid), v_mid);
        assert_close(&at("V(gnd)"), v(&c.gnd), 0.0);

        assert_close(&at("R1 t1"), cur(&c.r1, 1), i);
        assert_close(&at("R1 t2"), cur(&c.r1, 2), -i);
        assert_close(&at("R2 t1"), cur(&c.r2, 1), i);
        assert_close(&at("R2 t2"), cur(&c.r2, 2), -i);
        assert_close(&at("V  t1"), cur(&c.src, 1), -i); // delivering power: negative
        assert_close(&at("V  t2"), cur(&c.src, 2), i);

        // KCL at every node
        assert_close(&at("KCL n_in"), cur(&c.src, 1) + cur(&c.r1, 1), 0.0);
        assert_close(&at("KCL n_mid"), cur(&c.r1, 2) + cur(&c.r2, 1), 0.0);
        assert_close(&at("KCL gnd"), cur(&c.src, 2) + cur(&c.r2, 2), 0.0);
    }
}

// ===========================================================================
// registration rules (no ngspice)
// ===========================================================================

#[test]
fn register_resistor_from_zero_is_rejected() {
    // the failure that started this: a 0 ohm first point
    let (mut g, gnd, n1) = base();
    let (r, _) = g.add_resistor(1000.0);
    g.attach(&r, vec![&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(r, 0.0, 5000.0, 1000.0).is_err());
}

#[test]
fn register_resistor_negative_start_is_rejected() {
    let (mut g, gnd, n1) = base();
    let (r, _) = g.add_resistor(1000.0);
    g.attach(&r, vec![&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(r, -1000.0, 5000.0, 1000.0).is_err());
}

#[test]
fn register_resistor_sweep_passing_through_zero_is_rejected() {
    // 2000, 1000, 0, -1000, -2000: start and stop are bad, but so is a value in the middle
    let (mut g, gnd, n1) = base();
    let (r, _) = g.add_resistor(1000.0);
    g.attach(&r, vec![&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(r, 2000.0, -2000.0, -1000.0).is_err());
}

#[test]
fn register_non_finite_values_are_rejected() {
    let bad = [
        (f64::NAN, 5.0, 1.0),
        (0.0, f64::NAN, 1.0),
        (0.0, 5.0, f64::NAN),
        (f64::INFINITY, 5.0, 1.0),
        (0.0, f64::INFINITY, 1.0),
        (0.0, 5.0, f64::INFINITY),
        (f64::NEG_INFINITY, 5.0, 1.0),
    ];
    for (start, stop, step) in bad {
        let (mut g, gnd, n1) = base();
        let (v, _) = g.add_vsource(1.0);
        g.attach(&v, vec![&n1, &gnd]).unwrap();
        assert!(
            g.register_dc_sweep(v, start, stop, step).is_err(),
            "accepted ({}, {}, {})",
            start,
            stop,
            step
        );
    }
}

#[test]
fn register_zero_or_wrong_direction_step_is_rejected() {
    let bad = [(0.0, 5.0, 0.0), (0.0, 5.0, -1.0), (5.0, 0.0, 1.0)];
    for (start, stop, step) in bad {
        let (mut g, gnd, n1) = base();
        let (v, _) = g.add_vsource(1.0);
        g.attach(&v, vec![&n1, &gnd]).unwrap();
        assert!(
            g.register_dc_sweep(v, start, stop, step).is_err(),
            "accepted ({}, {}, {})",
            start,
            stop,
            step
        );
    }
}

#[test]
fn register_capacitor_is_rejected() {
    // a capacitor value cannot change a DC result
    let (mut g, gnd, n1) = base();
    let (c, _) = g.add_capacitor(1e-6);
    g.attach(&c, vec![&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(c, 1e-6, 5e-6, 1e-6).is_err());
}

#[test]
fn register_inductor_is_rejected() {
    let (mut g, gnd, n1) = base();
    let (l, _) = g.add_inductor(1e-3);
    g.attach(&l, vec![&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(l, 1e-3, 5e-3, 1e-3).is_err());
}

#[test]
fn register_valid_resistor_sweep_is_accepted() {
    let (mut g, gnd, n1) = base();
    let (r, _) = g.add_resistor(1000.0);
    g.attach(&r, vec![&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(r, 1000.0, 5000.0, 1000.0).is_ok());
}

#[test]
fn register_negative_voltages_are_legal_for_a_voltage_source() {
    let (mut g, gnd, n1) = base();
    let (v, _) = g.add_vsource(1.0);
    g.attach(&v, vec![&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(v, -5.0, 5.0, 1.0).is_ok());
}

#[test]
fn register_current_source_including_zero_is_accepted() {
    let (mut g, gnd, n1) = base();
    let (i, _) = g.add_isource(0.0);
    g.attach(&i, vec![&gnd, &n1]).unwrap();
    assert!(g.register_dc_sweep(i, 0.0, 100.0, 10.0).is_ok());
}

#[test]
fn register_descending_sweep_is_accepted() {
    let (mut g, gnd, n1) = base();
    let (v, _) = g.add_vsource(1.0);
    g.attach(&v, vec![&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(v, 5.0, 0.0, -1.0).is_ok());
}

#[test]
fn register_second_registration_is_rejected() {
    let (mut g, gnd, n1) = base();
    let (r, _) = g.add_resistor(1000.0);
    g.attach(&r, vec![&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(r.clone(), 1000.0, 5000.0, 1000.0).is_ok());
    assert!(g.register_dc_sweep(r, 1000.0, 5000.0, 1000.0).is_err());
}

#[test]
fn register_rejected_attempt_does_not_use_up_the_slot() {
    let (mut g, gnd, n1) = base();
    let (r, _) = g.add_resistor(1000.0);
    g.attach(&r, vec![&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(r.clone(), 0.0, 5000.0, 1000.0).is_err()); // 0 ohm
    assert!(g.register_dc_sweep(r, 1000.0, 5000.0, 1000.0).is_ok()); // still allowed
}

#[test]
fn register_dc_mode_without_a_sweep_is_refused_before_ngspice() {
    // a perfectly valid divider, but no sweep registered
    let mut g = Graph::new("no sweep".to_string());
    let (gnd, _) = g.add_node();
    let (n_in, _) = g.add_node();
    let (n_mid, _) = g.add_node();
    let (src, _) = g.add_vsource(5.0);
    let (r1, _) = g.add_resistor(1000.0);
    let (r2, _) = g.add_resistor(1000.0);
    g.attach(&src, vec![&n_in, &gnd]).unwrap();
    g.attach(&r1, vec![&n_in, &n_mid]).unwrap();
    g.attach(&r2, vec![&n_mid, &gnd]).unwrap();
    g.set_gnd_node(&gnd);

    // a bogus exe path: if validation did not stop us first, this would be a launch error
    let sp = Spice::new(&"definitely_not_ngspice".to_string(), &TEMP.to_string());
    let res = sp.simulate(&g, SpiceCompilationMode::DCSweep, 5000, false);

    match res {
        Err(SimError::ValidationError(issues)) => {
            let text = issues
                .iter()
                .filter_map(|i| i.error_msg.clone())
                .collect::<Vec<_>>()
                .join(" | ")
                .to_lowercase();
            // adjust the word if your message is worded differently
            assert!(text.contains("sweep"), "message was: {}", text);
        }
        Err(_) => panic!("expected a ValidationError, got a different SimError"),
        Ok(_) => panic!("expected the simulation to be refused"),
    }
}

// ===========================================================================
// end to end: sweep a source
// ===========================================================================

#[test]
fn e2e_vin_sweep_ascending() {
    check_divider(Target::Vin, 0.0, 5.0, 1.0); // V(mid) = 0, 0.5, 1, 1.5, 2, 2.5
}

#[test]
fn e2e_vin_sweep_descending() {
    check_divider(Target::Vin, 5.0, 0.0, -1.0); // V(mid) = 2.5, 2, 1.5, 1, 0.5, 0
}

#[test]
fn e2e_vin_sweep_through_negative_voltages() {
    check_divider(Target::Vin, -5.0, 5.0, 1.0); // checks signs of every current
}

#[test]
fn e2e_vin_sweep_fractional_step_has_eleven_points() {
    // 0 to 1 in steps of 0.1: floating point stepping is the classic way to lose a point
    check_divider(Target::Vin, 0.0, 1.0, 0.1);
}

// ===========================================================================
// end to end: sweep a resistor
// ===========================================================================

#[test]
fn e2e_r1_sweep_ascending() {
    // V(mid) = 2.5, 1.667, 1.25, 1.0, 0.833
    check_divider(Target::R1, 1000.0, 5000.0, 1000.0);
}

#[test]
fn e2e_r1_sweep_descending() {
    check_divider(Target::R1, 5000.0, 1000.0, -1000.0);
}

// ===========================================================================
// end to end: sweep a current source
// ===========================================================================

struct ICase {
    g: Graph,
    node: String,
    r: String,
    src: String,
}

/// I1 (swept) pushes current into n1, R (10 ohm) n1->gnd.
/// V(n1) = 10 * x, I(R) into t1 = x
fn current_into_resistor(start: f64, stop: f64, step: f64) -> ICase {
    let mut g = Graph::new("current sweep".to_string());
    let (gnd, _) = g.add_node();
    let (n1, node) = g.add_node();
    let (r, r_name) = g.add_resistor(10.0);
    let (i1, src_name) = g.add_isource(0.0); // creation value 0: the result must NOT report this

    g.attach(&r, vec![&n1, &gnd]).unwrap();
    g.attach(&i1, vec![&gnd, &n1]).unwrap(); // current flows gnd -> source -> n1
    g.set_gnd_node(&gnd);
    g.register_dc_sweep(i1, start, stop, step).unwrap();

    ICase {
        g,
        node,
        r: r_name,
        src: src_name,
    }
}

#[test]
fn e2e_swept_current_source_reports_the_axis_not_its_creation_value() {
    let c = current_into_resistor(0.0, 100.0, 10.0); // 11 points
    let r = run_dc(&c.g);
    let axis = r.get_sweep_axis();
    assert_eq!(axis.len(), 11);

    for k in 1..=axis.len() {
        let x = axis[k - 1];
        assert_close(&format!("axis[{}]", k - 1), x, 10.0 * (k - 1) as f64);

        let v = r.get_node_voltage(&c.node, k).unwrap();
        let cur = |name: &String, t: usize| r.get_terminal_current(name, t, k).unwrap();
        let at = |what: &str| format!("{} at step {} (x = {})", what, k, x);

        assert_close(&at("V(n1)"), v, 10.0 * x);
        assert_close(&at("R  t1"), cur(&c.r, 1), x);
        assert_close(&at("R  t2"), cur(&c.r, 2), -x);
        assert_close(&at("I1 t1"), cur(&c.src, 1), x);
        assert_close(&at("I1 t2"), cur(&c.src, 2), -x);

        assert_close(&at("KCL n1"), cur(&c.src, 2) + cur(&c.r, 1), 0.0);
        assert_close(&at("KCL gnd"), cur(&c.src, 1) + cur(&c.r, 2), 0.0);
    }
}

#[test]
fn e2e_fixed_current_source_repeats_its_value_for_every_step() {
    // I1 swept 0..40 A, I2 fixed at 1 A, both into the same 10 ohm resistor
    let mut g = Graph::new("fixed and swept".to_string());
    let (gnd, _) = g.add_node();
    let (n1, node) = g.add_node();
    let (r, r_name) = g.add_resistor(10.0);
    let (i1, _) = g.add_isource(0.0);
    let (i2, i2_name) = g.add_isource(1.0);

    g.attach(&r, vec![&n1, &gnd]).unwrap();
    g.attach(&i1, vec![&gnd, &n1]).unwrap();
    g.attach(&i2, vec![&gnd, &n1]).unwrap();
    g.set_gnd_node(&gnd);
    g.register_dc_sweep(i1, 0.0, 40.0, 10.0).unwrap();

    let res = run_dc(&g);
    let axis = res.get_sweep_axis();
    assert_eq!(axis.len(), 5);

    for k in 1..=axis.len() {
        let x = axis[k - 1];
        let total = x + 1.0;
        let cur = |name: &String, t: usize| res.get_terminal_current(name, t, k).unwrap();
        let at = |what: &str| format!("{} at step {} (x = {})", what, k, x);

        assert_close(&at("V(n1)"), res.get_node_voltage(&node, k).unwrap(), 10.0 * total);
        assert_close(&at("I2 t1 (fixed)"), cur(&i2_name, 1), 1.0);
        assert_close(&at("I2 t2 (fixed)"), cur(&i2_name, 2), -1.0);
        assert_close(&at("R  t1"), cur(&r_name, 1), total);
    }
}

// ===========================================================================
// end to end: mode handling and getters
// ===========================================================================



#[test]
fn e2e_getters_return_errors_instead_of_panicking() {
    let c = divider(Target::Vin, 0.0, 5.0, 1.0);
    let r = run_dc(&c.g);
    let n = r.get_sweep_axis().len();
    let nope = "NOPE".to_string();

    // steps are 1-based: 0 and n+1 are out of range
    assert!(r.get_node_voltage(&c.mid, 0).is_err());
    assert!(r.get_node_voltage(&c.mid, n + 1).is_err());
    assert!(r.get_node_voltage(&c.mid, usize::MAX).is_err());
    assert!(r.get_node_voltage(&nope, 1).is_err());

    // terminals are 1-based and a resistor has exactly two
    assert!(r.get_terminal_current(&c.r1, 0, 1).is_err());
    assert!(r.get_terminal_current(&c.r1, 3, 1).is_err());
    assert!(r.get_terminal_current(&c.r1, 1, 0).is_err());
    assert!(r.get_terminal_current(&c.r1, 1, n + 1).is_err());
    assert!(r.get_terminal_current(&c.r1, 1, usize::MAX).is_err());
    assert!(r.get_terminal_current(&nope, 1, 1).is_err());

    // the last valid step still works
    assert!(r.get_node_voltage(&c.mid, n).is_ok());
    assert!(r.get_terminal_current(&c.r1, 2, n).is_ok());
}