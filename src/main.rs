
#![allow(unused)]

#[cfg(test)]
pub mod tests;

pub mod core;
mod graph;
pub mod sync_cell;
mod validation;

use std::sync::Arc;

use crate::core::spice::{MultiProcDCConfig, SimOut, Spice};
use crate::graph::elements::Graph;

fn main() {
    let mut gh = Graph::new("VCVS Multiplier DC Sweep");

    // Components
    let r1 = gh.add_resistor(10.0);
    let v1 = gh.add_vsource(10.0);

    // Nodes
    let n1 = gh.add_node();
    let n2 = gh.add_node();
    let gnd = gh.add_node();

    // VCVS: control voltage = V(n2) - V(gnd)
    let e1 = gh.add_vcvsource(&n2, &gnd, 1.0);

    // Output branch
    gh.attach(&e1, &[&n1, &gnd]).unwrap();
    gh.attach(&r1, &[&n1, &gnd]).unwrap();

    // Control branch
    gh.attach(&v1, &[&n2, &gnd]).unwrap();

    gh.set_gnd_node(&gnd);

    // Sweep voltage gain from 1 to 5
    //let sweep = gh.register_dc_sweep(&e1, 1.0, 5.0, 1.0).unwrap();

    let agh = Arc::new(gh);

    let config = MultiProcDCConfig {
        k_max: 5,
        terminate_on_run_fail: false,
        terminate_on_th_fail: false,
        simulation_timeout: 3000,
        clean_temp: true,
    };

    let spice = Spice::new("ngspice", "temp");

    let result = spice
        .simulate_multiproc_dc_sweep(&agh, config)
        .unwrap();

    match result.result {
        SimOut::DcSweepMP(r) => {
            for step in 1..=5 {
                println!(
                    "Step {}: N1 = {} V",
                    step,
                    r.get_node_voltage(&n1, step).unwrap()
                );
            }
        }
        _ => println!("Unexpected simulation result"),
    }
}