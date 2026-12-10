// Component level validations

use std::collections::{HashMap, HashSet};

use std::f32::consts::E;
use std::hash::Hash;

use std::sync::Arc;

use ordered_float::OrderedFloat;

use crate::graph::elements::{ElementType, Graph, Node};
use  crate::validation::validation_return::{BaseReturnValidation, ErrorType};

pub fn validate_gnd_node(graph : &Graph) -> BaseReturnValidation {

    // There must be atleast one node with GND volatages
    if graph.gnd_node.is_none() {
        return  BaseReturnValidation { 
            is_error: true, 
            error_type: Some(ErrorType::WiringIssue),
            error_msg: Some("The graph do not contains a GND reference. 
            Without GND reference simulator can not calculate node volatages. 
            Please add a GND node using set_gnd() function.".to_string())
    };
    }

 return BaseReturnValidation { is_error: false, error_type: None, error_msg: None } ;  
}

pub fn validate_node_existance_and_unused_elements(graph: &Graph) -> Vec<BaseReturnValidation> {
    let mut issues = Vec::new();

    // Complexity reduced from O(nm^2) to O(nm) .
    // Checking this at attach() makes the order of initation matter that this lib don't want
    // Also it will increase error rate of LLM agents. and making node definations harder to maintain across modules.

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
            continue; // no need of loop as no node exists...
        }
        for node in element.core().nodes.borrow().iter() {

            if !graph.node_exists(&node.uid_name)
            {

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
            if Arc::ptr_eq(gnd, node) {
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




// Group the node validations into one
pub fn validate_node_wiring(graph : &Graph) -> Vec<BaseReturnValidation> {

    let mut issues : Vec<BaseReturnValidation> = Vec::new();

    // 1. GND node validation
    // The element_unused(Error) and validate_node_existance(Error) is merged
    let gnd_v  = validate_gnd_node(graph);
    let mut get_node_exist_val = validate_node_existance_and_unused_elements(graph);
    let mut dg_nodes = get_dangling_nodes(graph);


    if gnd_v.is_error { issues.push(gnd_v); }

    issues.append(&mut get_node_exist_val);
    issues.append(&mut dg_nodes);

    


    return issues;
}