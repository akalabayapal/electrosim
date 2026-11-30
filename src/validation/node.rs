// Component level validations

use std::collections::HashSet;

use std::f32::consts::E;
use std::hash::Hash;

use std::rc::Rc;

use ordered_float::OrderedFloat;

use crate::graph::elements::{ElementType, Graph, Node};
use  crate::validation::validation_return::{BaseReturnValidation, ErrorType};

pub fn validate_gnd_node(graph : &Graph) -> BaseReturnValidation {

    // There must be atleast one node with GND volatages
    if graph.gnd_node.is_none() {
        return  BaseReturnValidation { 
            is_error: true, 
            error_type: Some(ErrorType::WiringIssue),
            error_msg: Some("The graph do not contains a GND reference . Please add a GND node using set_gnd() function.".to_string())
    };
    }

 return BaseReturnValidation { is_error: false, error_type: None, error_msg: None } ;  
}

pub fn validate_node_existance(graph: &Graph) -> Vec<BaseReturnValidation> {
    let mut issues = Vec::new();

    for element in &graph.elements {
        for node in element.core().nodes.borrow().iter() {
            if !graph.nodes.iter().any(|n| Rc::ptr_eq(n, node)) {
                issues.push(BaseReturnValidation {
                    is_error: true,
                    error_type: Some(ErrorType::NodalIssue),
                    error_msg: Some(format!(
                        "Element {} is attached to node {}, which does not belong to this graph.",
                        element.name(), node.name
                    )),
                });
            }
        }
    }
    issues
}


pub fn get_dangling_nodes(graph: &Graph) -> Vec<BaseReturnValidation> {
    let mut issues = Vec::new();

    for node in &graph.nodes {
        // ground is allowed to have few elements, so skip it
        if let Some(gnd) = &graph.gnd_node {
            if Rc::ptr_eq(gnd, node) {
                continue;
            }
        }

        let n = node.elements.borrow().len();
        if n < 2 {
            let msg = if n == 0 {
                format!("Node {} has no elements attached. It is not part of the circuit.", node.name)
            } else {
                format!("Node {} has only one element attached, so no current can flow through it. Check for a missing connection.", node.name)
            };

            issues.push(BaseReturnValidation {
                is_error: false,                       // legal, but probably a mistake
                error_type: Some(ErrorType::Warning),
                error_msg: Some(msg),
            });
        }
    }
    issues
}

pub fn get_unused_elements(graph: &Graph) -> Vec<BaseReturnValidation> {
    let mut issues = Vec::new();

    for element in &graph.elements {
        if element.core().nodes.borrow().is_empty() {
            issues.push(BaseReturnValidation {
                is_error: true,                        // cannot be written to a netlist
                error_type: Some(ErrorType::WiringIssue),
                error_msg: Some(format!(
                    "Element {} is not attached to any nodes. Attach it with attach(), or remove it.",
                    element.name()
                )),
            });
        }
    }
    issues
}


// Group the node validations into one
pub fn validate_node_wiring(graph : &Graph) -> Vec<BaseReturnValidation> {

    let mut issues : Vec<BaseReturnValidation> = Vec::new();

    // 1. GND node validation
    let gnd_v  = validate_gnd_node(graph);
    let mut get_node_exist_val = validate_node_existance(graph);
    let mut dg_nodes = get_dangling_nodes(graph);
    let mut get_unused_ele = get_unused_elements(graph);

    if gnd_v.is_error { issues.push(gnd_v); }

    issues.append(&mut get_node_exist_val);
    issues.append(&mut dg_nodes);
    issues.append(&mut get_unused_ele);
    


    return issues;
}