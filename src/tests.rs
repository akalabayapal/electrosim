use std::sync::Arc;

use crate::core::spice::modes::dc_sweep_mode::DCSweepResult;
use crate::core::spice::modes::helpers::*;
use crate::core::spice::modes::op_mode::OpResult;
use crate::core::spice::reader::reader_dc::parse_raw_real;
use crate::core::spice::reader::*;
use crate::core::spice::*;
use crate::graph::elements::*;
use crate::graph::dc_implementation::rlc::*;
use crate::graph::dc_implementation::sources::*;
use crate::validation::component_validation::*;
use crate::validation::node_validation::*;
use crate::validation::op::op_special::{validate_lv_loop_connection, validate_node_gnd_connection};
use crate::validation::op::*;
use crate::validation::validation_return::*;

// ================= helpers =================
#[test]
fn graph_is_send_sync() {
    fn check<T: Send + Sync>() {}
    check::<Graph>();
}

fn errors(issues: &[BaseReturnValidation]) -> usize {
    issues.iter().filter(|i| i.is_error).count()
}

fn msg(issues: &[BaseReturnValidation]) -> String {
    issues
        .iter()
        .filter_map(|i| i.error_msg.clone())
        .collect::<Vec<_>>()
        .join(" | ")
}

/// add_* returns the concrete type (Arc<Resistor>, ...), but validate_basic_ele takes
/// &Arc<dyn Element>. A reference does not coerce, so convert the Arc first.
fn dynamic<E: Element + 'static>(e: &Arc<E>) -> Arc<dyn Element> {
    e.clone()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn assert_close(label: &str, got: f64, expected: f64) {
    assert!(
        close(got, expected),
        "{}: got {:e}, expected {:e}",
        label,
        got,
        expected
    );
}

/// V1(n1->gnd)=3000, R1(n1->n2)=10, R2(n2->gnd)=10, ground set.
/// Two IDENTICAL resistors on purpose: this circuit caught a real naming bug.
fn series() -> (Graph, Arc<Node>, Arc<Node>, Arc<Node>) {
    let mut g = Graph::new("series");
    let r1 = g.add_resistor(10.0);
    let r2 = g.add_resistor(10.0);
    let v1 = g.add_vsource(3000.0);
    let n1 = g.add_node();
    let n2 = g.add_node();
    let gnd = g.add_node();
    g.attach(&v1, &[&n1, &gnd]).unwrap();
    g.attach(&r1, &[&n1, &n2]).unwrap();
    g.attach(&r2, &[&n2, &gnd]).unwrap();
    g.set_gnd_node(&gnd);
    (g, n1, n2, gnd)
}

/// V1(n1->gnd), R1(n1->n2), C1(n2->n3), R2(n3 -> gnd or n4)
fn with_cap(r2_to_gnd: bool) -> Graph {
    let mut g = Graph::new("cap");
    let v1 = g.add_vsource(5.0);
    let r1 = g.add_resistor(1000.0);
    let c1 = g.add_capacitor(1e-6);
    let r2 = g.add_resistor(1000.0);
    let n1 = g.add_node();
    let n2 = g.add_node();
    let n3 = g.add_node();
    let gnd = g.add_node();
    g.attach(&v1, &[&n1, &gnd]).unwrap();
    g.attach(&r1, &[&n1, &n2]).unwrap();
    g.attach(&c1, &[&n2, &n3]).unwrap();
    if r2_to_gnd {
        g.attach(&r2, &[&n3, &gnd]).unwrap();
    } else {
        let n4 = g.add_node();
        g.attach(&r2, &[&n3, &n4]).unwrap();
    }
    g.set_gnd_node(&gnd);
    g
}

// ================= graph building =================

#[test]
fn identical_resistors_are_both_kept() {
    let mut g = Graph::new("t");
    let r1 = g.add_resistor(10.0);
    let r2 = g.add_resistor(10.0);
    assert_eq!(g.elements.len(), 2);
    assert_ne!(r1.name(), r2.name());
    assert!(!Arc::ptr_eq(&r1, &r2));
}

#[test]
fn element_names_are_unique_across_types() {
    let mut g = Graph::new("t");
    let a = g.add_resistor(10.0);
    let b = g.add_capacitor(1e-6);
    let c = g.add_inductor(1e-3);
    let d = g.add_vsource(5.0);
    let e = g.add_isource(1.0);
    let f = g.add_currentsensor();
    let names = [
        a.name().to_string(),
        b.name().to_string(),
        c.name().to_string(),
        d.name().to_string(),
        e.name().to_string(),
        f.name().to_string(),
    ];
    for i in 0..names.len() {
        for j in (i + 1)..names.len() {
            assert_ne!(names[i], names[j]);
        }
    }
    assert_eq!(g.elements.len(), 6);
}

#[test]
fn node_names_are_unique() {
    let mut g = Graph::new("t");
    let a = g.add_node();
    let b = g.add_node();
    let c = g.add_node();
    assert_ne!(a.name, b.name);
    assert_ne!(b.name, c.name);
    assert_ne!(a.name, c.name);
    assert_eq!(g.nodes.len(), 3);
}

#[test]
fn elements_keep_insertion_order() {
    let mut g = Graph::new("t");
    let a = g.add_resistor(30.0);
    let b = g.add_resistor(10.0);
    let c = g.add_resistor(20.0);
    let names: Vec<String> = g.elements.iter().map(|e| e.name().to_string()).collect();
    assert_eq!(
        names,
        &[
            a.name().to_string(),
            b.name().to_string(),
            c.name().to_string()
        ]
    );
}

#[test]
fn identical_resistors_on_one_node_are_both_counted() {
    let mut g = Graph::new("t");
    let r1 = g.add_resistor(10.0);
    let r2 = g.add_resistor(10.0);
    let a = g.add_node();
    let b = g.add_node();
    g.attach(&r1, &[&a, &b]).unwrap();
    g.attach(&r2, &[&a, &b]).unwrap();
    assert_eq!(a.elements.borrow().len(), 2);
}

// ================= attach (instant errors) =================

#[test]
fn attach_wrong_terminal_count_is_rejected() {
    let mut g = Graph::new("t");
    let r = g.add_resistor(10.0);
    let n1 = g.add_node();
    assert!(g.attach(&r, &[&n1]).is_err());
}

#[test]
fn attach_three_terminals_to_resistor_is_rejected() {
    let mut g = Graph::new("t");
    let r = g.add_resistor(10.0);
    let a = g.add_node();
    let b = g.add_node();
    let c = g.add_node();
    assert!(g.attach(&r, &[&a, &b, &c]).is_err());
}

#[test]
fn attach_same_node_twice_is_rejected() {
    let mut g = Graph::new("t");
    let r = g.add_resistor(10.0);
    let n1 = g.add_node();
    assert!(g.attach(&r, &[&n1, &n1]).is_err());
}

#[test]
fn attach_twice_is_rejected() {
    let mut g = Graph::new("t");
    let r = g.add_resistor(10.0);
    let a = g.add_node();
    let b = g.add_node();
    g.attach(&r, &[&a, &b]).unwrap();
    assert!(g.attach(&r, &[&a, &b]).is_err());
}

#[test]
fn failed_attach_changes_nothing() {
    let mut g = Graph::new("t");
    let r = g.add_resistor(10.0);
    let n1 = g.add_node();
    let _ = g.attach(&r, &[&n1, &n1]);
    assert!(r.core().nodes.borrow().is_empty());
    assert!(n1.elements.borrow().is_empty());
}

#[test]
fn attach_keeps_terminal_order() {
    let mut g = Graph::new("t");
    let v = g.add_vsource(5.0);
    let n1 = g.add_node();
    let gnd = g.add_node();
    g.attach(&v, &[&n1, &gnd]).unwrap();
    assert_eq!(v.core().nodes.borrow()[0].name, n1.name);
    assert_eq!(v.core().nodes.borrow()[1].name, gnd.name);
}

#[test]
fn attach_registers_element_on_both_nodes() {
    let mut g = Graph::new("t");
    let r = g.add_resistor(10.0);
    let a = g.add_node();
    let b = g.add_node();
    g.attach(&r, &[&a, &b]).unwrap();
    assert_eq!(a.elements.borrow().len(), 1);
    assert_eq!(b.elements.borrow().len(), 1);
}

// ================= validation: ground =================

#[test]
fn missing_ground_is_an_error() {
    let mut g = Graph::new("t");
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
            assert!(
                validate_basic_ele(e).is_empty(),
                "{}",
                msg(&validate_basic_ele(e))
            );
        }
    }
}

#[test]
fn zero_resistance_is_an_error() {
    let mut g = Graph::new("t");
    let r = g.add_resistor(0.0);
    let a = g.add_node();
    let b = g.add_node();
    g.attach(&r, &[&a, &b]).unwrap();
    assert!(errors(&validate_basic_ele(&dynamic(&r))) >= 1);
}

#[test]
fn negative_value_is_an_error() {
    let mut g = Graph::new("t");
    let r = g.add_resistor(-5.0);
    let a = g.add_node();
    let b = g.add_node();
    g.attach(&r, &[&a, &b]).unwrap();
    assert!(errors(&validate_basic_ele(&dynamic(&r))) >= 1);
}

#[test]
fn nan_value_is_an_error() {
    let mut g = Graph::new("t");
    let r = g.add_resistor(f64::NAN);
    let a = g.add_node();
    let b = g.add_node();
    g.attach(&r, &[&a, &b]).unwrap();
    assert!(errors(&validate_basic_ele(&dynamic(&r))) >= 1);
}

#[test]
fn unattached_element_is_an_error() {
    let mut g = Graph::new("t");
    let r = g.add_resistor(10.0);
    assert!(errors(&validate_basic_ele(&dynamic(&r))) >= 1);
    assert_eq!(validate_node_existance_and_unused_elements(&g).len(), 1);
}

// ================= validation: nodes =================

#[test]
fn node_from_another_graph_is_detected() {
    let mut g1 = Graph::new("g1");
    let mut g2 = Graph::new("g2");
    let a = g1.add_node();
    let foreign = g2.add_node();
    let r = g1.add_resistor(10.0);
    g1.attach(&r, &[&a, &foreign]).unwrap();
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
    let _ = g.add_node();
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
    assert!(
        msg(&issues).to_lowercase().contains("capacitor"),
        "message was: {}",
        msg(&issues)
    );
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
    let mut g = Graph::new("t");
    let v = g.add_vsource(5.0);
    let r = g.add_resistor(100.0);
    let n1 = g.add_node();
    let gnd = g.add_node();
    g.attach(&v, &[&n1, &gnd]).unwrap();
    g.attach(&r, &[&n1, &gnd]).unwrap();
    assert!(validate_lv_loop_connection(&g).is_empty());
}

#[test]
fn parallel_sources_are_a_loop() {
    let mut g = Graph::new("t");
    let v1 = g.add_vsource(5.0);
    let v2 = g.add_vsource(3.0);
    let n1 = g.add_node();
    let gnd = g.add_node();
    g.attach(&v1, &[&n1, &gnd]).unwrap();
    g.attach(&v2, &[&n1, &gnd]).unwrap();
    assert_eq!(validate_lv_loop_connection(&g).len(), 1);
}

#[test]
fn inductor_across_source_is_a_loop() {
    let mut g = Graph::new("t");
    let v = g.add_vsource(5.0);
    let l = g.add_inductor(1e-3);
    let n1 = g.add_node();
    let gnd = g.add_node();
    g.attach(&v, &[&n1, &gnd]).unwrap();
    g.attach(&l, &[&n1, &gnd]).unwrap();
    assert_eq!(validate_lv_loop_connection(&g).len(), 1);
}

#[test]
fn triangle_of_sources_without_ground_is_a_loop() {
    let mut g = Graph::new("t");
    let v1 = g.add_vsource(1.0);
    let v2 = g.add_vsource(1.0);
    let v3 = g.add_vsource(1.0);
    let n1 = g.add_node();
    let n2 = g.add_node();
    let n3 = g.add_node();
    g.attach(&v1, &[&n1, &n2]).unwrap();
    g.attach(&v2, &[&n2, &n3]).unwrap();
    g.attach(&v3, &[&n3, &n1]).unwrap();
    assert_eq!(validate_lv_loop_connection(&g).len(), 1);
}

#[test]
fn inductor_in_series_is_not_a_loop() {
    let mut g = Graph::new("t");
    let v = g.add_vsource(5.0);
    let l = g.add_inductor(1e-3);
    let r = g.add_resistor(100.0);
    let n1 = g.add_node();
    let n2 = g.add_node();
    let gnd = g.add_node();
    g.attach(&v, &[&n1, &gnd]).unwrap();
    g.attach(&l, &[&n1, &n2]).unwrap();
    g.attach(&r, &[&n2, &gnd]).unwrap();
    assert!(validate_lv_loop_connection(&g).is_empty());
}

#[test]
fn long_forcer_chain_without_loop_is_ok() {
    let mut g = Graph::new("t");
    let v1 = g.add_vsource(1.0);
    let l1 = g.add_inductor(1e-3);
    let v2 = g.add_vsource(1.0);
    let l2 = g.add_inductor(1e-3);
    let n1 = g.add_node();
    let n2 = g.add_node();
    let n3 = g.add_node();
    let n4 = g.add_node();
    let gnd = g.add_node();
    g.attach(&v1, &[&n1, &n2]).unwrap();
    g.attach(&l1, &[&n2, &n3]).unwrap();
    g.attach(&v2, &[&n3, &n4]).unwrap();
    g.attach(&l2, &[&n4, &gnd]).unwrap();
    assert!(validate_lv_loop_connection(&g).is_empty());
}

#[test]
fn unattached_inductor_does_not_panic() {
    let mut g = Graph::new("t");
    let _ = g.add_inductor(1e-3);
    let _ = g.add_node();
    assert!(validate_lv_loop_connection(&g).is_empty());
}

#[test]
fn two_separate_loops_give_two_issues() {
    let mut g = Graph::new("t");
    let v1 = g.add_vsource(5.0);
    let v2 = g.add_vsource(5.0);
    let v3 = g.add_vsource(5.0);
    let v4 = g.add_vsource(5.0);
    let a = g.add_node();
    let b = g.add_node();
    let gnd = g.add_node();
    g.attach(&v1, &[&a, &gnd]).unwrap();
    g.attach(&v2, &[&a, &gnd]).unwrap();
    g.attach(&v3, &[&b, &gnd]).unwrap();
    g.attach(&v4, &[&b, &gnd]).unwrap();
    assert_eq!(validate_lv_loop_connection(&g).len(), 2);
}

// ================= circuit topology validation scenarios =================

#[test]
fn test_inductor_series_with_resistor_is_valid_at_dc() {
    let mut graph = Graph::new("inductor_series_valid");

    let v1 = graph.add_vsource(12.0);
    let l1 = graph.add_inductor(100e-3);
    let r1 = graph.add_resistor(100.0);

    let gnd = graph.add_node();
    let n1 = graph.add_node();
    let n2 = graph.add_node();

    graph.attach(&v1, &[&n1, &gnd]).unwrap();
    graph.attach(&l1, &[&n1, &n2]).unwrap();
    graph.attach(&r1, &[&n2, &gnd]).unwrap();
    graph.set_gnd_node(&gnd);

    assert!(run_validation_dc(&graph, false).is_ok());
}

#[test]
fn test_inductor_source_loop_is_rejected() {
    let mut graph = Graph::new("inductor_source_loop");

    let v1 = graph.add_vsource(12.0);
    let l1 = graph.add_inductor(100e-3);
    let l2 = graph.add_inductor(50e-3);

    let gnd = graph.add_node();
    let n1 = graph.add_node();
    let n2 = graph.add_node();

    graph.attach(&v1, &[&n1, &gnd]).unwrap();
    graph.attach(&l1, &[&n1, &n2]).unwrap();
    graph.attach(&l2, &[&n2, &gnd]).unwrap();
    graph.set_gnd_node(&gnd);

    let issues = run_validation_dc(&graph, false).unwrap_err();
    assert!(errors(&issues) >= 1);
    assert!(msg(&issues).contains("closes a loop"));
}

#[test]
fn test_ill_conditioned_network_is_topologically_valid() {
    let mut graph = Graph::new("extreme_resistance");

    let v1 = graph.add_vsource(12.0);
    let r1 = graph.add_resistor(1e-12);
    let r2 = graph.add_resistor(1e12);
    let r3 = graph.add_resistor(1e-6);
    let r4 = graph.add_resistor(1e9);

    let gnd = graph.add_node();
    let n1 = graph.add_node();
    let n2 = graph.add_node();
    let n3 = graph.add_node();

    graph.attach(&v1, &[&n1, &gnd]).unwrap();
    graph.attach(&r1, &[&n1, &n2]).unwrap();
    graph.attach(&r2, &[&n2, &gnd]).unwrap();
    graph.attach(&r3, &[&n2, &n3]).unwrap();
    graph.attach(&r4, &[&n3, &gnd]).unwrap();
    graph.set_gnd_node(&gnd);

    assert!(run_validation_dc(&graph, false).is_ok());
}

#[test]
fn test_floating_common_mode_is_rejected() {
    let mut graph = Graph::new("floating_common_mode");

    let v1 = graph.add_vsource(5.0);
    let r1 = graph.add_resistor(1000.0);
    let r2 = graph.add_resistor(2000.0);

    let gnd = graph.add_node();
    let n1 = graph.add_node();
    let n2 = graph.add_node();
    let n3 = graph.add_node();

    graph.attach(&v1, &[&n1, &n2]).unwrap();
    graph.attach(&r1, &[&n2, &n3]).unwrap();
    graph.attach(&r2, &[&n3, &n1]).unwrap();
    graph.set_gnd_node(&gnd);

    let issues = run_validation_dc(&graph, false).unwrap_err();
    assert!(errors(&issues) >= 1);
    assert!(msg(&issues).contains("no DC path to ground"));
}

#[test]
fn test_shorted_voltage_source_control_case_is_valid() {
    let mut graph = Graph::new("shorted_source_control");

    let v1 = graph.add_vsource(12.0);
    let r1 = graph.add_resistor(100.0);

    let gnd = graph.add_node();
    let n1 = graph.add_node();

    graph.attach(&v1, &[&n1, &gnd]).unwrap();
    graph.attach(&r1, &[&n1, &gnd]).unwrap();
    graph.set_gnd_node(&gnd);

    assert!(run_validation_dc(&graph, false).is_ok());
}

#[test]
fn test_dc_valid_ac_branch_fails_dc_ground_check() {
    let mut graph = Graph::new("dc_valid_ac_branch");

    let v1 = graph.add_vsource(12.0);
    let r1 = graph.add_resistor(1000.0);
    let r2 = graph.add_resistor(1000.0);
    let c1 = graph.add_capacitor(100e-6);
    let c2 = graph.add_capacitor(220e-6);

    let gnd = graph.add_node();
    let n1 = graph.add_node();
    let n2 = graph.add_node();
    let n3 = graph.add_node();
    let n4 = graph.add_node();

    graph.attach(&v1, &[&n1, &gnd]).unwrap();
    graph.attach(&r1, &[&n1, &n2]).unwrap();
    graph.attach(&r2, &[&n2, &gnd]).unwrap();
    graph.attach(&c1, &[&n2, &n3]).unwrap();
    graph.attach(&c2, &[&n3, &n4]).unwrap();
    graph.set_gnd_node(&gnd);

    let issues = run_validation_dc(&graph, false).unwrap_err();
    assert!(errors(&issues) >= 1);
    assert!(msg(&issues).contains("no DC path to ground"));
}

#[test]
fn test_multiple_source_loops_are_all_reported() {
    let mut graph = Graph::new("multiple_source_loops");

    let v1 = graph.add_vsource(12.0);
    let v2 = graph.add_vsource(5.0);
    let v3 = graph.add_vsource(3.0);
    let r1 = graph.add_resistor(100.0);

    let gnd = graph.add_node();
    let n1 = graph.add_node();
    let n2 = graph.add_node();

    graph.attach(&v1, &[&n1, &gnd]).unwrap();
    graph.attach(&v2, &[&n1, &gnd]).unwrap();
    graph.attach(&v3, &[&n1, &gnd]).unwrap();
    graph.attach(&r1, &[&n2, &gnd]).unwrap();
    graph.set_gnd_node(&gnd);

    assert_eq!(validate_lv_loop_connection(&graph).len(), 2);
    let issues = run_validation_dc(&graph, false).unwrap_err();
    assert!(errors(&issues) >= 2);
}

// ================= validation: dependent sources =================

#[test]
fn valid_vcvs_circuit_passes_validation_and_formats_netlist() {
    let mut g = Graph::new("valid_vcvs");
    let gnd = g.add_node();
    let n_in = g.add_node();
    let n_mid = g.add_node();
    let n_out = g.add_node();

    let v1 = g.add_vsource(10.0);
    let r1 = g.add_resistor(1000.0);
    let r2 = g.add_resistor(1000.0);
    let e1 = g.add_vcvsource(&n_mid, &gnd, 4.0);
    let r_load = g.add_resistor(500.0);

    g.attach(&v1, &[&n_in, &gnd]).unwrap();
    g.attach(&r1, &[&n_in, &n_mid]).unwrap();
    g.attach(&r2, &[&n_mid, &gnd]).unwrap();
    g.attach(&e1, &[&n_out, &gnd]).unwrap();
    g.attach(&r_load, &[&n_out, &gnd]).unwrap();
    g.set_gnd_node(&gnd);

    assert!(run_validation_dc(&g, false).is_ok());
    assert_eq!(
        e1.netlist_line(Some(&gnd),None),
        format!("{} {} 0 {} 0 4", e1.name(), n_out.name, n_mid.name)
    );
}

#[test]
fn valid_vccs_circuit_passes_validation_and_formats_netlist() {
    let mut g = Graph::new("valid_vccs");
    let gnd = g.add_node();
    let n_in = g.add_node();
    let n_out = g.add_node();

    let v1 = g.add_vsource(5.0);
    let g1 = g.add_vccsource(&n_in, &gnd, 0.02);
    let r_load = g.add_resistor(250.0);

    g.attach(&v1, &[&n_in, &gnd]).unwrap();
    g.attach(&g1, &[&gnd, &n_out]).unwrap();
    g.attach(&r_load, &[&n_out, &gnd]).unwrap();
    g.set_gnd_node(&gnd);

    assert!(run_validation_dc(&g, false).is_ok());
    assert_eq!(
        g1.netlist_line(Some(&gnd),None),
        format!("{} 0 {} {} 0 0.02", g1.name(), n_out.name, n_in.name)
    );
}

#[test]
fn valid_ccvs_and_cccs_with_currentsensor_pass_validation() {
    let mut g = Graph::new("valid_cc_sources");
    let gnd = g.add_node();
    let n1 = g.add_node();
    let n2 = g.add_node();
    let n_h = g.add_node();
    let n_f = g.add_node();

    let v1 = g.add_vsource(12.0);
    let r1 = g.add_resistor(60.0);
    let vsense = g.add_currentsensor();
    let h1 = g.add_ccvsource(&vsense, 100.0);
    let f1 = g.add_cccsource(&vsense, 3.0);
    let r_h = g.add_resistor(200.0);
    let r_f = g.add_resistor(50.0);

    g.attach(&v1, &[&n1, &gnd]).unwrap();
    g.attach(&r1, &[&n1, &n2]).unwrap();
    g.attach(&vsense, &[&n2, &gnd]).unwrap();
    g.attach(&h1, &[&n_h, &gnd]).unwrap();
    g.attach(&r_h, &[&n_h, &gnd]).unwrap();
    g.attach(&f1, &[&gnd, &n_f]).unwrap();
    g.attach(&r_f, &[&n_f, &gnd]).unwrap();
    g.set_gnd_node(&gnd);

    assert!(run_validation_dc(&g, false).is_ok());
    assert_eq!(
        h1.netlist_line(Some(&gnd),None),
        format!("{} {} 0 {} 100", h1.name(), n_h.name, vsense.name())
    );
    assert_eq!(
        f1.netlist_line(Some(&gnd),None),
        format!("{} 0 {} {} 3", f1.name(), n_f.name, vsense.name())
    );
}

#[test]
fn vcvs_with_isolated_controlling_node_is_rejected() {
    let mut g = Graph::new("vcvs_isolated_ctrl");
    let gnd = g.add_node();
    let n1 = g.add_node();
    let n_out = g.add_node();
    let n_unused = g.add_node();

    let v1 = g.add_vsource(5.0);
    let e1 = g.add_vcvsource(&n1, &n_unused, 2.0);
    let r_load = g.add_resistor(100.0);

    g.attach(&v1, &[&n1, &gnd]).unwrap();
    g.attach(&e1, &[&n_out, &gnd]).unwrap();
    g.attach(&r_load, &[&n_out, &gnd]).unwrap();
    g.set_gnd_node(&gnd);

    let issues = run_validation_dc(&g, false).unwrap_err();
    assert!(errors(&issues) >= 1);
    assert!(msg(&issues).contains("isolated"));
}

#[test]
fn vccs_with_foreign_controlling_node_is_rejected() {
    let mut g1 = Graph::new("g1");
    let mut g2 = Graph::new("g2");
    let foreign = g2.add_node();

    let gnd = g1.add_node();
    let n1 = g1.add_node();
    let n_out = g1.add_node();

    let v1 = g1.add_vsource(5.0);
    let g_src = g1.add_vccsource(&n1, &foreign, 0.1);
    let r_load = g1.add_resistor(100.0);

    g1.attach(&v1, &[&n1, &gnd]).unwrap();
    g1.attach(&g_src, &[&gnd, &n_out]).unwrap();
    g1.attach(&r_load, &[&n_out, &gnd]).unwrap();
    g1.set_gnd_node(&gnd);

    let issues = run_validation_dc(&g1, false).unwrap_err();
    assert!(errors(&issues) >= 1);
    assert!(msg(&issues).contains("not a part of this graph"));
}

#[test]
fn vcvs_with_dc_floating_controlling_node_is_rejected() {
    let mut g = Graph::new("vcvs_cap_isolated_ctrl");
    let gnd = g.add_node();
    let n1 = g.add_node();
    let n_cap = g.add_node();
    let n_out = g.add_node();

    let v1 = g.add_vsource(5.0);
    let c1 = g.add_capacitor(1e-6);
    let e1 = g.add_vcvsource(&n_cap, &gnd, 2.0);
    let r_load = g.add_resistor(100.0);

    g.attach(&v1, &[&n1, &gnd]).unwrap();
    g.attach(&c1, &[&n1, &n_cap]).unwrap();
    g.attach(&e1, &[&n_out, &gnd]).unwrap();
    g.attach(&r_load, &[&n_out, &gnd]).unwrap();
    g.set_gnd_node(&gnd);

    let issues = run_validation_dc(&g, false).unwrap_err();
    assert!(errors(&issues) >= 1);
    assert!(msg(&issues).contains("no DC path to ground"));
}

#[test]
fn ccvs_and_cccs_with_foreign_currentsensor_are_rejected() {
    let mut g1 = Graph::new("g1");
    let mut g2 = Graph::new("g2");
    let foreign_sensor = g2.add_currentsensor();

    let gnd = g1.add_node();
    let n_h = g1.add_node();
    let n_f = g1.add_node();

    let h1 = g1.add_ccvsource(&foreign_sensor, 10.0);
    let f1 = g1.add_cccsource(&foreign_sensor, 2.0);
    let r1 = g1.add_resistor(100.0);
    let r2 = g1.add_resistor(100.0);

    g1.attach(&h1, &[&n_h, &gnd]).unwrap();
    g1.attach(&r1, &[&n_h, &gnd]).unwrap();
    g1.attach(&f1, &[&gnd, &n_f]).unwrap();
    g1.attach(&r2, &[&n_f, &gnd]).unwrap();
    g1.set_gnd_node(&gnd);

    let issues = run_validation_dc(&g1, false).unwrap_err();
    assert!(errors(&issues) >= 2);
    assert!(msg(&issues).contains("does not belong to this graph"));
}

#[test]
fn cccs_with_unattached_currentsensor_is_rejected() {
    let mut g = Graph::new("unattached_sensor");
    let gnd = g.add_node();
    let n_out = g.add_node();

    let unattached_sensor = g.add_currentsensor();
    let f1 = g.add_cccsource(&unattached_sensor, 2.0);
    let r1 = g.add_resistor(100.0);

    g.attach(&f1, &[&gnd, &n_out]).unwrap();
    g.attach(&r1, &[&n_out, &gnd]).unwrap();
    g.set_gnd_node(&gnd);

    let issues = run_validation_dc(&g, false).unwrap_err();
    assert!(errors(&issues) >= 1);
    assert!(msg(&issues).contains(unattached_sensor.name()));
}

#[test]
fn currentsensor_in_parallel_with_vsource_creates_kvl_loop() {
    let mut g = Graph::new("shorted_currentsensor");
    let gnd = g.add_node();
    let n1 = g.add_node();

    let v1 = g.add_vsource(10.0);
    let sensor = g.add_currentsensor();

    g.attach(&v1, &[&n1, &gnd]).unwrap();
    g.attach(&sensor, &[&n1, &gnd]).unwrap();
    g.set_gnd_node(&gnd);

    let issues = validate_lv_loop_connection(&g);
    assert_eq!(issues.len(), 1);
    assert!(msg(&issues).contains("closes a loop"));
}

#[test]
fn ccvs_and_vcvs_in_parallel_with_forcers_create_kvl_loops() {
    let mut g = Graph::new("dependent_v_loops");
    let gnd = g.add_node();
    let n1 = g.add_node();
    let n2 = g.add_node();
    let n3 = g.add_node();

    let v1 = g.add_vsource(10.0);
    let r1 = g.add_resistor(50.0);
    let sensor = g.add_currentsensor();
    let h1 = g.add_ccvsource(&sensor, 5.0);

    let l1 = g.add_inductor(1e-3);
    let r2 = g.add_resistor(100.0);
    let e1 = g.add_vcvsource(&n1, &gnd, 1.0);

    g.attach(&v1, &[&n1, &gnd]).unwrap();
    g.attach(&r1, &[&n1, &n2]).unwrap();
    g.attach(&sensor, &[&n2, &gnd]).unwrap();
    g.attach(&h1, &[&n1, &gnd]).unwrap(); // parallel with v1 -> KVL loop 1

    g.attach(&l1, &[&n3, &gnd]).unwrap();
    g.attach(&r2, &[&n1, &n3]).unwrap();
    g.attach(&e1, &[&n3, &gnd]).unwrap(); // parallel with l1 -> KVL loop 2
    g.set_gnd_node(&gnd);

    assert_eq!(validate_lv_loop_connection(&g).len(), 2);
}

#[test]
fn cccs_and_vccs_into_nodes_without_dc_path_are_kcl_errors() {
    let mut g = Graph::new("dependent_i_cutsets");
    let gnd = g.add_node();
    let n1 = g.add_node();
    let n2 = g.add_node();
    let n_iso_f = g.add_node();
    let n_iso_g = g.add_node();

    let v1 = g.add_vsource(10.0);
    let r1 = g.add_resistor(50.0);
    let sensor = g.add_currentsensor();
    let f1 = g.add_cccsource(&sensor, 2.0);
    let g1 = g.add_vccsource(&n1, &gnd, 0.05);

    g.attach(&v1, &[&n1, &gnd]).unwrap();
    g.attach(&r1, &[&n1, &n2]).unwrap();
    g.attach(&sensor, &[&n2, &gnd]).unwrap();
    g.attach(&f1, &[&n_iso_f, &gnd]).unwrap();
    g.attach(&g1, &[&n_iso_g, &gnd]).unwrap();
    g.set_gnd_node(&gnd);

    let issues = validate_node_gnd_connection(&g);
    assert_eq!(errors(&issues), 2);
    let combined = msg(&issues);
    assert!(combined.contains("Current Controlled Current Source"));
    assert!(combined.contains("Voltage Controlled Current Source"));
}

#[test]
fn dependent_sources_gauntlet_reports_all_defects_in_one_pass() {
    let mut gh = Graph::new("Dependent Sources Gauntlet");

    let gnd = gh.add_node();
    let n1 = gh.add_node();
    let n2 = gh.add_node();
    let n3 = gh.add_node();
    let n_sense_float_a = gh.add_node();
    let n_sense_float_b = gh.add_node();
    let n_isolated_cccs = gh.add_node();
    let n_isolated_vccs = gh.add_node();

    let v_main = gh.add_vsource(10.0);
    let r_main = gh.add_resistor(50.0);
    gh.attach(&v_main, &[&n1, &gnd]).unwrap();
    gh.attach(&r_main, &[&n1, &n2]).unwrap();

    // 1. Shorted current sensor (KVL loop)
    let sensor_shorted = gh.add_currentsensor();
    gh.attach(&sensor_shorted, &[&n1, &gnd]).unwrap();

    // Valid series sensor
    let sensor_ok = gh.add_currentsensor();
    let r_load = gh.add_resistor(100.0);
    gh.attach(&sensor_ok, &[&n2, &n3]).unwrap();
    gh.attach(&r_load, &[&n3, &gnd]).unwrap();

    // 2. CCCS into ungrounded node (KCL cutset)
    let f_cutset = gh.add_cccsource(&sensor_ok, 2.0);
    gh.attach(&f_cutset, &[&n_isolated_cccs, &gnd]).unwrap();

    // 3. CCCS referencing unattached sensor
    let sensor_unattached = gh.add_currentsensor();
    let f_unattached_ctrl = gh.add_cccsource(&sensor_unattached, 1.5);
    gh.attach(&f_unattached_ctrl, &[&n3, &gnd]).unwrap();

    // 4. CCVS in parallel with v_main (KVL loop)
    let h_loop = gh.add_ccvsource(&sensor_ok, 500.0);
    gh.attach(&h_loop, &[&n1, &gnd]).unwrap();

    // 5. VCVS with isolated control node
    let e_floating_ctrl = gh.add_vcvsource(&n_sense_float_a, &n_sense_float_b, 2.0);
    gh.attach(&e_floating_ctrl, &[&n_sense_float_a, &gnd]).unwrap();

    // 6. VCCS into ungrounded node (KCL cutset)
    let g_cutset = gh.add_vccsource(&n1, &gnd, 0.05);
    gh.attach(&g_cutset, &[&n_isolated_vccs, &gnd]).unwrap();

    gh.set_gnd_node(&gnd);

    let issues = run_validation_dc(&gh, false).unwrap_err();
    assert!(errors(&issues) >= 6, "got issues: {}", msg(&issues));
}

// ================= whole validation entry point =================

#[test]
fn valid_circuit_passes_run_validation() {
    let (g, _, _, _) = series();
    assert!(run_validation_dc(&g, false).is_ok());
}

#[test]
fn floating_circuit_fails_run_validation() {
    assert!(run_validation_dc(&with_cap(false), false).is_err());
}

#[test]
fn no_ground_fails_run_validation() {
    let mut g = Graph::new("t");
    let r = g.add_resistor(10.0);
    let a = g.add_node();
    let b = g.add_node();
    g.attach(&r, &[&a, &b]).unwrap();
    assert!(run_validation_dc(&g, false).is_err());
}

#[test]
fn several_problems_are_reported_together() {
    let mut g = with_cap(false);
    let bad = g.add_resistor(0.0);
    let x = g.add_node();
    let y = g.add_node();
    g.attach(&bad, &[&x, &y]).unwrap();
    match run_validation_dc(&g, false) {
        Err(issues) => assert!(issues.len() >= 2, "got: {}", msg(&issues)),
        Ok(_) => panic!("expected validation to fail"),
    }
}

// ================= SimError =================

#[test]
fn every_sim_error_prints_something() {
    let all = &[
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
    let s = format!(
        "{}",
        SimError::SpiceExecutionError("exit code 3".to_string())
    );
    assert!(s.contains("exit code 3"), "got: {}", s);
}

// ================= OpResult (no ngspice needed) =================

fn series_raw_binary() -> Vec<u8> {
    let header = "Title: series\n\
Plotname: Operating Point\n\
Flags: real\n\
No. Variables: 5\n\
No. Points: 1\n\
Variables:\n\
\t0\tv(n1)\tvoltage\n\
\t1\tv(n2)\tvoltage\n\
\t2\ti(@r1[i])\tcurrent\n\
\t3\ti(@r2[i])\tcurrent\n\
\t4\ti(v1)\tcurrent\n\
Binary:\n";

    let values = [3.0e+03_f64, 1.5e+03, 1.5e+02, 1.5e+02, -1.5e+02];
    let mut bytes = header.as_bytes().to_vec();
    for v in values {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    bytes
}

#[test]
fn op_result_reads_node_voltages() {
    let (g, n1, n2, _) = series();
    let raw = parse_raw_real(&series_raw_binary()).unwrap();
    let op = OpResult::from_raw(raw, &g, "test".to_string()).unwrap();
    assert!(close(op.get_node_voltage(&n1).unwrap(), 3000.0));
    assert!(close(op.get_node_voltage(&n2).unwrap(), 1500.0));
}

#[test]
fn op_result_unknown_node_is_an_error() {
    let (g, _, _, _) = series();
    let mut other_g = Graph::new("other");
    let foreign_node = other_g.add_node();

    let raw = parse_raw_real(&series_raw_binary()).unwrap();
    let op = OpResult::from_raw(raw, &g, "test".to_string()).unwrap();
    assert!(op.get_node_voltage(&foreign_node).is_err());
}

#[test]
fn parse_raw_real_parses_transient_binary() {
    let header = "Title: rc_tran\n\
Plotname: Transient Analysis\n\
Flags: real\n\
No. Variables: 2\n\
No. Points: 3\n\
Variables:\n\
\t0\ttime\ttime\n\
\t1\tv(n1)\tvoltage\n\
Binary:\n";

    let points = [
        (0.0_f64, 0.0_f64),
        (1e-3, 3.16),
        (2e-3, 4.32),
    ];
    let mut bytes = header.as_bytes().to_vec();
    for (t, v) in points {
        bytes.extend_from_slice(&t.to_le_bytes());
        bytes.extend_from_slice(&v.to_le_bytes());
    }

    let raw = parse_raw_real(&bytes).unwrap();
    assert_eq!(raw["TIME"].values.len(), 3);
    assert!(close(raw["TIME"].values[1], 1e-3));
    assert!(close(raw["N1"].values[2], 4.32));
}

#[test]
fn parse_raw_real_rejects_ascii_values_section() {
    let ascii = b"Title: series\n\
Plotname: Operating Point\n\
Flags: real\n\
No. Variables: 1\n\
No. Points: 1\n\
Variables:\n\
\t0\tv(n1)\tvoltage\n\
Values:\n\
 0\t3.0e+03\n";

    assert!(parse_raw_real(ascii).is_err());
}

// ================= end to end (needs ngspice) =================

const NGSPICE: &str = "ngspice";
const TEMP: &str = "temp";

fn spice() -> Spice {
    Spice::new(&NGSPICE.to_string(), &TEMP.to_string())
}

#[test]
fn e2e_series_circuit_matches_hand_math() {
    let (g, n1, n2, _) = series();
    let out = spice()
        .simulate(
            &g,
            NaiveDCConfig {
                mode: SpiceCompilationMode::OP,
                simulation_timeout: 5000,
                clean_temp: false,
            },
        )
        .unwrap();
    assert!(out.warnings.is_empty());

    match out.result {
        SimOut::Op(op) => {
            assert!(close(op.get_node_voltage(&n1).unwrap(), 3000.0));
            assert!(close(op.get_node_voltage(&n2).unwrap(), 1500.0));
        }
        _ => panic!("expected Op result"),
    }
}

#[test]
fn e2e_dependent_sources_match_hand_math() {
    let mut g = Graph::new("dependent_sources_op");
    let gnd = g.add_node();
    let n_in = g.add_node();
    let n_sense = g.add_node();
    let n_vcvs = g.add_node();
    let n_vccs = g.add_node();
    let n_ccvs = g.add_node();
    let n_cccs = g.add_node();

    // Primary loop: V1 = 10 V -> R1 = 100 ohm -> VS1 (0 V) -> gnd => I(VS1) = 0.1 A
    let v1 = g.add_vsource(10.0);
    let r1 = g.add_resistor(100.0);
    let vs1 = g.add_currentsensor();

    // VCVS: V(n_vcvs) = 2.5 * 10 V = 25 V
    let e1 = g.add_vcvsource(&n_in, &gnd, 2.5);
    let r_e = g.add_resistor(100.0);

    // VCCS: pushes 0.02 * 10 V = 0.2 A into n_vccs across 50 ohm => V(n_vccs) = 10 V
    let g1 = g.add_vccsource(&n_in, &gnd, 0.02);
    let r_g = g.add_resistor(50.0);

    // CCVS: V(n_ccvs) = 150 * 0.1 A = 15 V
    let h1 = g.add_ccvsource(&vs1, 150.0);
    let r_h = g.add_resistor(100.0);

    // CCCS: pushes 4.0 * 0.1 A = 0.4 A into n_cccs across 25 ohm => V(n_cccs) = 10 V
    let f1 = g.add_cccsource(&vs1, 4.0);
    let r_f = g.add_resistor(25.0);

    g.attach(&v1, &[&n_in, &gnd]).unwrap();
    g.attach(&r1, &[&n_in, &n_sense]).unwrap();
    g.attach(&vs1, &[&n_sense, &gnd]).unwrap();

    g.attach(&e1, &[&n_vcvs, &gnd]).unwrap();
    g.attach(&r_e, &[&n_vcvs, &gnd]).unwrap();

    g.attach(&g1, &[&gnd, &n_vccs]).unwrap();
    g.attach(&r_g, &[&n_vccs, &gnd]).unwrap();

    g.attach(&h1, &[&n_ccvs, &gnd]).unwrap();
    g.attach(&r_h, &[&n_ccvs, &gnd]).unwrap();

    g.attach(&f1, &[&gnd, &n_cccs]).unwrap();
    g.attach(&r_f, &[&n_cccs, &gnd]).unwrap();

    g.set_gnd_node(&gnd);

    let out = spice()
        .simulate(
            &g,
            NaiveDCConfig {
                mode: SpiceCompilationMode::OP,
                simulation_timeout: 5000,
                clean_temp: false,
            },
        )
        .unwrap();

    match out.result {
        SimOut::Op(op) => {
            assert_close("V(n_in)", op.get_node_voltage(&n_in).unwrap(), 10.0);
            assert_close("V(n_sense)", op.get_node_voltage(&n_sense).unwrap(), 0.0);
            assert_close("V(n_vcvs)", op.get_node_voltage(&n_vcvs).unwrap(), 25.0);
            assert_close("V(n_vccs)", op.get_node_voltage(&n_vccs).unwrap(), 10.0);
            assert_close("V(n_ccvs)", op.get_node_voltage(&n_ccvs).unwrap(), 15.0);
            assert_close("V(n_cccs)", op.get_node_voltage(&n_cccs).unwrap(), 10.0);
        }
        _ => panic!("expected Op result"),
    }
}

#[test]
fn e2e_floating_circuit_is_refused_before_ngspice() {
    let g = with_cap(false);
    match spice().simulate(
        &g,
        NaiveDCConfig {
            mode: SpiceCompilationMode::OP,
            simulation_timeout: 5000,
            clean_temp: true,
        },
    ) {
        Err(SimError::ValidationError(issues)) => assert!(errors(&issues) >= 1),
        other => panic!(
            "expected ValidationError, got {}",
            if other.is_ok() { "Ok" } else { "another error" }
        ),
    }
}

#[test]
fn e2e_wrong_exe_gives_execution_error() {
    let (g, _, _, _) = series();
    let bad_spice = Spice::new(&"not_a_real_ngspice".to_string(), &TEMP.to_string());
    assert!(matches!(
        bad_spice.simulate(
            &g,
            NaiveDCConfig {
                mode: SpiceCompilationMode::OP,
                simulation_timeout: 5000,
                clean_temp: false,
            },
        ),
        Err(SimError::SpiceExecutionError(_))
    ));
}

#[test]
fn e2e_tiny_timeout_gives_execution_error() {
    let (g, _, _, _) = series();
    assert!(matches!(
        spice().simulate(
            &g,
            NaiveDCConfig {
                mode: SpiceCompilationMode::OP,
                simulation_timeout: 0,
                clean_temp: false,
            },
        ),
        Err(SimError::SpiceExecutionError(_))
    ));
}

// ===========================================================================
// DC sweep helpers & tests
// ===========================================================================

fn run_dc(g: &Graph) -> DCSweepResult {
    let out = spice()
        .simulate(
            g,
            NaiveDCConfig {
                mode: SpiceCompilationMode::DCSweep,
                simulation_timeout: 5000,
                clean_temp: false,
            },
        )
        .unwrap_or_else(|e| panic!("DC simulation failed: {}", e));
    match out.result {
        SimOut::DcSweep(r) => r,
        _ => panic!("expected a DC sweep result"),
    }
}

fn base() -> (Graph, Arc<Node>, Arc<Node>) {
    let mut g = Graph::new("registration");
    let gnd = g.add_node();
    let n1 = g.add_node();
    g.set_gnd_node(&gnd);
    (g, gnd, n1)
}

#[derive(Clone, Copy)]
enum Target {
    Vin,
    R1,
}

struct Div {
    g: Graph,
    gnd: Arc<Node>,
    mid: Arc<Node>,
    r1: Arc<Resistor>,
    r2: Arc<Resistor>,
    src: Arc<VoltageSource>,
}

fn divider(target: Target, start: f64, stop: f64, step: f64) -> Div {
    let mut g = Graph::new("divider sweep");

    let gnd = g.add_node();
    let n_in = g.add_node();
    let n_mid = g.add_node();

    let src = g.add_vsource(5.0);
    let r1 = g.add_resistor(1000.0);
    let r2 = g.add_resistor(1000.0);

    g.attach(&src, &[&n_in, &gnd]).unwrap();
    g.attach(&r1, &[&n_in, &n_mid]).unwrap();
    g.attach(&r2, &[&n_mid, &gnd]).unwrap();
    g.set_gnd_node(&gnd);

    match target {
        Target::Vin => g.register_dc_sweep(&src, start, stop, step,0).unwrap(),
        Target::R1 => g.register_dc_sweep(&r1, start, stop, step,0).unwrap(),
    };

    Div {
        g,
        gnd,
        mid: n_mid,
        r1,
        r2,
        src,
    }
}

fn check_divider(target: Target, start: f64, stop: f64, step: f64) {
    let c = divider(target, start, stop, step);
    let r = run_dc(&c.g);
    let axis = r.get_sweep_axis();

    let n = ((stop - start) / step + 1e-9).floor() as usize + 1;
    assert_eq!(axis.len(), n, "number of sweep points");
    for (i, x) in axis.iter().enumerate() {
        assert_close(&format!("axis[{}]", i), *x, start + step * i as f64);
    }

    for k in 0..n {
        let x = axis[k];
        let (vin, r1v) = match target {
            Target::Vin => (x, 1000.0),
            Target::R1 => (5.0, x),
        };
        let i = vin / (r1v + 1000.0);
        let v_mid = i * 1000.0;

        let at = |what: &str| format!("{} at step {} (x = {})", what, k, x);

        assert_close(&at("V(mid)"), r.get_node_voltage(&c.mid, k).unwrap(), v_mid);
        assert_close(&at("V(gnd)"), r.get_node_voltage(&c.gnd, k).unwrap(), 0.0);

        let r1_t1 = r.get_terminal_current(&c.r1, 0, k).unwrap();
        let r1_t2 = r.get_terminal_current(&c.r1, 1, k).unwrap();
        let r2_t1 = r.get_terminal_current(&c.r2, 0, k).unwrap();
        let r2_t2 = r.get_terminal_current(&c.r2, 1, k).unwrap();
        let src_t1 = r.get_terminal_current(&c.src, 0, k).unwrap();
        let src_t2 = r.get_terminal_current(&c.src, 1, k).unwrap();

        assert_close(&at("R1 t1"), r1_t1, i);
        assert_close(&at("R1 t2"), r1_t2, -i);
        assert_close(&at("R2 t1"), r2_t1, i);
        assert_close(&at("R2 t2"), r2_t2, -i);
        assert_close(&at("V  t1"), src_t1, -i);
        assert_close(&at("V  t2"), src_t2, i);

        assert_close(&at("KCL n_in"), src_t1 + r1_t1, 0.0);
        assert_close(&at("KCL n_mid"), r1_t2 + r2_t1, 0.0);
        assert_close(&at("KCL gnd"), src_t2 + r2_t2, 0.0);
    }
}

// ===========================================================================
// registration rules (no ngspice)
// ===========================================================================

#[test]
fn register_resistor_from_zero_is_rejected() {
    let (mut g, gnd, n1) = base();
    let r = g.add_resistor(1000.0);
    g.attach(&r, &[&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(&r, 0.0, 5000.0, 1000.0,0).is_err());
}

#[test]
fn register_resistor_negative_start_is_rejected() {
    let (mut g, gnd, n1) = base();
    let r = g.add_resistor(1000.0);
    g.attach(&r, &[&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(&r, -1000.0, 5000.0, 1000.0,0).is_err());
}

#[test]
fn register_resistor_sweep_passing_through_zero_is_rejected() {
    let (mut g, gnd, n1) = base();
    let r = g.add_resistor(1000.0);
    g.attach(&r, &[&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(&r, 2000.0, -2000.0, -1000.0,0).is_err());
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
        let v = g.add_vsource(1.0);
        g.attach(&v, &[&n1, &gnd]).unwrap();
        assert!(
            g.register_dc_sweep(&v, start, stop, step,0).is_err(),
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
        let v = g.add_vsource(1.0);
        g.attach(&v, &[&n1, &gnd]).unwrap();
        assert!(
            g.register_dc_sweep(&v, start, stop, step,0).is_err(),
            "accepted ({}, {}, {})",
            start,
            stop,
            step
        );
    }
}

#[test]
fn register_non_naive_sweeps_rejected_simulate() {
    let (mut g, gnd, n1) = base();
    let n2 = g.add_node();
    let sensor = g.add_currentsensor();
    let vcvs = g.add_vcvsource(&n1, &gnd, 2.0);
    let vccs = g.add_vccsource(&n1, &gnd, 0.1);
    let ccvs = g.add_ccvsource(&sensor, 10.0);
    let cccs = g.add_cccsource(&sensor, 2.0);

    g.attach(&sensor, &[&n1, &gnd]).unwrap();
    g.attach(&vcvs, &[&n2, &gnd]).unwrap();
    g.attach(&vccs, &[&n2, &gnd]).unwrap();
    g.attach(&ccvs, &[&n2, &gnd]).unwrap();
    g.attach(&cccs, &[&n2, &gnd]).unwrap();

    g.register_dc_sweep(&vcvs, 1.0, 5.0, 1.0,0).unwrap();

    // check if fails
    let sp = Spice::new(&NGSPICE.to_string(), &TEMP.to_string());
    let res = sp.simulate(
        &g,
        NaiveDCConfig {
            mode: SpiceCompilationMode::DCSweep,
            simulation_timeout: 5000,
            clean_temp: false,
        },
    );
      match res {
        Err(_) => assert!(true),
        Ok(_) => panic!("expected the simulation to be refused"),
    }
}

#[test]
fn register_valid_resistor_sweep_is_accepted() {
    let (mut g, gnd, n1) = base();
    let r = g.add_resistor(1000.0);
    g.attach(&r, &[&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(&r, 1000.0, 5000.0, 1000.0,0).is_ok());
}

#[test]
fn register_negative_voltages_are_legal_for_a_voltage_source() {
    let (mut g, gnd, n1) = base();
    let v = g.add_vsource(1.0);
    g.attach(&v, &[&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(&v, -5.0, 5.0, 1.0,0).is_ok());
}

#[test]
fn register_current_source_including_zero_is_accepted() {
    let (mut g, gnd, n1) = base();
    let i = g.add_isource(0.0);
    g.attach(&i, &[&gnd, &n1]).unwrap();
    assert!(g.register_dc_sweep(&i, 0.0, 100.0, 10.0,0).is_ok());
}

#[test]
fn register_descending_sweep_is_accepted() {
    let (mut g, gnd, n1) = base();
    let v = g.add_vsource(1.0);
    g.attach(&v, &[&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(&v, 5.0, 0.0, -1.0,0).is_ok());
}

#[test]
fn register_second_registration_is_rejected() {
    let (mut g, gnd, n1) = base();
    let r = g.add_resistor(1000.0);
    g.attach(&r, &[&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(&r, 1000.0, 5000.0, 1000.0,0).is_ok());
    assert!(g.register_dc_sweep(&r, 1000.0, 5000.0, 1000.0,0).is_err());
}

#[test]
fn register_rejected_attempt_does_not_use_up_the_slot() {
    let (mut g, gnd, n1) = base();
    let r = g.add_resistor(1000.0);
    g.attach(&r, &[&n1, &gnd]).unwrap();
    assert!(g.register_dc_sweep(&r, 0.0, 5000.0, 1000.0,0).is_err());
    assert!(g.register_dc_sweep(&r, 1000.0, 5000.0, 1000.0,0).is_ok());
}

// ===========================================================================
// end to end: sweep a source
// ===========================================================================

#[test]
fn e2e_vin_sweep_ascending() {
    check_divider(Target::Vin, 0.0, 5.0, 1.0);
}

#[test]
fn e2e_vin_sweep_descending() {
    check_divider(Target::Vin, 5.0, 0.0, -1.0);
}

#[test]
fn e2e_vin_sweep_through_negative_voltages() {
    check_divider(Target::Vin, -5.0, 5.0, 1.0);
}

#[test]
fn e2e_vin_sweep_fractional_step_has_eleven_points() {
    check_divider(Target::Vin, 0.0, 1.0, 0.1);
}

// ===========================================================================
// end to end: sweep a resistor
// ===========================================================================

#[test]
fn e2e_r1_sweep_ascending() {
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
    node: Arc<Node>,
    r: Arc<Resistor>,
    src: Arc<CurrentSource>,
}

fn current_into_resistor(start: f64, stop: f64, step: f64) -> ICase {
    let mut g = Graph::new("current sweep");
    let gnd = g.add_node();
    let n1 = g.add_node();
    let r = g.add_resistor(10.0);
    let i1 = g.add_isource(0.0);

    g.attach(&r, &[&n1, &gnd]).unwrap();
    g.attach(&i1, &[&gnd, &n1]).unwrap();
    g.set_gnd_node(&gnd);
    g.register_dc_sweep(&i1, start, stop, step,0).unwrap();

    ICase {
        g,
        node: n1,
        r,
        src: i1,
    }
}

#[test]
fn e2e_swept_current_source_reports_the_axis_not_its_creation_value() {
    let c = current_into_resistor(0.0, 100.0, 10.0);
    let r = run_dc(&c.g);
    let axis = r.get_sweep_axis();
    assert_eq!(axis.len(), 11);

    for k in 0..axis.len() {
        let x = axis[k];
        assert_close(&format!("axis[{}]", k), x, 10.0 * k as f64);

        let v = r.get_node_voltage(&c.node, k).unwrap();
        let at = |what: &str| format!("{} at step {} (x = {})", what, k, x);

        let r_t1 = r.get_terminal_current(&c.r, 0, k).unwrap();
        let r_t2 = r.get_terminal_current(&c.r, 1, k).unwrap();
        let i1_t1 = r.get_terminal_current(&c.src, 0, k).unwrap();
        let i1_t2 = r.get_terminal_current(&c.src, 1, k).unwrap();

        assert_close(&at("V(n1)"), v, 10.0 * x);
        assert_close(&at("R  t1"), r_t1, x);
        assert_close(&at("R  t2"), r_t2, -x);
        assert_close(&at("I1 t1"), i1_t1, x);
        assert_close(&at("I1 t2"), i1_t2, -x);

        assert_close(&at("KCL n1"), i1_t2 + r_t1, 0.0);
        assert_close(&at("KCL gnd"), i1_t1 + r_t2, 0.0);
    }
}

#[test]
fn e2e_fixed_current_source_repeats_its_value_for_every_step() {
    let mut g = Graph::new("fixed and swept");
    let gnd = g.add_node();
    let n1 = g.add_node();
    let r = g.add_resistor(10.0);
    let i1 = g.add_isource(0.0);
    let i2 = g.add_isource(1.0);

    g.attach(&r, &[&n1, &gnd]).unwrap();
    g.attach(&i1, &[&gnd, &n1]).unwrap();
    g.attach(&i2, &[&gnd, &n1]).unwrap();
    g.set_gnd_node(&gnd);
    g.register_dc_sweep(&i1, 0.0, 40.0, 10.0,0).unwrap();

    let res = run_dc(&g);
    let axis = res.get_sweep_axis();
    assert_eq!(axis.len(), 5);

    for k in 0..axis.len() {
        let x = axis[k];
        let total = x + 1.0;
        let at = |what: &str| format!("{} at step {} (x = {})", what, k, x);

        assert_close(&at("V(n1)"), res.get_node_voltage(&n1, k).unwrap(), 10.0 * total);
        assert_close(&at("I2 t1 (fixed)"), res.get_terminal_current(&i2, 0, k).unwrap(), 1.0);
        assert_close(&at("I2 t2 (fixed)"), res.get_terminal_current(&i2, 1, k).unwrap(), -1.0);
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

    let mut other_g = Graph::new("other");
    let foreign_r = other_g.add_resistor(10.0);
    let foreign_n = other_g.add_node();

    assert!(r.get_node_voltage(&c.mid, n).is_err());
    assert!(r.get_node_voltage(&c.mid, n + 1).is_err());
    assert!(r.get_node_voltage(&c.mid, usize::MAX).is_err());
    assert!(r.get_node_voltage(&foreign_n, 0).is_err());

    assert!(r.get_terminal_current(&c.r1, 2, 0).is_err());
    assert!(r.get_terminal_current(&c.r1, 3, 0).is_err());
    assert!(r.get_terminal_current(&c.r1, 0, n).is_err());
    assert!(r.get_terminal_current(&c.r1, 0, n + 1).is_err());
    assert!(r.get_terminal_current(&c.r1, 0, usize::MAX).is_err());
    assert!(r.get_terminal_current(&foreign_r, 0, 0).is_err());

    assert!(r.get_node_voltage(&c.mid, n - 1).is_ok());

    println!("{}" , n);
    assert!(r.get_terminal_current(&c.r1, 1, n - 1).is_ok());
}