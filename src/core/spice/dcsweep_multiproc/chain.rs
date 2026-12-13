// execution chain for the multiprocessing dc sweep
// 0. Compiling the graph with the changing domain 
// 1. Writing it to disk
// 2. Fetching data

use std::{fs, iter::Enumerate, path::Path, sync::Arc, time::Duration};
use uuid::Uuid;

use crate::{core::spice::{executor::execute_spice_netlist, modes::{dc_sweep_mode::DCSweepResult, helpers::SimError}, reader::{Variable, VariableType, fetch_real}}, graph::elements::{Element, ElementType, Graph}};

#[derive(Debug)]
pub enum  ErrorStage {
    NetListWriteErr(String), // I/O errors
    ExecutionErr(String) , // Failing to execute spice software
    FetchErr(String),
    ParseErr(SimError) // Fetching fails
} 

fn sweep_writer(graph : &Arc<Graph> , replacing_value_index : usize , replacing_value : f64 , replacing_element_name : &String) -> (String,String) {
    
    /* 
    Writes netlist with varying values

    @Args :

        graph : Arc Clone of the graph to be simulated
        replacing_value_index : The value index to replace (for basic elements it is 0 only)
        replacing_value : the value to replace with
        replacing_element_uuid : the element uuid whose value to be overwritten
     */

    // 0. get element handle
    let ehandle = graph.element_by_name(replacing_element_name).unwrap();

    
    
    // Make the buffer to store the result
    let mut file_buffer = "".to_string();

    // This stores the values for the save all line
    let mut save_all_line = "".to_string();

    // 0. Push the name to the buffer
    file_buffer.push_str(&graph.name);
    file_buffer.push_str("\n\n\n");

    // 1. now push the elements one by one into the netlist
    for ele in graph.elements.iter() {
        // push to the save all line also

        // Handle the value as per requirement
        if ele.uid_name() == replacing_element_name {

            // 1. make the variable vector
            let mut variables = ehandle.variables();
            variables[replacing_value_index] = replacing_value;

            file_buffer.push_str(&ele.netlist_line(graph.gnd_node.as_ref(),Some(variables)));
        }
        else {
            file_buffer.push_str(&ele.netlist_line(graph.gnd_node.as_ref(),None));
        }

        file_buffer.push('\n');

        // also the save lists
        save_all_line.push_str(&ele.probes().join(" "));
        save_all_line.push(' ');
    }
    

    // placeholder \n
    file_buffer.push_str("\n\n\n");

    // write the .op control modes
    file_buffer.push_str(&".control\n   set filetype=ascii\n");

    // Put the save all command
    file_buffer.push_str(&format!("   save all {}\n", save_all_line));

    file_buffer.push_str(&"   op\n");

    // make a uuid file path...
    let uid = Uuid::new_v4().to_string();

    file_buffer.push_str(&format!("   write {}.raw\n\n",uid));
    file_buffer.push_str(&".endc\n.end");

    return (file_buffer,uid);
}


pub fn chain<E: Element + 'static + ?Sized>(graph : &Arc<Graph>, ele : &Arc<E>, variable_index : usize , value_place : f64 , working_dir : impl Into<String>, ngspice_exe :impl Into<String> , exec_timeout : Duration) -> Result<DCSweepResult,ErrorStage> {

    /* 
    @Args : 1. string_parts = Vector of string containing the parts that will be combined
            2. value_place = integer placeholder
            3. token_int = The unique token we will use to store and retrive the files.

    Return : 1. Success : OpResult
             2. Failed : ErrorStage 
     */

    // Combine the string parts by joining with the value
    let (string_file , uid ) = sweep_writer(&graph, variable_index, value_place, &ele.name().to_string());


    // 1. write the file to disk . if I/O error return the error message
    let wdir = working_dir.into();

    let write_path = Path::join(&Path::new(&wdir.clone()),
                              Path::new(&uid));

    let whandle = fs::write(write_path, string_file);
    if whandle.is_err() {
        return Err(ErrorStage::NetListWriteErr(whandle.err().unwrap().to_string()));
    }

    // 2. Executing the ngspice for solving the circuit . We can reuse the executor 

    let ehandle = execute_spice_netlist(
        &uid,
         &wdir,
         &ngspice_exe.into(), 
         &format!("{}.raw",uid), 
         exec_timeout
        );
    if ehandle.is_err() {
        return Err(ErrorStage::ExecutionErr(ehandle.err().unwrap().to_string()));
    }

    // perform the fetching as .op mode
    let mut fetched =fetch_real(&Path::join(&Path::new(&wdir.clone()),Path::new(&format!("{}.raw",uid))).to_string_lossy());
    
    if fetched.is_err() {
        return Err(ErrorStage::FetchErr(fetched.err().unwrap()))
    }

    // if the changing device is a independent current source then we need to add to raw fetch a key of I-SWEEP and add the value of normal to it
    // this will interupt notmal .value sending

    // Assuming verification done prior
    if ele.kind() == ElementType::CurrentSource && ele.is_dependent() == false {

        fetched.as_mut().unwrap().insert("I-SWEEP".to_string(),
         Variable { name: ele.name().to_string(),
            data_type: VariableType::Current, 
            values: vec![value_place] } );

    }
    
    let dc_result: Result<DCSweepResult, SimError> = DCSweepResult::from_raw(
        fetched.unwrap(),&graph, 
        uid);

    if dc_result.is_err() {
        return Err(ErrorStage::ParseErr(dc_result.err().unwrap()));
    }
    

    return Ok(dc_result.unwrap());

}