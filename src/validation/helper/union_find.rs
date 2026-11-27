// Union find implementation in rust

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

use crate::graph::elements::Node;

// Stores the nodes connected rn in union
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]

pub struct Union {
    nodes: BTreeMap<String, String>,
}

impl Union {
    pub fn new() -> Self {
        return Self {
            nodes: BTreeMap::new(),
        };
    }

    pub fn union(&mut self, node_1: &String, node_2: &String) -> Result<bool, String> {
        let root_1 = self.find(node_1)?;
        let root_2 = self.find(node_2)?;

        if root_1 == root_2 {
            return Ok(false); // Already in the same set
        }

        self.nodes.insert(root_2, root_1);

        Ok(true)
    }

    pub fn find(&mut self, node: &String) -> Result<String, String> {
        let mut curr_node = node.clone();
        let mut path_nodes: Vec<String> = Vec::new();

        loop {
            let key = match self.nodes.get(&curr_node) {
                Some(key) => key.clone(),
                None => {
                    return Err(format!(
                        "The given node with name: {} cannot be found.",
                        node
                    ));
                }
            };

            if key == curr_node {
                break;
            }

            path_nodes.push(curr_node);
            curr_node = key;
        }

        // Path compression
        for path_node in path_nodes {
            self.nodes.insert(path_node, curr_node.clone());
        }

        Ok(curr_node)
    }


    pub fn add_node(&mut self , node_name :&String){
        self.nodes.insert(node_name.clone(), node_name.clone());
    }
}
