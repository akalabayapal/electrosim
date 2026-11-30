
/*
1 . Every node needs to somehow reach to the GND via some path
*/
use crate::{graph::elements::{ElementType, Graph, Node}, validation::{helper::union_find, node_validation, validation_return::{BaseReturnValidation, ErrorType::{self, WiringIssue}}}};
use crate::validation::helper::{bfs::bfs_graph , union_find::Union};

fn kind_name(t: &ElementType) -> &'static str {
    match t {
        ElementType::Resistor => "resistor",
        ElementType::Capacitor => "capacitor",
        ElementType::Inductor => "inductor",
        ElementType::VoltageSource => "voltage source",
    }
}

pub fn validate_node_gnd_connection(graph: &Graph) -> Vec<BaseReturnValidation> {
    let mut issues = Vec::new();

    // No ground: validate_gnd_node reports that. Nothing to search from here.
    let Some(root_node) = &graph.gnd_node else {
        return issues;
    };

    let visited = bfs_graph(graph, root_node);

    // make a union also
    let mut union = Union::new();

    for node in graph.nodes.iter() {
        if visited.contains(&node.name) {
            continue;
        }

        // add it to union also
        union.add_node(&node.name);

        let elements = node.elements.borrow();

        // A node with nothing attached is reported by get_dangling_nodes.
        // Skipping it here avoids two messages for one mistake.
        if elements.is_empty() {
            continue;
        }

        let attached: Vec<String> = elements
            .iter()
            .map(|e| format!("{} ({})", e.name(), kind_name(&e.kind())))
            .collect();

        let caps: Vec<String> = elements
            .iter()
            .filter(|e| e.kind() == ElementType::Capacitor)
            .map(|e| e.name().to_string())
            .collect();

        let mut msg = format!(
            "Node {} has no DC path to ground. Elements on it: {}. ",
            node.name,
            attached.join(", ")
        );

        if !caps.is_empty() {
            msg.push_str(&format!(
                "Capacitor(s) {} are open circuits at DC, so they do not count as a path. ",
                caps.join(", ")
            ));
        }

        msg.push_str(&format!(
            "Without a DC path, the voltage of node {0} is undefined. \
             Fix: add a resistor from {0} (or from a node connected to it through \
             resistors or inductors) to ground. If {0} is meant to be AC-coupled, \
             it still needs a DC bias path to ground.",
            node.name
        ));

        issues.push(BaseReturnValidation {
            is_error: true,
            error_type: Some(ErrorType::WiringIssue),
            error_msg: Some(msg),
        });
    }

    issues
}

pub fn validate_lv_loop_connection(graph: &Graph) -> Vec<BaseReturnValidation> {
    let mut disjoint_s = Union::new();
    let mut issues: Vec<BaseReturnValidation> = Vec::new();

    // every node starts in its own group
    for node in graph.nodes.iter() {
        disjoint_s.add_node(&node.name);
    }

    for ele in graph.elements.iter() {
        // only forcers take part: inductor (0 V at DC) and voltage source
        if !matches!(ele.kind(), ElementType::Inductor | ElementType::VoltageSource) {
            continue;
        }

        let nodes = ele.core().nodes.borrow();

        // never panic on bad input: unattached elements are reported by another check
        if nodes.len() != 2 {
            continue;
        }

        let node_1_name = &nodes[0].name;
        let node_2_name = &nodes[1].name;

        match disjoint_s.union(node_1_name, node_2_name) {
            // merged two separate groups: no loop
            Ok(true) => {}

            // already in the same group: this element closes a loop
            Ok(false) => {
                let kind = if ele.kind() == ElementType::Inductor {
                    "inductor"
                } else {
                    "voltage source"
                };
                issues.push(BaseReturnValidation {
                    is_error: true,
                    error_type: Some(ErrorType::WiringIssue),
                    error_msg: Some(format!(
                        "Element {} ({}) closes a loop of voltage sources and inductors \
                         between nodes {} and {}. At DC an inductor acts as a 0 V source, \
                         so this loop is contradictory or has undetermined current. \
                         Put a resistor in series in the loop.",
                        ele.name(), kind, node_1_name, node_2_name
                    )),
                });
            }

            // unknown node name: not a loop, so don't report one.
            // validate_node_existance reports this case, so it must run first in compile.
            Err(_) => continue,
        }
    }

    issues
}


pub fn op_specific_validation_checks(graph: &Graph) -> Vec<BaseReturnValidation> {

    let mut node_gnd_path_problems = validate_node_gnd_connection(graph);
    let mut lv_loop_connection = validate_lv_loop_connection(graph);

    node_gnd_path_problems.append(&mut lv_loop_connection);

    return node_gnd_path_problems;
}