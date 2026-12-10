#![allow(unused)]

#[cfg(test)]
pub mod tests;

pub mod core;
mod graph;
pub mod sync_cell;
mod validation;

use std::collections::HashMap;
use std::fmt::{self, Formatter, write};
use std::hash::Hash;
use std::thread::{self, JoinHandle};
use std::{prelude::v1, sync::Arc, time::Duration};

use crate::core::spice::dcsweep_multiproc::chain::ErrorStage;
use crate::core::spice::modes::dc_sweep_mode::DCSweepResult;
use crate::validation::component_validation;
use crate::{
    core::spice::{
        self, SimOut, SimResult, Spice, SpiceCompilationMode, dcsweep_multiproc::chain::chain,
        modes::helpers::SimError,
    },
    graph::elements::{Element, Graph},
    validation::validation_return::BaseReturnValidation,
};

#[derive(Clone)]
struct ThreadConfig {
    ngspice_exe: String,
    working_dir: String,
    exec_timeout: Duration,
    graph_pointer: Arc<Graph>,
    ele: Arc<dyn Element>,
}

struct ThreadReturn {
    result_vec : HashMap<u16,DCSweepResult>,
    errors : HashMap<u16,ErrorStage>,
    errors_num : u16,
    done : u16,
    total : u16
}

impl fmt::Display for ThreadReturn 
{
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> { 
        write!(f,"ThreadResult(Errors = {} , Completed = {} , Total = {})",self.errors_num , self.done , self.total)
     }
}

impl ThreadConfig {
    fn new<E: Element + 'static>(
        graph: &Arc<Graph>,
        ngspice_exe_path: impl Into<String>,
        temp_working_dir: impl Into<String>,
        timeout: Duration,
        element: &Arc<E>,
    ) -> Self {
        return Self {
            ngspice_exe: ngspice_exe_path.into(),
            working_dir: temp_working_dir.into(),
            exec_timeout: timeout,
            graph_pointer: Arc::clone(&graph),
            ele: Arc::clone(element) as Arc<dyn Element>,
        };
    }
}

fn thread_evoke(thconfig: &ThreadConfig,starting_val: f64,step: f64,total_th: f64,k: f64,th_number: f64) -> ThreadReturn {
    /*

    @Args : 1. total_th = Total number of threads
            2. k = The number of item to process per thread
            3. th_number = the number of this thread
     */

    let mut start = k * (th_number - 1.0) * step + starting_val; // this gives the starting value of the processing element
    let stop = start + k * step;

    let mut res_map = HashMap::new();
    let mut err_map = HashMap::new();

    let mut done : u16 = 0;
    let mut total = 0;

    while (start < stop) {


        let handle = chain(
            &thconfig.graph_pointer,
            &thconfig.ele, // element we are sweeping
            start,
            2,                            // the value to put
            thconfig.working_dir.clone(), // the working dir
            thconfig.ngspice_exe.clone(), // exe
            thconfig.exec_timeout,
        ); // simulation timeout

        if handle.is_err() {
            err_map.insert(total, handle.err().unwrap());
        } 
        
        else {

            done += 1;
            res_map.insert(total, handle.unwrap());
        }

        start += step;
        total += 1;

    }

    return ThreadReturn { result_vec: res_map, errors : err_map , errors_num: total - done, done: done, total: total};
}

fn thread_launcher(thconfig: &ThreadConfig,starting_val: f64,step: f64,total_th: f64,k: f64,th_number: f64) -> JoinHandle<ThreadReturn>{

    // Launches a thread for the dedicated work and returns a handle for the thread.
    // this needs tobe handled later

    let th_cfg = thconfig.clone();

    // return handle
    thread::spawn(move || thread_evoke(&th_cfg, starting_val , step , total_th , k , th_number ))

}
// ==================================================
// MAIN
// ==================================================

fn main() {
    let mut gh = Graph::new("Resistor with a voltage source");

    let r = gh.add_resistor(10.0);
    let v = gh.add_isource(1000.0);

    let n1 = gh.add_node();
    let gnd = gh.add_node();

    gh.attach(&r, &[&n1, &gnd]);
    gh.attach(&v, &[&n1, &gnd]);

    gh.set_gnd_node(&gnd);

    gh.register_dc_sweep(&v, 0.0, 10.0, 1.0);

    let agh = Arc::new(gh);

    let cfg = ThreadConfig::new(
        &agh,
        "Spice64/bin/ngspice_con.exe",
        "temp",
        Duration::from_secs(4),
        &v,
    );


    let th = thread_launcher(&cfg, 0.0, 10.0, 2.0, 10.0, 1.0);
    //let th2 = thread_launcher(&cfg, 0.0, 10.0, 2.0, 100.0, 2.0);

    println!("Started workers to do work");

    let res = th.join();

    if(res.is_err()) { println!("Failed to obtain data from thread"); }

    else {
         println!("{}",res.unwrap());
    }
   
    
}
