use core::fmt;
use std::{collections::HashMap, fmt::Formatter, sync::Arc, thread::{self, JoinHandle}, time::Duration};

use crate::{core::spice::{dcsweep_multiproc::chain::{ErrorStage, chain}, modes::dc_sweep_mode::DCSweepResult}, graph::elements::{Element, Graph}};

#[derive(Clone)]
pub struct ThreadConfig {
    ngspice_exe: String,
    working_dir: String,
    exec_timeout: Duration,
    graph_pointer: Arc<Graph>,
    ele: Arc<dyn Element>,
}

pub struct ThreadReturn {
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
    pub fn new<E: Element + 'static>(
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

fn thread_evoke(thconfig: &ThreadConfig,starting_val: f64,step: f64,k: f64,th_number: f64) -> ThreadReturn {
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

    while start < stop {


        let handle = chain(
            &thconfig.graph_pointer,
            &thconfig.ele, // element we are sweeping
            start,                       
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

pub fn thread_launcher(thconfig: &ThreadConfig,starting_val: f64,step: f64,k: f64,th_number: f64) -> JoinHandle<ThreadReturn>{

    // Launches a thread for the dedicated work and returns a handle for the thread.
    // this needs tobe handled later

    let th_cfg = thconfig.clone();

    // return handle
    thread::spawn(move || thread_evoke(&th_cfg, starting_val , step, k , th_number ))

}