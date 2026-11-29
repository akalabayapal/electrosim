#![allow(unused)]
pub mod core;
mod graph;
mod validation;
#[cfg(test)] mod tests;

use crate::{
    core::spice::{OpResult, SimError, SimOut, SimResult, Spice, SpiceCompilationMode,}, 
    graph::elements::{BaseElement, ElementType, Graph}, 
    validation::validation_return::BaseReturnValidation,
};

use crate::validation::component;



fn main() {



    let mut graph: Graph = Graph::new("floating nodes behind a capacitor".to_string());

    let (r1, _) = graph.add_resistor(10.0);
    let (r2,_) = graph.add_resistor(10.0);
    let (v1,_) = graph.add_vsource(3000.0);
   

    let (n1, _) = graph.add_node();
    let (n2,_) = graph.add_node();
    
    //let (n2,_) = graph.add_node();
    let (gnd, _) = graph.add_node();

    graph.attach(&v1, vec![&n1, &gnd]).unwrap(); // 5 V source
    graph.attach(&r1, vec![&n1,&n2]).unwrap();
    graph.attach(&r2, vec![&n2,&gnd]).unwrap();


    graph.set_gnd_node(&gnd);

    let spice = Spice::new(&"Spice64/bin/ngspice_con.exe".to_string(), &"temp".to_string());


    // simulate
    match spice.simulate(&graph, SpiceCompilationMode::OP, 1000 , false) {

        Ok(result) => {
            println!("[+] Simulation completed successfully...");
            println!("Warnings : {}", result.warnings.len());

            BaseReturnValidation::print_issues(&result.warnings);
            println!("Result retrived for : {} variables.", result.result.len());

            // parse raw
            let parsed = OpResult::from_raw(result.result, &graph, "hello".to_string()).unwrap();
            println!("N1 voltage : {}" ,parsed.get_node_voltage(&"N1".to_string()).unwrap());
            println!("N2 voltage : {}" ,parsed.get_node_voltage(&"N2".to_string()).unwrap());
            
        }

        Err(r) => { println!("{}",r); }

    }

    
        
    }





