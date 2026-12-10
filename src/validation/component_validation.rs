use std::collections::HashSet;

// Component level validations
use std::sync::Arc;

use ordered_float::OrderedFloat;

use crate::graph;
use crate::graph::elements::{Element, ElementCore, ElementType, Graph, Node};
use  crate::validation::validation_return::{BaseReturnValidation, ErrorType};

pub fn validate_basic_ele(ele : &Arc<dyn Element>) -> Vec<BaseReturnValidation>
{

    let mut issues: Vec<BaseReturnValidation> = Vec::new(); 


    // make the dispatcher validation for the type check
    let (neg_allowed,zero_allowed , value_type) =  ele.allow_value();

    // Type checks
    if !neg_allowed && ele.value() < 0.0 {

         issues.push(BaseReturnValidation{
            is_error : true,
            error_type : Some(ErrorType::SetupIssue),
            error_msg : Some(format!("The value of element:{} must not be negetive. 
            Please check initation line for the element for the value.",ele.name() ))
        });

    }

    if !zero_allowed && ele.value() == 0.0 {

        issues.push(BaseReturnValidation{
            is_error : true,
            error_type : Some(ErrorType::SetupIssue),
            error_msg : Some(format!("The value of element:{} must not be zero. 
            Please check initation line for the element for the value.",ele.name() ))
        });
    }

    

    if !ele.value().is_finite() {
        
        issues.push(BaseReturnValidation{
            is_error : true,
            error_type : Some(ErrorType::SetupIssue),
            error_msg : Some(format!("The value of element:{} must be finite and not NaN or infinite. 
            Please check initation line for the element for the value.",ele.name() ))

        });
    }

    // changed from != 2 making validation element agonistic
    if  ele.core().nodes.borrow().len() != ele.terminal_count() {
        
         issues.push(BaseReturnValidation{
            is_error : true,
            error_type : Some(ErrorType::WiringIssue),
            error_msg : Some(format!("The number of nodes of element:{} must always be {}. Current number of nodes: {}.
            Please Check for attach() functions for this element.", 
            ele.name(),ele.terminal_count(),ele.core().nodes.borrow().len()).to_string())

        });
    }

    return issues;
}

pub fn validate_all_elements(graph : &Graph) -> Vec<BaseReturnValidation> {

    let mut issue:Vec<BaseReturnValidation> = Vec::new();

    for ele in graph.elements.iter(){
        issue.append(&mut validate_basic_ele(ele));
        issue.extend(ele.validation_extra(graph));
    }


    return issue;
}


