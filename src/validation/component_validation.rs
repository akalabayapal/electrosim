// Component level validations
use std::sync::Arc;
use crate::graph::elements::{BadValue, Element, Graph};
use  crate::validation::validation_return::{BaseReturnValidation, ErrorType};

pub fn validate_basic_ele(ele : &Arc<dyn Element>) -> Vec<BaseReturnValidation>
{

    let mut issues: Vec<BaseReturnValidation> = Vec::new(); 


    // make the dispatcher validation for the type check
    let value_issue = ele.verify_and_get_bad_value(&[ele.value()]);

    if value_issue.is_some() {
        for issue in value_issue.unwrap() {

            match issue {
                BadValue::ValueNotFinite(_) => {
                    issues.push(BaseReturnValidation { is_error: true,
                         error_type: Some(ErrorType::SetupIssue), 
                         error_msg: Some(format!("The given value of element : {} ({}) has value which is not finite.", ele.name(),ele.kind_name()))
                         });
                }

                BadValue::ValueZeroOrNegetive(_) => {
                    issues.push(BaseReturnValidation { is_error: true,
                         error_type: Some(ErrorType::SetupIssue), 
                         error_msg: Some(format!("The given value of element : {} ({}) has value which is <= 0 which is not allowed for this element.", ele.name(),ele.kind_name()))
                         });
                }
            }

        }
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


