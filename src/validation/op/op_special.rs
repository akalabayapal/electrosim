
/*
1 . Every node needs to somehow reach to the GND via some path
*/
use crate::{core::spice::reader::Variable, graph::elements::{DcBehavior, ElementType, Graph, Node}, validation::{helper::union_find, node_validation, validation_return::{BaseReturnValidation, ErrorType::{self, WiringIssue}}}};
use crate::validation::helper::{bfs::bfs_graph , union_find::Union};

use std::{collections::{HashMap, HashSet, VecDeque}, rc::Rc};

// === Following functions groups the islands into one proper message making error more corherent
// This runs bfs for each unknown node which is very expensive then groups them
// We will only run this if number of nodes in less than certain value
// Because for larger networks this will make the simulation slow


fn islands(unreached: &[Rc<Node>]) -> Vec<Vec<Rc<Node>>> {

    // Groups the unreached nodes by running bfs with respect to it

    let in_set: HashSet<String> = unreached.iter().map(|n| n.name.clone()).collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();

    for start in unreached {

        if !seen.insert(start.name.clone()) { continue; } // Ensures same node is not run twice

        // group holds the list of nodes associated with this . Basically the bfs path wrt to 'start' element.
        let mut group = vec![Rc::clone(start)];

        // Classic Queue for the BFS running
        let mut queue = VecDeque::from([Rc::clone(start)]);

        // BFS logic
        while let Some(node) = queue.pop_front() {
            for e in node.elements.borrow().iter() {
                for next in e.core().nodes.borrow().iter() {
                    if in_set.contains(&next.name) && seen.insert(next.name.clone()) {
                        group.push(Rc::clone(next));
                        queue.push_back(Rc::clone(next));
                    }
                }
            }
        }

        // Pushes the island's node to out list(return list)
        out.push(group);
    }

    return out;
}


fn describe_island(island: &[Rc<Node>]) -> BaseReturnValidation {
    let inside: HashSet<&str> = island.iter().map(|n| n.name.as_str()).collect();
    let node_list = island.iter().map(|n| n.name.clone()).collect::<Vec<_>>().join(", ");

    let empty: HashMap<String, Variable> = HashMap::new();
    let mut drawn = 0.0_f64;                 // net current the sources pull OUT of the island
    let mut scale = 0.0_f64;                 // for the zero tolerance
    let mut sources: Vec<String> = Vec::new();
    let mut caps: Vec<String> = Vec::new();
    let mut done: HashSet<String> = HashSet::new();

    for node in island {
        for e in node.elements.borrow().iter() {
            if !done.insert(e.name().to_string()) { continue; }
            match e.dc_behavior() {
                DcBehavior::ForcesCurrent => {
                    if let Ok(cur) = e.terminal_currents(&empty,&e.name().to_string()) {
                        // cur[k] = current into the element at terminal k+1
                        for (k, n) in e.core().nodes.borrow().iter().enumerate() {
                            if inside.contains(n.name.as_str()) { drawn += cur[k]; }
                        }
                        scale = scale.max(cur[0].abs());
                        sources.push(format!("{} ({} A)", e.name(), cur[0]));
                    }
                }
                DcBehavior::Open => caps.push(e.name().to_string()),
                _ => {}
            }
        }
    }

    let tol = 1e-9 * scale.max(1e-12);
    let msg = if sources.is_empty() {
        // no current sources involved: keep your existing capacitor message here
        format!("Nodes {} have no DC path to ground. Capacitor(s) {} are open at DC. \
                 Fix: add a resistor from one of these nodes to ground.", node_list, caps.join(", "))
    } else if drawn.abs() > tol {
        format!(
            "Nodes {} have no DC path to ground, and current source(s) {} {} a net {:.6e} A {} them. \
             Current cannot flow through a capacitor or another current source, so Kirchhoff's current \
             law cannot be satisfied and the circuit has no solution. \
             Fix: give the current a return path (a resistor from one of these nodes to ground), \
             or remove or reconnect one of the sources.",
            node_list, sources.join(", "),
            if drawn > 0.0 { "pull" } else { "push" }, drawn.abs(),
            if drawn > 0.0 { "out of" } else { "into" })
    } else {
        format!(
            "Nodes {} have no DC path to ground. Current source(s) {} balance each other (net 0 A), \
             so a solution exists, but the voltage of these nodes is undetermined: any common offset \
             satisfies the equations. This usually means current sources in series. \
             Fix: add a resistor from one of these nodes to ground.",
            node_list, sources.join(", "))
    };

    BaseReturnValidation {
        is_error: true,
        error_type: Some(ErrorType::WiringIssue),
        error_msg: Some(msg),
    }
}

// ==================== END ============================= //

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
            .map(|e| format!("{} ({})", e.name(), e.kind_name()))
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
                let kind = ele.kind_name();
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