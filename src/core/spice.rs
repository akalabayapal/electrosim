pub mod compiler;
pub mod dcsweep_multiproc;
pub mod executor;
pub mod modes;
pub mod reader;

use uuid::Uuid;

use crate::{
    core::spice::{
        compiler::compile_spice_op,
        dcsweep_multiproc::{DCSweepMPResult, ThreadConfig, handler::thread_scheduler},
        executor::execute_spice_netlist,
        modes::{dc_sweep_mode::DCSweepResult, op_mode::OpResult},
        reader::{Variable, fetch_real},
    },
    graph::elements::{ElementType, Graph},
    validation::{op::run_validation_dc, validation_return::BaseReturnValidation},
};

use std::{collections::HashMap, fs, path::Path, sync::Arc, time::Duration};

use crate::core::spice::modes::helpers::*;

pub struct SimResult {
    pub warnings: Vec<BaseReturnValidation>,
    pub is_temp_deleted: bool,
    pub result: SimOut,
}

// Implementing the SafetyOutput for the Result
pub enum SimOut {
    Op(OpResult),
    DcSweep(DCSweepResult),
    DcSweepMP(DCSweepMPResult),
}

// Stores the config for the spice
pub struct Spice {
    ngspice_exe: String, // Exe path to ngspice
    temp_dir: String,    // the directory to dump the netlist
}

pub struct MultiProcDCConfig {
    pub k_max: u64,
    pub terminate_on_th_fail: bool,
    pub terminate_on_run_fail: bool,
    pub clean_temp: bool,
    pub simulation_timeout: u64,
}
pub struct NaiveDCConfig {
    pub mode: SpiceCompilationMode,
    pub simulation_timeout: u64,
    pub clean_temp: bool,
}

impl Default for MultiProcDCConfig {
    fn default() -> Self {
        Self {
            k_max: 5,
            terminate_on_run_fail: false,
            terminate_on_th_fail: false,
            simulation_timeout: 5000,
            clean_temp: true,
        }
    }
}

pub enum SpiceCompilationMode {
    OP,
    DCSweep,
}

fn simulate_dc(graph: &Graph,spice_obj: &Spice,simulation_timeout: u64,clean_temp: bool,mode: &SpiceCompilationMode) -> Result<SimResult, SimError> {
    // 0. Compile it to get warnings or give out the error


    let compiled = spice_obj
        .compile(graph, mode)
        .map_err(SimError::ValidationError)?;

    let uid = &compiled
        .compilation_uid
        .unwrap_or("<not-found>".to_string());

    // 1. Now we need to execute the netlist to get .raw file
    let _ = spice_obj
        .execute(uid, simulation_timeout)
        .map_err(SimError::SpiceExecutionError)?;

    let parse = match mode {

        SpiceCompilationMode::OP => {

            match graph.get_sweep() {
                Some(_) => {

                    return Err(SimError::WrongExecutionMode(format!(
                            "OP mode analysis do not support a DC-Sweep. Please choose a DCSweep analysis (naive or multiprocess) or remove the registered sweep" 
                        )));

                }
                None => {}
            }



            SimOut::Op(OpResult::from_raw(
            spice_obj.fetch(uid).map_err(SimError::ParseError)?,
            graph,
            uid.to_string(),
        )?)
        },

        SpiceCompilationMode::DCSweep => {

            
     match graph.get_sweep() {
                Some(sw) => {


                    if (sw.0.is_dependent()
                        || !(sw.0.kind() == ElementType::Resistor
                        || sw.0.kind() == ElementType::VoltageSource
                        || sw.0.kind() == ElementType::CurrentSource))

                    {
                        return Err(SimError::WrongExecutionMode(format!(
                            "DC-sweep with this kind of element is not possible with naive spice sweep. Use Multiprocessing DC Sweep to perform the operation."
                        )));
                        
                    }
                }
                None => {
                    return Err(SimError::WrongExecutionMode(format!(
                        "Use a OP mode analysis as no registered dc sweep found"
                    )));
                }
            }
           

            SimOut::DcSweep(DCSweepResult::from_raw(
                spice_obj.fetch(uid).map_err(SimError::ParseError)?,
                graph,
                uid.to_string(),
            )?)
        }
    };

    if clean_temp {
        if let Ok(_) = spice_obj.cleanup(uid) {
            return Ok(SimResult {
                warnings: compiled.validation_warnings,
                is_temp_deleted: true,
                result: parse,
            });
        }
        return Ok(SimResult {
            warnings: compiled.validation_warnings,
            is_temp_deleted: false,
            result: parse,
        });
    }
    // return the parsed value
    return Ok(SimResult {
        warnings: compiled.validation_warnings,
        is_temp_deleted: false,
        result: parse,
    });
}

impl Spice {
    pub fn new(
        nsgpice_exe: impl AsRef<std::path::Path>,
        temp_dir: impl AsRef<std::path::Path>,
    ) -> Self {
        return Self {
            ngspice_exe: nsgpice_exe.as_ref().to_str().unwrap().to_string(),
            temp_dir: temp_dir.as_ref().to_str().unwrap().to_string(),
        };
    }

    pub fn compile(
        &self,
        graph: &Graph,
        mode: &SpiceCompilationMode,
    ) -> Result<ValidationOKReturn, Vec<BaseReturnValidation>> {
        match mode {
            // Both modes have almost same Validations
            SpiceCompilationMode::OP | SpiceCompilationMode::DCSweep => {
                // run op based validation here
                match run_validation_dc(
                    graph, // graph obj
                    match mode {
                        SpiceCompilationMode::OP => false,
                        SpiceCompilationMode::DCSweep => true,
                    },
                ) {
                    Ok(warnings) => {
                        // go for compilation
                        match compile_spice_op(graph, &self.temp_dir) {
                            Ok(uid) => {
                                return Ok(ValidationOKReturn {
                                    is_compiled: true,
                                    validation_warnings: warnings,
                                    compilation_error: None,
                                    compilation_uid: Some(uid),
                                });
                            }
                            Err(err) => {
                                return Ok(ValidationOKReturn {
                                    is_compiled: false,
                                    validation_warnings: warnings,
                                    compilation_error: Some(err.to_string()),
                                    compilation_uid: None,
                                });
                            }
                        }
                    }
                    Err(error) => {
                        return Err(error);
                    }
                }
            }
        };
    }

    pub fn execute(&self, uuid: &String, timeout_milis: u64) -> Result<String, String> {
        // check if the uuid file exists or not
        if !Path::new(&self.temp_dir).join(&uuid.to_string()).exists() {
            return Err(format!(
                "Given uuid file:{} does not exists. Please run compilation again and use correct uuid.",
                uuid
            ));
        }

        return execute_spice_netlist(
            uuid,
            &self.temp_dir,
            &self.ngspice_exe,
            &(uuid.to_string() + ".raw"),
            Duration::from_millis(timeout_milis),
        );
    }

    pub fn fetch(&self, uuid: &String) -> Result<HashMap<String, Variable>, String> {
        // check if the uuid file exists or not
        if !Path::new(&self.temp_dir)
            .join(&(uuid.to_string() + ".raw"))
            .exists()
        {
            return Err(format!(
                "Given uuid file:{} does not exists. Please run compilation again and use correct uuid.",
                uuid
            ));
        }
        return fetch_real(
            &Path::new(&self.temp_dir)
                .join(&(uuid.to_string() + ".raw"))
                .to_string_lossy(),
        );
    }

    pub fn cleanup(&self, uuid: &String) -> std::io::Result<()> {
        // Clean up both the source file and the .raw file

        fs::remove_file(Path::new(&self.temp_dir).join(uuid))?;
        fs::remove_file(Path::new(&self.temp_dir).join(uuid.to_string() + &".raw"))?;
        Ok(())
    }

    pub fn simulate(&self, graph: &Graph, config: NaiveDCConfig) -> Result<SimResult, SimError> {
        return Ok(simulate_dc(
            graph,
            &self,
            config.simulation_timeout,
            config.clean_temp,
            &config.mode,
        )?);
    }

    pub fn simulate_multiproc_dc_sweep(
        &self,
        graph: &Arc<Graph>,
        config: MultiProcDCConfig,
    ) -> Result<SimResult, SimError> {
        // Specifically used for sweeping elements using multiproc chain
        match graph.get_sweep() {
            Some(_) => {}
            None => {
                return Err(SimError::WrongExecutionMode(format!(
                    "Use a OP mode analysis as no registered dc sweep found"
                )));
            }
        }

        let sweep = graph.get_sweep().unwrap();

        // verify with the base graph ones for topological problems
        let compiled = self
            .compile(graph, &SpiceCompilationMode::DCSweep)
            .map_err(SimError::ValidationError)?;

        let uid = &compiled
            .compilation_uid
            .unwrap_or("<not-found>".to_string());

        let comp_id = Uuid::new_v4();

        let cfg = ThreadConfig::new(
            graph,
            self.ngspice_exe.to_string(),
            self.temp_dir.to_string(),
            Duration::from_millis(config.simulation_timeout),
            &sweep.0,
            config.terminate_on_th_fail,
            config.terminate_on_run_fail,
        );

        let tshedule = thread_scheduler(&cfg, sweep.1, sweep.2, config.k_max, sweep.3,sweep.4);

        let result = DCSweepMPResult::new(
            tshedule,
            graph.gnd_node.as_ref().unwrap().uid_name.clone(),
            uid.to_string(),
        );

        return Ok(SimResult {
            warnings: compiled.validation_warnings,
            is_temp_deleted: false,
            result: SimOut::DcSweepMP(result),
        });
    }
}
