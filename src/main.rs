#![allow(unused)]

#[cfg(test)]
pub mod tests;

pub mod core;
mod graph;
pub mod sync_cell;
mod validation;

use std::sync::Arc;

use crate::core::spice::{MultiProcDCConfig, NaiveDCConfig, SimOut, Spice};
use crate::graph::elements::Graph;

fn main() {
    let mut gh = Graph::new("VCVS Multiplier DC Sweep");

    // Components
    let r1 = gh.add_resistor(-10.0);
    let v1 = gh.add_vsource(10.0);

    // Nodes
    let n1 = gh.add_node();
    let gnd = gh.add_node();
    
    // Output branch
    gh.attach(&v1, &[&n1, &gnd]).unwrap();
    gh.attach(&r1, &[&n1, &gnd]).unwrap();

    gh.set_gnd_node(&gnd);

    // Sweep voltage gain from 1 to 5
    //let sweep = gh.register_dc_sweep(&r1, 0.0, 5.0, 1.0,0).unwrap();

    let agh = Arc::new(gh);

    let config = NaiveDCConfig {
        simulation_timeout: 3000,
        clean_temp: true,
        mode: core::spice::SpiceCompilationMode::DCSweep,
    };

    let spice = Spice::new("ngspice", "temp");

    let result = spice.simulate(&agh, config).unwrap();

    match result.result {
        SimOut::DcSweep(r) => {
            println!(
                "N1 = {} V",
                r.get_terminal_current(&r1,0,2).unwrap()
            );
        }
        _ => println!("Unexpected simulation result"),
    }
}
