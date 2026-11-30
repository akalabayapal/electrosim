#![allow(unused)]
pub mod core;
mod graph;
mod validation;
#[cfg(test)] mod tests;

use crate::{
    core::spice::{OpResult, SimError, SimOut, SimResult, Spice, SpiceCompilationMode,}, 
    graph::elements::{ElementType, Graph}, 
    validation::validation_return::BaseReturnValidation,
};

use crate::validation::component_validation;



fn main() {



    let mut graph: Graph = Graph::new("floating nodes behind a capacitor".to_string());

    let (r1, name_r1) = graph.add_resistor(10.0);
    let (r2,name_r2) = graph.add_resistor(10.0);
    let (v1,name_v1) = graph.add_vsource(3000.0);
   

    let (n1, name_n1) = graph.add_node();
    let (n2,name_n2) = graph.add_node();
    
    //let (n2,_) = graph.add_node();
    let (gnd, name_gnd) = graph.add_node();

    graph.attach(&v1, vec![&n1, &gnd]).unwrap(); // 5 V source
    graph.attach(&r1, vec![&n1,&n2]).unwrap();
    graph.attach(&r2, vec![&n2,&gnd]).unwrap();


    graph.set_gnd_node(&gnd);

    let spice = Spice::new(&"Spice64/bin/ngspice_con.exe".to_string(), &"temp".to_string());


    // simulate
    match spice.simulate(&graph, SpiceCompilationMode::OP, 1000 , true) {

        Ok(result) => {
            println!("[+] Simulation completed successfully...");
            println!("Warnings : {}", result.warnings.len());

            BaseReturnValidation::print_issues(&result.warnings);
            // parse raw

            match result.result {
                SimOut::Op(out) => {

                    println!("Result retrived for : {} variables.",out.get_variable_count());
                     println!("N1 voltage : {}" ,out.get_node_voltage(&name_n1).unwrap());
                    println!("N2 voltage : {}" , out.get_node_voltage(&name_n2.to_string()).unwrap());
                    println!("Current Via R1 Terminal 1: {}" , out.get_terminal_current(&name_r1, 1).unwrap());
                    println!("Current Via R1 Terminal 2: {}" , out.get_terminal_current(&name_r1, 2).unwrap());

                    println!("Current Via R2 Terminal 1: {}" , out.get_terminal_current(&name_r2, 1).unwrap());
                    println!("Current Via R2 Terminal 2: {}" , out.get_terminal_current(&name_r2, 2).unwrap());
                }
            }
            
           
            
        }

        Err(r) => { println!("{}",r); }

    }

    
        
    }





