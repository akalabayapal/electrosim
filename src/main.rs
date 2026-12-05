#![allow(unused)]

#[cfg(test)]
pub mod tests;

pub mod core;
mod graph;
mod validation;

use std::{prelude::v1, rc::Rc, sync::Arc, time::Duration};

use crate::{
    core::spice::{self, SimOut, SimResult, Spice, SpiceCompilationMode,
    dcsweep_multiproc::chain::chain, modes::helpers::SimError}, 
    graph::elements::{Element, Graph}, validation::validation_return::BaseReturnValidation,
};
use crate::validation::component_validation;


struct ThreadConfig {
    ngspice_exe : String,
    working_dir : String,
    exec_timeout : Duration,
    graph_pointer : Arc<Graph>,
    ele : Arc<dyn Element>
}

impl ThreadConfig {
    fn new<E:Element + 'static>(graph : &Arc<Graph> ,ngspice_exe_path : impl Into<String> , temp_working_dir : impl Into<String> , timeout : Duration , element : &Arc<E>) -> Self {

        return Self 
            { ngspice_exe: ngspice_exe_path.into(), 
            working_dir: temp_working_dir.into(), 
            exec_timeout: timeout, 
            graph_pointer: Arc::clone(&graph), 
            ele: Arc::clone(element) as Arc<dyn Element>
        }
    }
}

fn thread_launcher(thconfig : &ThreadConfig, starting_val : f64 , step : f64 , total_th : f64 , k : f64 , th_number : f64) {


    /*
    
    @Args : 1. total_th = Total number of threads 
            2. k = The number of item to process per thread
            3. th_number = the number of this thread
     */

    let start = k * (th_number - 1.0) * step + starting_val; // this gives the starting index of the processing element
    let stop = start + k*step;

    let handle = chain(Arc::clone(&thconfig.graph_pointer), 
    &thconfig.ele, 
    20.0, 2,
    thconfig.working_dir.clone(),
    thconfig.ngspice_exe.clone(),
    thconfig.exec_timeout);

    if handle.is_err() {
        println!("Failed...");
        println!("Error : {:?}",handle.err().unwrap());
    }
    else {
        println!("Succeeded...");
    }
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

    gh.attach(&r, &[&n1,&gnd]);
    gh.attach(&v, &[&n1,&gnd]);

    gh.set_gnd_node(&gnd);

    gh.register_dc_sweep(&v, 0.0, 10.0, 1.0);

    let agh = Arc::new(gh);
    let ele_c = Rc::clone(&v);

    // let cfg = ThreadConfig::new(&agh, "Spice64/bin/ngspice_con.exe",
    //  "temp", Duration::from_secs(4), &v);

    // thread_launcher(&cfg, 0.0, 10.0, 1.0, 1.0, 1.0);







}
