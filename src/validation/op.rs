pub mod op_special;


// This runs the complete validation chain for the .op mode of simulation

use crate::{graph::{self, elements::Graph}, validation::{component_validation::{validate_all_elements, validate_basic_ele}, node_validation::{self, validate_node_wiring}, op::op_special::op_specific_validation_checks, validation_return::{BaseReturnValidation, ErrorType}
}};

fn has_errors(issues: &[BaseReturnValidation]) -> bool {
    issues.iter().any(|i| i.is_error)
}

pub fn run_validation_dc(graph: &Graph,is_sweep : bool) -> Result<Vec<BaseReturnValidation>, Vec<BaseReturnValidation>> {
    let mut issues = Vec::new();


    // first check if the op dont hv any sweep else add it to issue
    if !graph.get_sweep().is_none() && is_sweep == false {

        issues.push(BaseReturnValidation { is_error: true, 
            error_msg: Some("OP must not have any registered DC sweep present please remove the sweep from OP graph.OR use DCSweep mode".to_string()),
             error_type: Some(ErrorType::SetupIssue) });

    }

    if is_sweep && graph.get_sweep().is_none() {

         issues.push(BaseReturnValidation { is_error: true, 
            error_msg: Some("DCSweep mode must have a registered DC sweep registered please add the sweep in the graph.OR use OP mode".to_string()),
             error_type: Some(ErrorType::SetupIssue) });

    }

    // stage 1: structure (is the graph even well formed?)
    issues.extend(validate_all_elements(graph));
    issues.extend(validate_node_wiring(graph));

    // gate: graph-walk checks are meaningless on a broken graph
    if has_errors(&issues) {
        return Err(issues);
    }

    // stage 2: circuit behaviour at .op mode
    issues.extend(op_specific_validation_checks(graph));

    if has_errors(&issues) {
        Err(issues)          // errors, plus any warnings found so far
    } else {
        Ok(issues)           // no errors: the list holds only warnings (maybe empty)
    }
}