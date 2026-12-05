#![allow(unused)]

#[cfg(test)]
pub mod tests;

pub mod core;
mod graph;
mod validation;

use std::{prelude::v1, sync::Arc, time::Duration};

use crate::{
    core::spice::{self, SimOut, SimResult, Spice, SpiceCompilationMode, dcsweep_multiproc::chain::chain, modes::helpers::SimError}, graph::elements::{Element, Graph}, validation::validation_return::BaseReturnValidation,
};

use crate::validation::component_validation;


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



    let handle = chain(Arc::clone(&agh), 
    &v, 
    20.0, 2,
    "temp",
    "Spice64/bin/ngspice_con.exe",
    Duration::from_secs(3));

    if handle.is_err() {
        println!("Failed...");
        println!("Error : {:?}",handle.err().unwrap());
    }
    else {
        println!("Succeeded...");
        println!("Voltage at n1 : {}", handle.as_ref().unwrap().get_node_voltage(&n1,1).unwrap());
        println!("Current through R1 : {}", handle.as_ref().unwrap().get_terminal_current(&r,1,1).unwrap());
        println!("Current through CSource : {}" , handle.as_ref().unwrap().get_terminal_current(&v,1,1).unwrap())
    }





}
