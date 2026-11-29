// This stores the errors for the circuit


#[derive(Debug, Clone, PartialEq)]
pub enum ErrorType {
    SetupIssue,
    WiringIssue,
    NodalIssue,
    Warning,
    NoValidOperatingFunction
}

#[derive(Debug, Clone)]
pub struct BaseReturnValidation {
    pub is_error: bool,
    pub error_type: Option<ErrorType>,
    pub error_msg: Option<String>,
}



impl BaseReturnValidation {

    pub  fn print_issues(issues: &[BaseReturnValidation]){
    let errors: Vec<_> = issues.iter().filter(|i| i.is_error).collect();
    let warnings: Vec<_> = issues.iter().filter(|i| !i.is_error).collect();

    println!(
        "---- validation: {} error(s), {} warning(s) ----",
        errors.len(),
        warnings.len()
    );

    for (i, e) in errors.iter().enumerate() {
        println!(
            "[ERROR {}] ({:?}) {}",
            i + 1,
            e.error_type,
            e.error_msg.as_deref().unwrap_or("<no message>")
        );
    }
    for (i, w) in warnings.iter().enumerate() {
        println!(
            "[WARN  {}] ({:?}) {}",
            i + 1,
            w.error_type,
            w.error_msg.as_deref().unwrap_or("<no message>")
        );
    }
}
}