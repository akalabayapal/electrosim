use std::{fs, rc::Rc};
use uuid::Uuid;

use crate::graph::elements::{ElementType, Graph};

// This builds the spice net-list
pub fn compile_spice_op(graph : &Graph , temp_dir : &String) -> Result<String,std::io::Error> {

    // Make the buffer to store the result
    let mut file_buffer = "".to_string();

    // This stores the values for the save all line
    let mut save_all_line = "".to_string();

    // 0. Push the name to the buffer
    file_buffer.push_str(&graph.name);
    file_buffer.push_str("\n\n\n");

    // 1. now push the elements one by one into the netlist
    for ele in graph.elements.iter() {
    
        let mut node = "".to_string();

        for n in ele.nodes.borrow().iter(){

            if Rc::ptr_eq(n, &(graph.gnd_node.as_ref().unwrap())) {
                node.push_str("0");
            }
            else {
                node.push_str(&n.name);
            }
            
            node.push(' ');
        }

        if ele.unit == ElementType::Capacitor || ele.unit == ElementType::Resistor {

        // push to the save all line also
        save_all_line.push_str(&format!("@{}[i]", ele.name));
        save_all_line.push(' ');
         
        }

        file_buffer.push_str(&String::from(format!("{} {} {}",ele.name,node,ele.value)));
        file_buffer.push('\n');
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

    // Write this to the temp directory
    let file_path = std::path::Path::new(temp_dir).join(&uid);

    
    fs::write(file_path, file_buffer)?;


    return Ok(uid); // return the uid


}