use crate::{graph::elements::{DcBehavior, ElementType, Graph, Node}, validation::validation_return::{BaseReturnValidation, ErrorType}};
use std::{collections::{HashSet, VecDeque}, sync::Arc};

pub fn bfs_graph(graph: &Graph, root_node: &Arc<Node>) -> HashSet<String> {
   
   // Borrow the elements of the node

   // Create a queue
   let mut queue: VecDeque<Arc<Node>> = VecDeque::new();

   // visited set
   let mut visited: HashSet<String> = HashSet::new();

   // add the inital node to the queue
   queue.push_back(Arc::clone(root_node));
   visited.insert(root_node.name.clone());

   while !queue.is_empty() {

    // pop it from the queue
    if let Some(node) = queue.pop_front() {

        let elements = node.elements.borrow();

        // push the other nodes of the element to the queue and also 
        for element in elements.iter(){

            // skip if capacitor or a current source . In .op mode steady state the capacitor is a open ckt so skip it
            if element.dc_behavior() == DcBehavior::Open || element.dc_behavior() == DcBehavior::ForcesCurrent {continue;}
            
            // push the nodes connecting the element to the queue
            for node_connected in element.core().nodes.borrow().iter(){
                if !visited.contains(&node_connected.name) {

                    queue.push_back(Arc::clone(node_connected));

                    // Instantly make the node visited...
                    visited.insert(node_connected.name.clone());
                }
            }

        }

 
    }

   }


   // Now return the visited nodes map
   return  visited;

}