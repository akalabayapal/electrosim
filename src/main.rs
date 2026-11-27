#![allow(unused)]
mod graph;
mod validation;
pub mod core;

use crate::graph::{
    elements::{BaseElement, ElementType, Graph}

};

use crate::validation::component;

fn main() {
    
    // Creating a graph
    let mut graph : Graph = Graph::new("2 resistance in series".to_string());

    println!("{}",graph.elements.len());

    let (r1,name_r1) = graph.add_resistor(100.0);

    let (r2,r2_name) = graph.add_resistor(200.0);

    let (v1,name_v1) = graph.add_vsource(1000.0);

    // creating nodes
    let (n1,n1_name) = graph.add_node();
    let (n2,n2_name) = graph.add_node();
    let (gnd,gnd_name) = graph.add_node();


    graph.attach(&v1,vec![&n1,&gnd]);
    graph.attach(&r1, vec![&n1,&n2]);
    graph.attach(&r2, vec![&n2,&gnd]);

    graph.set_gnd_node(&gnd);


    println!("{}",graph.elements.len());

}
