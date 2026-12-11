#![allow(unused)]

#[cfg(test)]
pub mod tests;

pub mod core;
mod graph;
pub mod sync_cell;
mod validation;
use std::{sync::Arc, time::Duration};
use crate::core::spice::{MultiProcDCConfig, Spice};
use crate::core::spice::dcsweep_multiproc::handler::*;

use crate::{
    graph::elements::{Graph}
};


// ==================================================
// MAIN
// ==================================================

fn main() {
    let mut gh = Graph::new("Resistor with a voltage source");

    let r = gh.add_resistor(1.0);
    let v = gh.add_vsource(10.0);

    let n1 = gh.add_node();
    let gnd = gh.add_node();

    let _ = gh.attach(&r, &[&n1, &gnd]).unwrap();
    let _ = gh.attach(&v, &[&n1, &gnd]).unwrap();

    gh.set_gnd_node(&gnd);

    let _ = gh.register_dc_sweep(&r, 2.0, 12.0, 3.0);

    let agh = Arc::new(gh);

    let c = MultiProcDCConfig{
        k_max : 5,
        terminate_on_run_fail : false , 
        terminate_on_th_fail : false ,
        simulation_timeout : 3000 ,
        clean_temp : true
    };

    let sp = Spice::new( "ngspice", "temp");

    let res = sp.simulate_multiproc_dc_sweep(&agh , c).unwrap();

    for x in 1..9{

        println!("Current in ckt is : {}",res.get_terminal_current(&r, 1, x).unwrap());
        println!("===============================================");
     

    }
  


    //let th: _DCSweepReport = thread_scheduler(&cfg, 0.0, 9.0, 4, 1.0);
    //let th2 = thread_launcher(&cfg, 0.0, 10.0, 2.0, 100.0, 2.0);
    
    //println!("Got : {} step values",th.reports.borrow().len());
    
}
