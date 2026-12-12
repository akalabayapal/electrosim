use core::fmt;
use std::{collections::HashMap, fmt::Formatter, sync::Arc, time::Duration};

use uuid::Uuid;

use crate::{
    core::spice::{
        dcsweep_multiproc::chain::ErrorStage, modes::{dc_sweep_mode::DCSweepResult, helpers::{QueryError, ValidationOKReturn}},
    }, graph::elements::{Element, Graph, Node}, sync_cell::SyncCell,
};

pub mod chain;
pub mod handler;

pub enum SweepCompletionErr {
    ThreadOpFailed,
    RunOpFailed,
    InvalidSweepParams,
}

#[derive(Clone)]
pub struct ThreadConfig {
    ngspice_exe: String,
    working_dir: String,
    exec_timeout: Duration,
    graph_pointer: Arc<Graph>,
    ele: Arc<dyn Element>,
    thread_identifier: String,
    terminate_on_th_fail: bool, // to terminate on first failed thread
    terminate_on_run_fail: bool,
}

struct ThreadReturn {
    errors: HashMap<u64, ErrorStage>,
    errors_num: u64,
    done: u64,
    total: u64,
    used_wdir: String,
}

pub struct _DCSweepReport {
    threads_launched: u64,
    failed_threads: u64, // no of panicked or failed thread
    total_op_analysis: u64,
    failed_op_analysis: u64,
    fail_err: HashMap<u64, ErrorStage>,
    reports: Arc<SyncCell<HashMap<u64, DCSweepResult>>>,
    early_exit_on_err: Option<SweepCompletionErr>,
}

impl fmt::Display for ThreadReturn {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        write!(
            f,
            "ThreadResult(Errors = {} , Completed = {} , Total = {})",
            self.errors_num, self.done, self.total
        )
    }
}

impl ThreadConfig {
    pub fn new(
        graph: &Arc<Graph>,
        ngspice_exe_path: impl Into<String>,
        temp_working_dir: impl Into<String>,
        timeout: Duration,
        element: &Arc<dyn Element>,
        terminate_on_th_fail: bool, // to terminate on first failed thread
        terminate_on_run_fail: bool,
    ) -> Self {
        Self {
            ngspice_exe: ngspice_exe_path.into(),
            working_dir: temp_working_dir.into(),
            exec_timeout: timeout,
            graph_pointer: Arc::clone(graph),
            ele: Arc::clone(element),
            thread_identifier: Uuid::new_v4().to_string(), // uid for the working sweep
            terminate_on_th_fail,
            terminate_on_run_fail,
        }
    }
}

pub struct DCSweepMPResult {
    reports: _DCSweepReport, // This contains the actual reports
    gnd_uid: String,         // graph's ground node uid_name
    compile_uid: String,     // which compile produced this
}

/// Converts a 1-based step into the 0-based map key without underflow.
fn step_to_key(step: usize) -> Result<u64, QueryError> {
    match step.checked_sub(1) {
        Some(k) => Ok(k as u64),
        None => Err(QueryError::FetchIndexOutOfRangeError(
            "The step must be greater than or equal to 1".to_string(),
        )),
    }
}

impl DCSweepMPResult {
    pub fn new(reports: _DCSweepReport, gnd_uid: String, compile_uid: String) -> Self {
        Self {
            reports,
            gnd_uid,
            compile_uid
        }
    }

    pub fn get_node_voltage(&self, node: &Arc<Node>, step: usize) -> Result<f64, QueryError> {
        let key = step_to_key(step)?;

        let map = self.reports.reports.borrow();
        let report = match map.get(&key) {
            Some(r) => r,
            None => {
                return Err(QueryError::FetchIndexOutOfRangeError(format!(
                    "The given step : {} for node: {} is not found in result dataframe",
                    step, node.name
                )));
            }
        };

        match report.get_node_voltage(node, 1) {
            Ok(val) => Ok(val),
            // patch the fetch-index error message to show the correct step
            Err(QueryError::FetchIndexOutOfRangeError(_)) => {
                Err(QueryError::FetchIndexOutOfRangeError(format!(
                    "The given step : {} is not found in result dataframe",
                    step
                )))
            }
            Err(other) => Err(other),
        }
    }

    pub fn get_terminal_current<E: Element + 'static>(
        &self,
        element: &Arc<E>,
        terminal_index: usize,
        step: usize,
    ) -> Result<f64, QueryError> {
        if terminal_index == 0 {
            return Err(QueryError::FetchIndexOutOfRangeError(
                "The index must be greater than or equal to 1".to_string(),
            ));
        }

        let key = step_to_key(step)?;

        let map = self.reports.reports.borrow();
        let report = match map.get(&key) {
            Some(r) => r,
            None => {
                return Err(QueryError::FetchIndexOutOfRangeError(format!(
                    "The given step : {} is not found in result dataframe",
                    step
                )));
            }
        };

        match report.get_terminal_current(element, terminal_index, 1) {
            Ok(value) => Ok(value),
            Err(QueryError::FetchIndexOutOfRangeError(error)) => {
                if !error.starts_with("The given step") {
                    // a different index error (e.g. terminal), pass it through
                    return Err(QueryError::FetchIndexOutOfRangeError(error));
                }
                Err(QueryError::FetchIndexOutOfRangeError(format!(
                    "The given step : {} is not found in result dataframe",
                    step
                )))
            }
            Err(other) => Err(other),
        }
    }

    pub fn get_sweep_report(&self) -> &_DCSweepReport {
        &self.reports
    }
}