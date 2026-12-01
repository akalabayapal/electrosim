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

    // nodes
    let (gnd,gnd_name) = gh.add_node();
    let (n1,n1_name) = gh.add_node();
    let (n2,n2_name) = gh.add_node();

    // setup the current source
    let (c1,c1_name) = gh.add_csource(10.0);
    let (c2,c2_name) = gh.add_csource(5.0);

    // resistances
    let (r1, r1_name) = gh.add_resistor(20.0);
    let (r2,r2_name) = gh.add_resistor(40.0);

    // attachments
    gh.attach(&c1, vec![&gnd,&n2]);
    gh.attach(&r1, vec![&n1,&gnd]);
    gh.attach(&r2, vec![&n1,&gnd]);
    gh.attach(&c2, vec![&n2,&n1]);

    gh.set_gnd_node(&gnd);

    let sp = Spice::new(&"Spice64/bin/ngspice_con.exe".to_string(), &"temp".to_string());

    match sp.simulate(&gh, SpiceCompilationMode::OP, 2000, true) {

        Ok(resp) => {

            match resp.result {
                SimOut::Op(val) => {

                    // print the values

                    // volatage at node N1
                    println!("Voltage at N1: {}" , val.get_node_voltage(&n1_name).unwrap());

                    // current in main branch and other branches
                    println!("Current in main branch , via R1 and R2 are : {} , {} , {}",
                    val.get_terminal_current(&c1_name, 1).unwrap(),
                    val.get_terminal_current(&r1_name, 1).unwrap(),
                    val.get_terminal_current(&r2_name, 1).unwrap()
                );


                }
            }

        }

        Err(f) => {

            // Print the error
            println!("{}",f);
        }
    }


}

