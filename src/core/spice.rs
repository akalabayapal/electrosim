use core::{error, fmt, time};
use std::{cell::RefCell, collections::HashMap, fs, hash::Hash, path::Path, rc::Rc, time::Duration};
use crate::{core::spice::{compiler::compile_spice_op, executor::execute_spice_netlist, reader::{Variable, VariableType, fetch_real}}, graph::{self, elements::Graph}, validation::{self, node_validation, op::run_validation_op, validation_return::{BaseReturnValidation, ErrorType::{self, Warning}}}};

pub mod compiler;
pub mod executor;
pub mod reader;

pub struct ValidationOKReturn {
    pub is_compiled : bool,
    pub validation_warnings : Vec<BaseReturnValidation>,
    pub compilation_error : Option<String>,
    pub compilation_uid : Option<String>
}


#[derive(Debug)]
pub enum SimError {
    ValidationError(Vec<BaseReturnValidation>),
    SpiceExecutionError(String),
    ParseError(String),
    OpParseError(String)

}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            SimError::ValidationError(issues) => {
                let errors = issues.iter().filter(|i| i.is_error).count();
                BaseReturnValidation::print_issues(issues);
                writeln!(f,"")
                //writeln!(f, "circuit validation failed with {} error(s)", errors)
            }
            SimError::SpiceExecutionError(msg)  => {writeln!(f, "Spice Execution failed with Error: {}",msg)},
            SimError::ParseError(msg)  => writeln!(f, "could not read simulation results due to Error: {}", msg),
            SimError::OpParseError(msg)  => writeln!(f, "could not parse simulation map results due to Error: {}", msg),
        }
    }
}

pub struct SimResult {
    pub warnings : Vec<BaseReturnValidation>,
    pub is_temp_deleted : bool,
    pub result : SimOut
}

// Implementing the SafetyOutput for the Result
pub enum SimOut {
    Op(OpResult)
}

// .op mode result for the ngspice
pub struct OpResult {
    node_voltages: HashMap<String, f64>,               // "N1" -> volts
    terminal_currents: HashMap<String, Vec<f64>>,  // ("R0", 0) -> amps into terminal 0
    gnd_name: String,                                  // graph's ground node name
    compile_uid: String,                               // which compile produced this
}


#[derive(Debug)]
pub enum QueryError {

    NodeNotFoundError(String),
    ElementNotFoundError(String),
    FetchIndexOutOfRangeError(String)
    
    
}

// This is the default parser . 
fn parse_current_name(inp : &String) -> Option<String> {
        
        if let Some( sp ) = inp.split_once("[") {

            // remove the @
            let mut c = sp.0.chars();
            c.next();
            return Some(c.as_str().to_string());

        }
        println!("Failed for : {}",inp);
        return None;
}

// The .op mode Result Frame
impl OpResult {

    pub fn from_raw(raw: HashMap<String, Variable>,graph: &Graph, compile_uid: String) -> Result<OpResult, SimError> {

        let mut nv : HashMap<String, f64> = HashMap::new();
        let mut terminal_curr : HashMap<String, Vec<f64>> = HashMap::new();

        let mut gnd_name = "".to_string();

        for (key,value) in raw.iter(){


            // 1. Check the proper data presense
            if value.values.len() > 1 {
                return Err(SimError::OpParseError(format!("Can not parse the raw dataframe as the variable : {} has more than one 
                data . In op only one data is allowed per variable. This is probably a DC sweep.",key)));
            }

            // 2. If no balue is present
            else if value.values.len() == 0 {
                return Err(SimError::OpParseError(format!("Can not parse the raw dataframe as the variable : {} has no value , hence this
                is probably a malfunctioning result.",key)));
            }

            // Insert the node voltage . This is very straightforward 
            if value.data_type == VariableType::Voltage {
                nv.insert(key.to_string(), value.values[0]);

                // we need to strip the N from the source and get the voltage from 
                let mut c = key.chars();
                c.next(); // skip the first element

                if let Ok(parsed_int) = c.as_str().parse::<usize>() {

                    if graph.nodes.len() < parsed_int  {
                    return Err(SimError::OpParseError(format!("Can not parse the raw dataframe as the node : {}
                     is not defined in the given graph.
                    There might be an result and graph mismatch. Hence parsing is stopped.",key)));
                }

                // search if this is gnd . if gnd fix the gnd value . Unwrapping here is ok as the validation engine has passed it
                if key.to_string() == graph.gnd_node.as_ref().unwrap().name {
                    gnd_name = key.to_string(); // save the name
                }

                }

                else {
                    return Err(SimError::OpParseError(format!("Can not parse the raw dataframe as
                     the node : {} is not a valid node generated by this library.
                    Hence parsing is stopped.",key)));
                }
                
            }

            else if value.data_type == VariableType::Current {

               
                    // current derived name is different for different elements 
                    // if its starts with @ it is artificially saved so cleaning is needed
                    let mut name_ele = key.clone();
                    if key.starts_with("@") {
                        if let Some(parsed ) = parse_current_name(&key) {
                            name_ele = parsed;
                        }
                        else {
                            return Err(SimError::OpParseError(format!("Can not parse the raw dataframe as
                                the element : {} is not a valid element generated by this library.
                                Hence parsing is stopped.",key)));
                        }
                    }

                    // get terminal currents
                    if let Some(ele) = graph.element_by_name(&name_ele) {

                        match ele.terminal_currents(&raw,key) {

                           Ok(curr_vec) => { terminal_curr.insert(name_ele.to_string(),curr_vec ); }

                           Err(err) => { return Err(SimError::OpParseError(format!("Can not extract terminal currents 
                           around element name : {} due to error: {}",name_ele,err)));}
                        }

                    }
                    else  {

                        return Err(SimError::OpParseError(format!("Can not parse the raw dataframe as
                        the variable : {} is not found in graph.",name_ele)));
                        
                    }


            }
        }

        // push the terminal currents for elements do not depndent on the raw current
        for ele_name in graph.elements_current_no_raw().iter(){
            let element = graph.element_by_name(ele_name).unwrap();
            
            match element.terminal_currents(&raw,ele_name) {

                           Ok(curr_vec) => { terminal_curr.insert(ele_name.to_string(),curr_vec ); }

                           Err(err) => { return Err(SimError::OpParseError(format!("Can not extract terminal currents 
                           around element name : {} due to error: {}",ele_name,err)));}
                        }

        }

        return Ok(
            OpResult { node_voltages: nv, 
                terminal_currents: terminal_curr,
                 gnd_name, compile_uid }
        );



    }

    pub fn get_node_voltage(&self , node_name : &String) -> Result<f64,QueryError> {
        if self.node_voltages.contains_key(node_name) {
            return Ok(self.node_voltages.get(node_name).unwrap().clone());
        }

        return  Err(QueryError::NodeNotFoundError(format!("The given node : {} is not found in result dataframe",node_name)));
    }

    pub fn get_terminal_current(&self , element_name : &String , terminal_index : usize) -> Result<f64,QueryError> {

        if terminal_index <= 0 {
            return Err(QueryError::FetchIndexOutOfRangeError("The index must be greater than equal to 1".to_string()));
        }

        

        // check if the element at all exists
        if self.terminal_currents.contains_key(element_name) {

            // also check if the terminal index is inside the allowed ports
            if let Some(current) = self.terminal_currents.get(element_name).unwrap().get(terminal_index-1) {
                return Ok(current.clone());
            }
            else {

                return Err(QueryError::FetchIndexOutOfRangeError(format!("Can not fetch the current of terminal index : {} in a 
                element of {} terminals",terminal_index-1,self.terminal_currents.get(element_name).unwrap().len())))

            }

        }

        


        

        return Err(QueryError::ElementNotFoundError(format!("The given element : {} is not found in result dataframe.",element_name)))

    }

    pub fn get_variable_count(&self) -> usize {
        return self.node_voltages.len() + self.terminal_currents.len();
    }
}

// Stores the config for the spice
pub struct Spice {

    ngspice_exe : String, // Exe path to ngspice
    temp_dir : String, // the directory to dump the netlist

}

pub enum SpiceCompilationMode {
    OP
}

impl Spice  {

    pub fn new(nsgpice_exe : &String , temp_dir : &String) -> Self {
        return Self { ngspice_exe: nsgpice_exe.clone(), temp_dir: temp_dir.clone() };
    }

    pub fn compile(&self, graph : &Graph , mode : SpiceCompilationMode) -> Result<ValidationOKReturn,Vec<BaseReturnValidation>> {

        match mode {
            SpiceCompilationMode::OP => {

                // run op based validation here
                match run_validation_op(graph){
                    Ok(warnings) => {


                        // go for compilation
                        match compile_spice_op(graph, &self.temp_dir) {

                            Ok(uid) => {
                                return Ok(
                                    ValidationOKReturn { is_compiled: true,
                                         validation_warnings: warnings, 
                                         compilation_error: None
                                         , compilation_uid: Some(uid) }
                                );

                            }
                            Err(err)=> {
                                return Ok(
                                    ValidationOKReturn { is_compiled: false, 
                                        validation_warnings: warnings,
                                         compilation_error:Some(err.to_string()), 
                                         compilation_uid: None }
                                );
                            }
                        }

                    }
                    ,
                    Err(error) => {return Err(error);}
                }

            }
        };

        return Err(vec![BaseReturnValidation{
                error_msg : Some("Please provide a proper operating mode option.".to_string()),
                is_error : true,
                error_type : Some(ErrorType::NoValidOperatingFunction)
            }]);

    }


    pub fn execute(&self, uuid : &String , timeout_milis : u64) -> Result<String, String> {

        // check if the uuid file exists or not
        if !Path::new(&self.temp_dir).join(&uuid.to_string()).exists() {
        return Err(format!("Given uuid file:{} does not exists. Please run compilation again and use correct uuid.",uuid));
    }
        


        return execute_spice_netlist(uuid, &self.temp_dir,
             &self.ngspice_exe, &(uuid.to_string()+".raw"),
             Duration::from_millis(timeout_milis));

    }

    pub fn fetch(&self,uuid : &String) -> Result<HashMap<String, Variable>, String> {

        // check if the uuid file exists or not
        if !Path::new(&self.temp_dir).join(&(uuid.to_string()+".raw")).exists() {
        return Err(format!("Given uuid file:{} does not exists. Please run compilation again and use correct uuid.",uuid));
        }
        return fetch_real(&Path::new(&self.temp_dir).join(&(uuid.to_string()+".raw")).to_string_lossy())

    }


    pub fn cleanup(&self,uuid : &String) -> std::io::Result<()> {

        // Clean up both the source file and the .raw file
        
        fs::remove_file(Path::new(&self.temp_dir).join(uuid))?;
        fs::remove_file(Path::new(&self.temp_dir).join(uuid.to_string()+&".raw"))?;
        Ok(())
    }

    pub fn simulate(&self , graph : &Graph , mode :SpiceCompilationMode , timeout_milis : u64 , clean_temp : bool) -> Result<SimResult,SimError> {


        // 0. Compile it to get warnings or give out the error
        let compiled = self.compile(graph, mode).map_err(SimError::ValidationError)?;

        let uid = &compiled.compilation_uid.unwrap_or("<not-found>".to_string());

        // 1. Now we need to execute the netlist to get .raw file
        let execute = self.execute(uid, timeout_milis).map_err(SimError::SpiceExecutionError)?;

        // 2. parse the file into hashmap
        let parse = SimOut::Op(OpResult::from_raw(self.fetch(uid)
        .map_err(SimError::ParseError)?, graph, uid.to_string())?);


        if clean_temp {

            if let Ok(del) = self.cleanup(uid) {

                return Ok(SimResult { warnings: compiled.validation_warnings, is_temp_deleted: true, result: parse });
            }

            return Ok(SimResult { warnings: compiled.validation_warnings, is_temp_deleted: false, result: parse });
        }


        // return the parsed value
        return Ok(SimResult { warnings: compiled.validation_warnings, is_temp_deleted: false, result: parse });


    }



}