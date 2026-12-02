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
    let mut gh = Graph::new("Invalid CCCS Example".to_string());

    // =====================================
    // NODES
    // =====================================

    let (gnd, gnd_name) = gh.add_node();
    let (n1, n1_name) = gh.add_node();
    let (n2, n2_name) = gh.add_node();
    let (n3, n3_name) = gh.add_node();
    let (n4, n4_name) = gh.add_node();
    let (n5, n5_name) = gh.add_node();

    // =====================================
    // INPUT VOLTAGE SOURCE
    // =====================================

    let (v1, v1_name) = gh.add_vsource(10.0);
    gh.attach(&v1, vec![&n1, &gnd]);

    // =====================================
    // ZERO-OHM RESISTOR (INTENTIONAL ERROR)
    // =====================================

    let (r1, r1_name) = gh.add_resistor(0.0);
    gh.attach(&r1, vec![&n1, &n2]);

    // =====================================
    // CURRENT SENSOR (FLOATING BRANCH)
    // =====================================

    let (cs1, cs1_name) = gh.add_currentsensor();
    gh.attach(&cs1, vec![&n3, &n4]);

    // =====================================
    // CCCS
    // =====================================

    let (cccs1, cccs_name) = gh.add_cccsource(&cs1, 2.0);
    gh.attach(&cccs1, vec![&n2, &gnd]);

    // =====================================
    // OUTPUT LOAD
    // =====================================

    let (r2, r2_name) = gh.add_resistor(100.0);
    gh.attach(&r2, vec![&n2, &gnd]);

    // =====================================
    // ISOLATED NODE (INTENTIONAL ERROR)
    // =====================================

    // N5 intentionally has no attached elements.

    gh.set_gnd_node(&gnd);

    // =====================================
    // SIMULATION
    // =====================================

    let sp = Spice::new(
        &"Spice64/bin/ngspice_con.exe".to_string(),
        &"temp".to_string(),
    );

    match sp.simulate(&gh, SpiceCompilationMode::OP, 2000, false) {
        Ok(resp) => {
            println!("[+] Simulation Execution Completed");

            BaseReturnValidation::print_issues(&resp.warnings);

            match resp.result {
                SimOut::Op(val) => {
                    println!("\n========== NODE VOLTAGES ==========");

                    println!(
                        "Voltage at N1: {} V",
                        val.get_node_voltage(&n1_name).unwrap()
                    );

                    println!(
                        "Voltage at N2: {} V",
                        val.get_node_voltage(&n2_name).unwrap()
                    );

                    println!(
                        "Voltage at N3: {} V",
                        val.get_node_voltage(&n3_name).unwrap()
                    );

                    println!(
                        "Voltage at N4: {} V",
                        val.get_node_voltage(&n4_name).unwrap()
                    );

                    println!("\n========== BRANCH CURRENTS ==========");

                    println!(
                        "Current through V1: {} A",
                        val.get_terminal_current(&v1_name, 1).unwrap()
                    );

                    println!(
                        "Current through CS1: {} A",
                        val.get_terminal_current(&cs1_name, 2).unwrap()
                    );

                    println!(
                        "Current through R1: {} A",
                        val.get_terminal_current(&r1_name, 2).unwrap()
                    );

                    println!(
                        "Current through CCCS: {} A",
                        val.get_terminal_current(&cccs_name, 1).unwrap()
                    );

                    println!(
                        "Current through R2: {} A",
                        val.get_terminal_current(&r2_name, 1).unwrap()
                    );
                }
            }
        }

        Err(f) => {
            println!("{}", f);
        }
    }
}