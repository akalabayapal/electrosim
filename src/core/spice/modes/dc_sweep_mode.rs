use std::{collections::HashMap, rc::Rc};

use crate::{
    core::{
       spice::{modes::helpers::*, reader::{Variable, VariableType}},
    }, graph::elements::{Element, Graph, Node},
};

pub struct DCSweepResult {
    node_voltages: HashMap<String, Vec<f64>>,          // node.uid_name -> volts per step
    terminal_currents: HashMap<String, Vec<Vec<f64>>>, // element.name -> amps into each terminal per step
    dc_sweep_values: Vec<f64>,                         // value of sweep axis at each step
    gnd_uid: String,                                   // graph's ground node uid_name
    compile_uid: String,                               // which compile produced this
}

// raw parsing implementation
impl DCSweepResult {
    pub fn from_raw(
        raw: HashMap<String, Variable>,
        graph: &Graph,
        compile_uid: String,
    ) -> Result<DCSweepResult, SimError> {
        let mut nv: HashMap<String, Vec<f64>> = HashMap::new();
        let mut terminal_curr: HashMap<String, Vec<Vec<f64>>> = HashMap::new();
        let mut dc_sweep_axis_val: Vec<f64> = Vec::new();

        // Handles independent elements whose current does not depend on raw output;
        // if one of them is swept, its entry is overwritten below.
        handle_independent_of_raw_terminal_currents(graph, &raw, &mut terminal_curr)?;

        for (key, value) in raw.iter() {
            if value.values.is_empty() {
                return Err(SimError::RuntimeParseError(format!(
                    "Can not parse the raw dataframe as the variable : {} has no value, hence this \
                     is probably a malfunctioning result.",
                    key
                )));
            }

            if value.data_type == VariableType::Voltage {
                handle_voltage_variable(graph, &mut nv, key, value, &mut dc_sweep_axis_val, true)?;
            } else if value.data_type == VariableType::Current {
                handle_current_variable(
                    graph,
                    &raw,
                    key,
                    &mut terminal_curr,
                    &mut dc_sweep_axis_val,
                    true,
                )?;
            } else if value.data_type == VariableType::Other && value.name.ends_with("SWEEP") {
                dc_sweep_axis_val = value.values.clone();
            }
        }

        let gnd = graph.gnd_node.as_ref().ok_or_else(|| {
            SimError::RuntimeParseError("Graph has no ground node configured.".to_string())
        })?;

        nv.entry(gnd.uid_name.clone())
            .or_insert_with(|| vec![0.0; dc_sweep_axis_val.len()]);

        Ok(DCSweepResult {
            node_voltages: nv,
            terminal_currents: terminal_curr,
            dc_sweep_values: dc_sweep_axis_val,
            gnd_uid: gnd.uid_name.clone(),
            compile_uid,
        })
    }
}

// public query API
impl DCSweepResult {
    pub fn get_node_voltage(&self, node: &Rc<Node>, step: usize) -> Result<f64, QueryError> {
        if let Some(voltages) = self.node_voltages.get(&node.uid_name) {
            if step == 0 || step > voltages.len() {
                return Err(QueryError::FetchIndexOutOfRangeError(format!(
                    "The given step : {} is not found in result dataframe",
                    step
                )));
            }
            return Ok(voltages[step - 1]);
        }

        Err(QueryError::NodeNotFoundError(format!(
            "The given node : {} (uid: {}) is not found in result dataframe",
            node.name, node.uid_name
        )))
    }

    pub fn get_terminal_current<E: Element + 'static>(
        &self,
        element: &Rc<E>,
        terminal_index: usize,
        step: usize,
    ) -> Result<f64, QueryError> {

 
        if terminal_index == 0 {
            return Err(QueryError::FetchIndexOutOfRangeError(
                "The index must be greater than or equal to 1".to_string(),
            ));
        }

        println!("{:?}",self.terminal_currents);

        if let Some(current) = self.terminal_currents.get(&element.core().uid_name) {
            if current.len() == 1 {
                if step == 0 || step > self.dc_sweep_values.len() {
                    return Err(QueryError::FetchIndexOutOfRangeError(format!(
                        "The given step : {} is not found in result dataframe",
                        step
                    )));
                }
                if terminal_index > current[0].len() {
                    return Err(QueryError::FetchIndexOutOfRangeError(format!(
                        "Can not fetch the current of terminal index : {} in an element of {} terminals",
                        terminal_index,
                        current[0].len()
                    )));
                }

                return Ok(current[0][terminal_index - 1]);
            }

            if step == 0 || step > current.len() {
                return Err(QueryError::FetchIndexOutOfRangeError(format!(
                    "The given step : {} is not found in result dataframe",
                    step
                )));
            }

            if terminal_index > current[step - 1].len() {
                return Err(QueryError::FetchIndexOutOfRangeError(format!(
                    "Can not fetch the current of terminal index : {} in an element of {} terminals",
                    terminal_index,
                    current[step - 1].len()
                )));
            }


            return Ok(current[step - 1][terminal_index - 1]);
        }

  
        Err(QueryError::ElementNotFoundError(format!(
            "The given element : {} is not found in result dataframe.",
            element.name()
        )))
    }

    pub fn get_sweep_axis(&self) -> &Vec<f64> {
        &self.dc_sweep_values
    }

    pub fn get_variable_count(&self) -> usize {
        self.node_voltages.len() + self.terminal_currents.len()
    }
}