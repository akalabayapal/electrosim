#![allow(unused)]

#[cfg(test)]
pub mod tests;

pub mod core;
mod graph;
mod validation;

use crate::{
    core::spice::{self, SimOut, SimResult, Spice, SpiceCompilationMode},
    graph::elements::Graph,
    validation::validation_return::BaseReturnValidation,
};

use crate::validation::component_validation;

// ==================================================
// MAIN
// ==================================================

fn main() {
    let mut gh = Graph::new("Invalid CCCS Example".to_string());

    // =====================================
    // NODES
    // =====================================

    let (gnd, gnd_name) = gh.add_node();
    let (n1, n1_name) = gh.add_node();

  
    let (r1,r1_name) = gh.add_resistor(10.0);
    let (v1,v1_name) = gh.add_isource(0.0);

    gh.attach(&r1, vec![&n1,&gnd]);
    gh.attach(&v1, vec![&gnd,&n1]);

    //gh.register_dc_sweep(v1, 0.0, 100.0, 10.0).unwrap();

    gh.set_gnd_node(&gnd);
    

    let sp = Spice::new(
        &"Spice64/bin/ngspice_con.exe".to_string(),
        &"temp".to_string(),
    );

    match sp.simulate(&gh, SpiceCompilationMode::DCSweep, 2000, true) {
        Ok(resp) => {
            println!("[+] Simulation Execution Completed");

            BaseReturnValidation::print_issues(&resp.warnings);

            match resp.result {
                SimOut::DcSweep(val) => {
                    println!("Current = {}",val.get_terminal_current(&r1_name, 1,1).unwrap());
                    println!("Current = {}",val.get_terminal_current(&r1_name, 1,2).unwrap());
                    println!("Current = {}",val.get_terminal_current(&r1_name, 1,3).unwrap());
            }
            _ => {}
        }
    }

        Err(f) => {
            println!("{}", f);
        }
    }
}