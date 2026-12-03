use std::{collections::HashMap, rc::Rc};
use crate::{core::{modes::helpers::*, spice::reader::{Variable, VariableType}}, graph::{self, elements::{DcBehavior, Element, ElementType, Graph}}};


pub struct DCSweepResult {
    node_voltages: HashMap<String, Vec<f64>>, // "N1" -> volts
    terminal_currents: HashMap<String, Vec<Vec<f64>>>, // ("R0", 0) -> amps into terminal 0
    dc_sweep_values : Vec<f64>, // this contains the value of sweep axis
    gnd_name: String,                         // graph's ground node name
    compile_uid: String,                      // which compile produced this
}

    
// raw parsing implementation
impl DCSweepResult {
    pub fn from_raw( raw: HashMap<String, Variable>,graph: &Graph,compile_uid: String) -> Result<DCSweepResult, SimError> {

        // nv : Node voltages are stored here
        let mut nv: HashMap<String, Vec<f64>> = HashMap::new();

        // Terminal currents are stored here
        let mut terminal_curr: HashMap<String, Vec<Vec<f64>>> = HashMap::new();

        // Storing the GND nodes name
        let mut gnd_name = "".to_string();

        let mut dc_sweep_axis_val : Vec<f64> = Vec::new();

        // Handles the independent elements whose current is not dependent on raw
        // Later in case of sweeps it is replaced with sweep values
        handle_independent_of_raw_terminal_currents(graph, &raw, &mut terminal_curr)?;

    
        for (key, value) in raw.iter() {


            // 1. If no value is present
            if value.values.len() == 0 {
                return Err(SimError::RuntimeParseError(format!(
                    "Can not parse the raw dataframe as the variable : {} has no value , hence this
                is probably a malfunctioning result.",
                    key
                )));
            }

            // Insert the node voltage . This is very straightforward
            if value.data_type == VariableType::Voltage {

                match handle_voltage_variable(graph, &mut nv, key, value,&mut dc_sweep_axis_val,true) { 
                    Ok(expect_gnd) => {}
                    Err(err) => {
                        return Err(err);
                    }
                }

            } 
            else if value.data_type == VariableType::Current {

                handle_current_variable(graph, &raw, key, &mut terminal_curr , &mut dc_sweep_axis_val,true)?;
            }

            else if value.data_type == VariableType::Other && value.name.ends_with("SWEEP") {
                dc_sweep_axis_val = value.values.clone();
            }

        }

        gnd_name = graph.gnd_node.as_ref().unwrap().name.to_string();
       
       
        return Ok(DCSweepResult {
            node_voltages: nv,
            terminal_currents: terminal_curr,
            gnd_name : gnd_name,
            dc_sweep_values : dc_sweep_axis_val,
            compile_uid,
        });
    }
}

// methods this is kept separate as this are to be used by api
impl DCSweepResult {

     pub fn get_node_voltage(&self, node_name: &String, step: usize) -> Result<f64, QueryError> {

        if &self.gnd_name == node_name {
            
            return Ok(0.0);
        }
        if self.node_voltages.contains_key(node_name) {
            if self.node_voltages.get(node_name).unwrap().len() < step || step <= 0 {
                return Err(QueryError::NodeNotFoundError(format!(
                    "The given step : {} is not found in result dataframe",
                    step
                )));
            }
            return Ok(self.node_voltages.get(node_name).unwrap()[step - 1].clone());
        }

        return Err(QueryError::NodeNotFoundError(format!(
            "The given node : {} is not found in result dataframe",
            node_name
        )));
    }

    pub fn get_terminal_current( &self, element_name : &String, terminal_index: usize, step: usize) -> Result<f64, QueryError> {


        if terminal_index <= 0 {
            return Err(QueryError::FetchIndexOutOfRangeError(
                "The index must be greater than equal to 1".to_string(),
            ));
        }



        // check if the element at all exists
        if self.terminal_currents.contains_key(element_name) {

            

            // also check if the terminal index is inside the allowed ports
            if let Some(current) = self.terminal_currents.get(element_name) {

                    
                if current.len() == 1 {
                    if step > self.dc_sweep_values.len() {

                        return Err(QueryError::NodeNotFoundError(format!(
                        "The given step : {} is not found in result dataframe",
                        step
                    )));

                    }

                    return Ok(current[0][terminal_index - 1].clone());
                }
                
                if current.len() < step || terminal_index > current[0].len() || step <= 0 {

                    return Err(QueryError::NodeNotFoundError(format!(
                        "The given step : {} is not found in result dataframe",
                        step
                    )));
                }


                return Ok(current[step - 1][terminal_index - 1].clone());
            } 
            
            else {

                return Err(QueryError::FetchIndexOutOfRangeError(format!(
                    "Can not fetch the current of terminal index : {} in a 
                element of {} terminals",
                    terminal_index - 1,
                    self.terminal_currents.get(element_name).unwrap().len()
                )));


            }
        }

        return Err(QueryError::ElementNotFoundError(format!(
            "The given element : {} is not found in result dataframe.",
            element_name
        )));


    }

    pub fn get_sweep_axis(&self) -> &Vec<f64> {
        return &self.dc_sweep_values;
    }

    pub fn get_variable_count(&self) -> usize {
        return self.node_voltages.len() + self.terminal_currents.len();
    }

}

