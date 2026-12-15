#![allow(unused)]

#[cfg(test)]
pub mod tests;

pub mod core;
mod graph;
pub mod sync_cell;
mod validation;

use std::sync::Arc;

use crate::core::spice::reader::reader_dc::{fetch_real, parse_raw_real};
use crate::core::spice::{MultiProcDCConfig, NaiveDCConfig, SimOut, Spice};
use crate::graph::elements::Graph;

fn main() {
    // let mut gh = Graph::new("VCVS Multiplier DC Sweep");

    // // Components
    // let r1 = gh.add_resistor(1.0);
    // let v1 = gh.add_vsource(10.0);

    // // Nodes
    // let n1 = gh.add_node();
    // let gnd = gh.add_node();
    
    // // Output branch
    // gh.attach(&v1, &[&n1, &gnd]).unwrap();
    // gh.attach(&r1, &[&n1, &gnd]).unwrap();

    // gh.set_gnd_node(&gnd);

    // // Sweep voltage gain from 1 to 5
    // let sweep = gh.register_dc_sweep(&r1, 1.0, 15.0, 1.0,0).unwrap();

    // let agh = Arc::new(gh);

    // let config = NaiveDCConfig {
    //     simulation_timeout: 3000,
    //     clean_temp: true,
    //     mode: core::spice::SpiceCompilationMode::DCSweep,
    // };

    // let config_m = MultiProcDCConfig {
    //     k_max : 4,
    //     terminate_on_run_fail : false,
    //     terminate_on_th_fail : false , 
    //     clean_temp : true , 
    //     simulation_timeout : 2000
    // };

    // let spice = Spice::new("ngspice", "temp");

    // let result = spice.simulate_multiproc_dc_sweep(&agh, config_m).unwrap();

    // match result.result {
    //     SimOut::DcSweepMP(r) => {
    //         println!(
    //             "I = {} A",
    //             r.get_terminal_current(&r1,0,3).unwrap()
    //         );
    //     }
    //     _ => println!("Unexpected simulation result"),
    // }


    // testing trans file
    let content = fetch_real("out.raw");

    if(content.is_err()) {
        println!("Error in fetching : {}" , content.err().unwrap());
    }
    else {
        println!("Success in parsing raw..");
        let ucont = content.unwrap();


    }
}
