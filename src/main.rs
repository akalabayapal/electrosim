#![allow(unused)]
pub mod core;
mod graph;
#[cfg(test)]
mod tests;
mod validation;

use crate::{
    core::spice::{self, OpResult, SimError, SimOut, SimResult, Spice, SpiceCompilationMode},
    graph::elements::{ElementType, Graph},
    validation::validation_return::BaseReturnValidation,
};

use crate::validation::component_validation;

// ==================================================
// MAIN
// ==================================================

fn main() {
    let mut gh = Graph::new("Current source with 2 resistors in parallel".to_string());
     let mut gh2 = Graph::new("Current source with 2 resistors in parallel".to_string());
    // nodes
    let (gnd, gnd_name) = gh.add_node();
    let (n1, n1_name) = gh.add_node();
    let (n2,n2_name) = gh.add_node();

    let (n3,n3_name) = gh.add_node();

    // add resistor
    let (r1,r1_name) = gh.add_resistor(10.0);
    gh.attach(&r1, vec![&n1,&n2]);

    let (e1,e1_name) = gh.add_vcvsource(&n3, &gnd, 2.0);
    gh.attach(&e1, vec![&n2,&gnd]);

    let (v1,v1_name) = gh.add_vsource(100.0);
    gh.attach(&v1, vec![&n1,&gnd]);

    

    gh.set_gnd_node(&gnd);

    let sp = Spice::new(
        &"Spice64/bin/ngspice_con.exe".to_string(),
        &"temp".to_string()
    );

    match sp.simulate(&gh, SpiceCompilationMode::OP, 2000, true) {
        Ok(resp) => {
            println!("[+] Simulation Execution Completed");
            BaseReturnValidation::print_issues(&resp.warnings);

            match resp.result {
                SimOut::Op(val) => {
                    // print the values

                    // volatage at node N1
                    println!("Voltage at N1: {}", val.get_node_voltage(&n1_name).unwrap());

                    // current in main branch and other branches
                    println!(
                        "Current in main branch  : {}" , 
                        val.get_terminal_current(&r1_name, 1).unwrap()
                    );
                }
            }
        }

        Err(f) => {
            // Print the error
            println!("{}", f);
        }
    }
}
