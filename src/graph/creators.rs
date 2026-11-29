// Contains basic handlers for adding elements to the graph

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use crate::graph::elements::{BaseElement, ElementType, Graph, Node};

#[derive(Debug)]
pub enum AttachError {
    AlreadyAttached, // this element already has terminals
    SameNode,        // both terminals on one node
}

impl Graph {
    pub fn new(name: String) -> Self {
        return Self {
            name: name,
            elements: BTreeSet::new(),
            nodes: BTreeSet::new(),
            gnd_node: None,
        };
    }

    pub fn add_node(&mut self) -> (Rc<Node>,String) {
        
        let node = Rc::new(Node {
            name: "N".to_string() + &(self.nodes.len()+1).to_string(),
            num_elements: 0,
            elements: RefCell::new(BTreeSet::new()),
        });

        // Add the node to graph
        self.nodes.insert(Rc::clone(&node));
        return (node,"N".to_string() + &(self.nodes.len()+1).to_string());
    }

    pub fn set_gnd_node(&mut self, node: &Rc<Node>) {
        // Sets a node to be gnd V = 0 (reference)
        // Replaces gnd node if present before and that node becomes a normal node
        self.gnd_node = Some(Rc::clone(node));
    }

    pub fn add_resistor(&mut self, value: f64) -> (Rc<BaseElement>, String) {


        let resistor = Rc::new(BaseElement {
            value: ordered_float::OrderedFloat(value),
            unit: ElementType::Resistor,
            nodes: RefCell::new(Vec::new()),
            name: "R".to_string() + &(self.elements.len()+1).to_string(),
        });

        // adding the element to graph
        self.elements.insert(Rc::clone(&resistor));

        return (resistor, "R".to_string() + &(self.elements.len()+1).to_string());
    }

    pub fn add_capacitor(&mut self, value: f64) -> (Rc<BaseElement>, String) {


        let cap = Rc::new(BaseElement {
            value: ordered_float::OrderedFloat(value),
            unit: ElementType::Capacitor,
            nodes: RefCell::new(Vec::new()),
            name: "C".to_string() + &(self.elements.len()+1).to_string(),
        });

        // adding the element to graph
        self.elements.insert(Rc::clone(&cap));

        return (cap,  "C".to_string() + &(self.nodes.len()+1).to_string());
    }

    pub fn add_inductor(&mut self, value: f64) -> (Rc<BaseElement>,String) {
        let inductor = Rc::new(BaseElement {
            value: ordered_float::OrderedFloat(value),
            unit: ElementType::Inductor,
            nodes: RefCell::new(Vec::new()),
            name: "I".to_string() + &(self.elements.len()+1).to_string(),
        });

        // adding the element to graph
        self.elements.insert(Rc::clone(&inductor));

        return (inductor , "I".to_string() + &(self.elements.len()+1).to_string());
    }

    pub fn add_vsource(&mut self, value: f64) -> (Rc<BaseElement>,String) {
        let vs = Rc::new(BaseElement {
            value: ordered_float::OrderedFloat(value),
            unit: ElementType::VolatageSource,
            nodes: RefCell::new(Vec::new()),
            name: "V".to_string() + &(self.elements.len()+1).to_string(),
        });

        // adding the element to graph
        self.elements.insert(Rc::clone(&vs));

        return (vs, "V".to_string() + &(self.elements.len()+1).to_string());
    }

    pub fn attach(&self,element: &Rc<BaseElement>,nodes: Vec<&Rc<Node>>) -> Result<(), AttachError> {

    // 1. attached before?
    if !element.nodes.borrow().is_empty() {
        return Err(AttachError::AlreadyAttached);
    }


    // 3. no node used twice
    for i in 0..nodes.len() {
        for j in (i + 1)..nodes.len() {
            if Rc::ptr_eq(nodes[i], nodes[j]) {
                return Err(AttachError::SameNode);
            }
        }
    }

    // 4. only now change anything
    for node in nodes {
        element.nodes.borrow_mut().push(Rc::clone(node));
        node.elements.borrow_mut().insert(Rc::clone(element));
    }
    Ok(())
}
}
