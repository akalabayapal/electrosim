use std::collections::HashSet;

// Component level validations
use std::rc::Rc;

use ordered_float::OrderedFloat;

use crate::graph;
use crate::graph::elements::{Element, ElementCore, ElementType, Graph, Node};
use  crate::validation::validation_return::{BaseReturnValidation, ErrorType};

pub fn validate_basic_ele(ele : &Rc<dyn Element>) -> Vec<BaseReturnValidation>
{

    let mut issues: Vec<BaseReturnValidation> = Vec::new(); 

    if (ele.kind() != ElementType::Resistor && ele.kind() != ElementType::Capacitor && ele.kind()  != ElementType::Inductor) {
        
        issues.push(BaseReturnValidation{
            is_error : true,
            error_type : Some(ErrorType::SetupIssue),
            error_msg : Some("The given element is not a Resistor / Capacitor / Inductor".to_string())

        });

        return issues;
    }

    if ele.value() <= 0.0{
        
        issues.push(BaseReturnValidation{
            is_error : true,
            error_type : Some(ErrorType::SetupIssue),
            error_msg : Some(format!("The value of element : {} must be > 0. Current Value : {}" , ele.name() , ele.value_text() ).to_string())

        });
    }

    if !ele.value().is_finite() {
        
        issues.push(BaseReturnValidation{
            is_error : true,
            error_type : Some(ErrorType::SetupIssue),
            error_msg : Some("The value of element must be finite and not NaN or infinite".to_string())

        });
    }

    if  ele.core().nodes.borrow().len() != 2 {
        
         issues.push(BaseReturnValidation{
            is_error : true,
            error_type : Some(ErrorType::SetupIssue),
            error_msg : Some(format!("The number of nodes of element must always be 2. Current number of nodes: {}", 
            ele.core().nodes.borrow().len()).to_string())

        });
    }

    return issues;
}

pub fn validate_all_elements(graph : &Graph) -> Vec<BaseReturnValidation> {

    let mut issue:Vec<BaseReturnValidation> = Vec::new();

    for ele in graph.elements.iter(){

        if ele.kind() == ElementType::Capacitor || ele.kind() == ElementType::Inductor || ele.kind() == ElementType::Resistor {
        issue.append(&mut validate_basic_ele(ele));
        }
    
    }


    return issue;
}


