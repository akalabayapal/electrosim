use std::{collections::HashMap, sync::Arc};

use crate::{
    core::{
    
        spice::{reader::{Variable, VariableType},modes::helpers::*}
    },
    graph::elements::{Element, Graph, Node},
};

pub struct OpResult {
    pub node_voltages: HashMap<String, Vec<f64>>,          // node.uid_name -> volts
    pub terminal_currents: HashMap<String, Vec<Vec<f64>>>, // element.name -> amps
    pub gnd_uid: String,                                   // graph's ground node uid_name
    pub compile_uid: String,                               // which compile produced this
}

impl OpResult {
    pub fn from_raw(
        raw: HashMap<String, Variable>,
        graph: &Graph,
        compile_uid: String,
    ) -> Result<OpResult, SimError> {
        let mut nv: HashMap<String, Vec<f64>> = HashMap::new();
        let mut terminal_curr: HashMap<String, Vec<Vec<f64>>> = HashMap::new();
        let mut dc_sweep_axis_val: Vec<f64> = Vec::new();

        handle_independent_of_raw_terminal_currents(graph, &raw, &mut terminal_curr)?;

        for (key, value) in raw.iter() {
            if value.values.is_empty() {
                return Err(SimError::RuntimeParseError(format!(
                    "Can not parse the raw dataframe as the variable : {} has no value, hence this is probably a malfunctioning result.",
                    key
                )));
            }

            if value.data_type == VariableType::Voltage {
                handle_voltage_variable(graph, &mut nv, key, value, &mut dc_sweep_axis_val, false)?;
            } else if value.data_type == VariableType::Current {
                handle_current_variable(
                    graph,
                    &raw,
                    key,
                    &mut terminal_curr,
                    &mut dc_sweep_axis_val,
                    false,
                )?;
            }
        }

        let gnd = graph.gnd_node.as_ref().ok_or_else(|| {
            SimError::RuntimeParseError("Graph has no ground node configured.".to_string())
        })?;

        nv.entry(gnd.uid_name.clone()).or_insert_with(|| vec![0.0]);

        Ok(OpResult {
            node_voltages: nv,
            terminal_currents: terminal_curr,
            gnd_uid: gnd.uid_name.clone(),
            compile_uid,
        })
    }
}

impl OpResult {
    pub fn get_node_voltage(&self, node: &Arc<Node>) -> Result<f64, QueryError> {
        if let Some(voltages) = self.node_voltages.get(&node.uid_name) {
            return Ok(voltages[0]);
        }

        Err(QueryError::NodeNotFoundError(format!(
            "The given node : {} (uid: {}) is not found in result dataframe",
            node.name, node.uid_name
        )))
    }

  pub fn get_terminal_current<E: Element + 'static>(
        &self,
        element: &Arc<E>,
        terminal_index: usize,
    ) -> Result<f64, QueryError> {
        if terminal_index == 0 {
            return Err(QueryError::FetchIndexOutOfRangeError(
                "The index must be greater than or equal to 1".to_string(),
            ));
        }

        if let Some(steps) = self.terminal_currents.get(element.uid_name()) {
            if let Some(current) = steps.first() {
                if current.len() < terminal_index {
                    return Err(QueryError::FetchIndexOutOfRangeError(format!(
                        "Can not fetch the current of terminal index : {} in an element of {} terminals",
                        terminal_index,
                        current.len()
                    )));
                }
                return Ok(current[terminal_index - 1]);
            }
        }

        Err(QueryError::ElementNotFoundError(format!(
            "The given element : {} (uid: {}) is not found in result dataframe.",
            element.name(),
            element.uid_name()
        )))
    }
    pub fn get_variable_count(&self) -> usize {
        self.node_voltages.len() + self.terminal_currents.len()
    }
}