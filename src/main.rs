#![allow(unused)]

#[cfg(test)]
pub mod tests;

pub mod core;
mod graph;
mod validation;

use std::time::Duration;

use crate::{
    core::{
        spice::modes::helpers::SimError,
        spice::{self, SimOut, SimResult, Spice, SpiceCompilationMode},
    },
    graph::elements::Graph,
    validation::validation_return::BaseReturnValidation,
};

use crate::validation::component_validation;

fn build_invalid_dependent_sources_circuit() -> Graph {
    let mut gh = Graph::new("Dependent Sources Gauntlet");

    let gnd = gh.add_node();
    let n1 = gh.add_node();
    let n2 = gh.add_node();
    let n3 = gh.add_node();
    let n_sense_float_a = gh.add_node();
    let n_sense_float_b = gh.add_node();
    let n_isolated_cccs = gh.add_node();
    let n_isolated_vccs = gh.add_node();

    // Base active branch
    let v_main = gh.add_vsource(10.0);
    let r_main = gh.add_resistor(50.0);
    gh.attach(&v_main, &[&n1, &gnd]);
    gh.attach(&r_main, &[&n1, &n2]);

    // 1. Current sensor placed in PARALLEL with v_main (0 V sensor shorts a 10 V source -> KVL loop!)
    let sensor_shorted = gh.add_currentsensor();
    gh.attach(&sensor_shorted, &[&n1, &gnd]);

    // Valid series sensor for downstream tests
    let sensor_ok = gh.add_currentsensor();
    let r_load = gh.add_resistor(100.0);
    gh.attach(&sensor_ok, &[&n2, &n3]);
    gh.attach(&r_load, &[&n3, &gnd]);

    // 2. CCCS (add_cccsource) driving a node with NO DC return path (KCL cutset violation)
    let f_cutset = gh.add_cccsource(&sensor_ok, 2.0);
    gh.attach(&f_cutset, &[&n_isolated_cccs, &gnd]);

    // 3. CCCS referencing an UNATTACHED current sensor (created, never attached to graph)
    let sensor_unattached = gh.add_currentsensor();
    let f_unattached_ctrl = gh.add_cccsource(&sensor_unattached, 1.5);
    gh.attach(&f_unattached_ctrl, &[&n3, &gnd]);

    // 4. CCVS (add_ccvsource) creating a KVL loop with v_main
    let h_loop = gh.add_ccvsource(&sensor_ok, 500.0);
    gh.attach(&h_loop, &[&n1, &gnd]);

    // 5. VCVS (add_vcvsource) with floating sense nodes (control pins do NOT provide a DC path)
    // Controlling nodes passed as params; output attached to 2 nodes
    let e_floating_ctrl = gh.add_vcvsource(&n_sense_float_a, &n_sense_float_b, 2.0);
    gh.attach(&e_floating_ctrl, &[&n_sense_float_a, &gnd]);

    // 6. VCCS (add_vccsource) driving an ungrounded node (KCL violation)
    // Controlling nodes passed as params; output attached to 2 nodes
    let g_cutset = gh.add_vccsource(&n1, &gnd, 0.05);
    gh.attach(&g_cutset, &[&n_isolated_vccs, &gnd]);

    gh.set_gnd_node(&gnd);
    gh
}

// ==================================================
// MAIN
// ==================================================

fn main() {
    let gh = build_invalid_dependent_sources_circuit();
    
    let sp = Spice::new("Spice64/bin/ngspice_con.exe", "temp");
    match sp.simulate(&gh, SpiceCompilationMode::OP, 2000, true) {
        Ok(r) => {
            BaseReturnValidation::print_issues(&r.warnings);

            match r.result {
                SimOut::Op(resp) => {
                   println!("Simulation completed...")
                }
                _ => {
                    println!("Invalid sweep methos used...");
                }
            }
        }

        Err(err) => {
            println!("{}", err)
        }
    }
}
