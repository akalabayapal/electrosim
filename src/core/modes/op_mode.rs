use core::fmt;
use std::collections::HashMap;

use crate::{core::{modes::helpers::*, spice::reader::{Variable, VariableType}},
 graph::elements::Graph, validation::validation_return::BaseReturnValidation};

pub struct OpResult {
    pub node_voltages: HashMap<String, Vec<f64>>,          // "N1" -> volts
    pub terminal_currents: HashMap<String, Vec<Vec<f64>>>, // ("R0", 0) -> amps into terminal 0
    pub gnd_name: String,                             // graph's ground node name
    pub compile_uid: String,                          // which compile produced this
}


// The raw parsing
impl OpResult {
    pub fn from_raw( raw: HashMap<String, Variable>,graph: &Graph,compile_uid: String) -> Result<OpResult, SimError> {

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

                match handle_voltage_variable(graph, &mut nv, key, value,&mut dc_sweep_axis_val,false) { 
                    Ok(expect_gnd) => { 
          
                    }
                    Err(err) => {
                        return Err(err);
                    }
                }

            } 
            else if value.data_type == VariableType::Current {

                handle_current_variable(graph, &raw, key, &mut terminal_curr , &mut dc_sweep_axis_val,false)?;
            }
        }

        gnd_name = graph.gnd_node.as_ref().unwrap().name.to_string();
       
       
        return Ok(OpResult {
            node_voltages: nv,
            terminal_currents: terminal_curr,
            gnd_name : gnd_name,
            compile_uid,
        });

    }
}


// methods
impl OpResult {

    pub fn get_node_voltage(&self, node_name: &String) -> Result<f64, QueryError> {
        if self.node_voltages.contains_key(node_name) {
            return Ok(self.node_voltages.get(node_name).unwrap()[0].clone());
        }

        return Err(QueryError::NodeNotFoundError(format!(
            "The given node : {} is not found in result dataframe",
            node_name
        )));
    }

    pub fn get_terminal_current( &self, element_name: &String, terminal_index: usize) -> Result<f64, QueryError> {


        if terminal_index <= 0 {
            return Err(QueryError::FetchIndexOutOfRangeError(
                "The index must be greater than equal to 1".to_string(),
            ));
        }

        // check if the element at all exists
        if self.terminal_currents.contains_key(element_name) {
            // also check if the terminal index is inside the allowed ports
            if let Some(current) = self
                .terminal_currents
                .get(element_name)
                .unwrap()
                .get(0) // Always index 0 as the 0 is the 0th step
            {


                if current.len() < terminal_index {

                    return Err(QueryError::FetchIndexOutOfRangeError(format!(
                    "Can not fetch the current of terminal index : {} in a 
                element of {} terminals",
                    terminal_index - 1,
                    self.terminal_currents.get(element_name).unwrap().len()
                )));

                }
                return Ok(current[terminal_index-1].clone());
            } 
        }

        return Err(QueryError::ElementNotFoundError(format!(
            "The given element : {} is not found in result dataframe.",
            element_name
        )));


    }

    pub fn get_variable_count(&self) -> usize {
        return self.node_voltages.len() + self.terminal_currents.len();
    }

}
