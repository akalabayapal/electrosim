// Implementation of all elements

use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
use ordered_float::OrderedFloat;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ElementType {
    Resistor,
    Capacitor,
    Inductor,
    VolatageSource
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub num_elements : i16,
    pub name : String,
    pub elements : RefCell<Vec<Rc<BaseElement>>>,
}

// An base element that can be resistor or inductor or capacitor
#[derive(Debug, Clone, PartialEq)]
pub struct BaseElement{
    pub name : String,
    pub value : OrderedFloat<f64>,
    pub unit : ElementType,
    pub nodes : RefCell<Vec<Rc<Node>>>
}


pub struct Graph{
    pub name : String,
    pub elements :Vec<Rc<BaseElement>>,
    pub nodes : Vec<Rc<Node>>,
    pub gnd_node : Option<Rc<Node>>
}