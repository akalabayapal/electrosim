// This stores the errors for the circuit

pub enum ErrorType {
    SetupIssue,
    WiringIssue,
    NodalIssue,
    Warning
}


// Returns what to return after validation
pub struct BaseReturnValidation {

    pub is_error : bool,
    pub error_type : Option<ErrorType>,
    pub error_msg : Option<String>
}