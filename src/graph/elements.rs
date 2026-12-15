use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;
use crate::core::spice::reader::reader_dc::Variable;
use crate::sync_cell::SyncCell;
use crate::validation::validation_return::BaseReturnValidation;


// The element types
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ElementType { 
    Resistor, 
    Capacitor, 
    Inductor, 
    VoltageSource,
    CurrentSource,

}

/// What an memory element does at DC.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DcBehavior { 
     Conducts,
     Open, 
     ForcesVoltage,
     ForcesCurrent
     }

// ========================= This is the base element struct ===============================
pub struct ElementCore {
    pub name: String,
    pub nodes: SyncCell<Vec<Arc<Node>>>, // terminal order = attach order . Nodes connected to element
    pub uid_name: String
}

impl ElementCore {
    pub fn new(name: String) -> Self {
        ElementCore {
            name,
            uid_name: Uuid::new_v4().to_string(),
            nodes: SyncCell::new(Vec::new()),
        }
    }
}
// ========================================================================================


pub struct Node {
    pub name: String,
    pub elements: SyncCell<Vec<Arc<dyn Element>>>,
    pub uid_name : String // Unique name 
}

pub enum ValueType {
    Real,
    Complex,
    PureImg
}

pub enum BadValue {

    ValueNotFinite(String),
    ValueZeroOrNegetive(String)
    
}


pub trait Element : Send + Sync {
    // required: each element type must say these things about itself

    fn core(&self) -> &ElementCore; // Base element handler , containing the name and node

    fn kind(&self) -> ElementType; // Type of element

    fn kind_name(&self) -> &'static str; // kind name that can be used for printing

    fn dc_behavior(&self) -> DcBehavior; // What is the dc behaviour (steady-state nature)

    fn value(&self) -> f64; // The value of the element
    
    fn value_text(&self) -> String; // This prints the value as a string

    fn probes(&self) -> Vec<String>; // extra vectors for the `save` line . [The ngspice do not save all auto we need to mention]

    // pass the value list and it gives back the vector of BadValues .
    // returns None if no bad value found
    fn verify_and_get_bad_value(&self , values : &[f64]) -> Option<Vec<BadValue>> {

        let mut bad_val : Vec<BadValue> = Vec::new();

        for (index,val) in Iterator::enumerate(values.iter()) {
            if !val.is_finite(){
                bad_val.push(BadValue::ValueNotFinite(format!("The value at index : {} is not finite.", index)));
            }
        }

        // send none if len = 0
        if bad_val.len() == 0 {
            return None;
        }

        return Some(bad_val);
    }

    // Gives the variables(the controlling factor of the element)
    fn variables(&self) ->  Vec<f64> {vec![self.value()]} // for the simple elements it is having only one value

    // Current INTO the element at each terminal, in terminal order. Parses the current in it's terminal 
    fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<Vec<f64>>, String>;

    // this determines if raw data is needed for the current calculation . For example current source do not need it.
    fn current_dependent_on_raw(&self) -> bool;

    // Tells if the element is dependent on some other element for value . Mostly needed for the
    // current and voltage source
    fn is_dependent(&self) -> bool {false}

    fn sweep_interupt(&self) -> Option<String> {return None}

    // provided: built from the required ones, like a base-class method . This is checked by the basic_element checker
    fn terminal_count(&self) -> usize { 2 }

    fn name(&self) -> &str { &self.core().name }
    fn uid_name(&self) -> &str { &self.core().uid_name }

    fn validation_extra(&self,graph : &Graph) -> Vec<BaseReturnValidation> {
        return vec![];
    }

    
    // This is the method called to get eq. Element string . Ex : R1 N1 N2 Value
    fn netlist_line(&self, gnd: Option<&Arc<Node>> , value : Option<Vec<f64>>) -> String {
        
        /*
        
        gnd : gives the groud node
        value : this is a vector of variables that can be accepted externally.
        for simple elements value is a single value multiplier or value .
        for complicated elements this can be anything else .
        
         */


    let nodes: Vec<String> = self.core().nodes.borrow().iter()
        .map(|n| match gnd {
            Some(g) if Arc::ptr_eq(g, n) => "0".to_string(),
            _ => n.name.clone(),
        })
        .collect();

    if !value.is_none() {
        return format!("{} {} {}", self.name(), nodes.join(" "), value.unwrap()[0]);
    }
    format!("{} {} {}", self.name(), nodes.join(" "), self.value_text())
}

}


#[derive(Debug)]
pub enum AttachError {
    AlreadyAttached,
    DuplicateNode,
    WrongTerminalCount { expected: usize, got: usize },
}


pub struct Graph {
    pub name : String,
    pub elements: Vec<Arc<dyn Element>>,
    elements_index : HashMap<String , usize>, // I need to store this as it is needed in many other places ...
    
    node_names : HashMap<String , usize>, // For O(1) look-ups for the node elements
    current_holding_ele :HashSet<String>, // Contains name of elements that has there own current
    pub nodes: Vec<Arc<Node>>,
    pub gnd_node: Option<Arc<Node>>,
    pub counters: HashMap<char, usize>, // one counter per name prefix: R, C, L, V, N
    dc_sweep : Option<Arc<dyn Element>>,
    sweep : (f64,f64,f64,usize)
}


// Init and some other methods  to be defined from here as the elements_index can't be got from there
impl Graph {
    pub fn new(name : impl Into<String>) -> Self {
        Graph {
            name : name.into(), 
            elements: Vec::new(), 
            nodes: Vec::new(), 
            gnd_node: None, counters: HashMap::new() , 
            elements_index : HashMap::new() ,
            node_names : HashMap::new() ,
            current_holding_ele : HashSet::new(),
            dc_sweep : None,
            sweep : (0.0,0.0,0.0,0)
         }
    }

    pub fn register_dc_sweep<E: Element + 'static>(&mut self,element : &Arc<E> , start : f64 , stop : f64 , step : f64 , variable_index : usize) ->Result<bool,String>{

        if !self.dc_sweep.is_none() {
            return Err(format!("Already registered sweep with respect to element : {} ({})",
             self.dc_sweep.as_ref().unwrap().name(), 
            self.dc_sweep.as_ref().unwrap().kind_name()));
        }

        let belongs_to_graph = self
            .element_by_name(element.name())
            .is_some_and(|e| e.uid_name() == element.uid_name());
        if !belongs_to_graph {
            return Err(format!(
                "Element {} does not belong to this graph.",
                element.name()
            ));
        }

        // check if the variable index is in bounds
        let var_len = element.variables().len();
        if (var_len <= variable_index) {
            return  Err(format!("The variable index of : {} exceeds number of variable for a ElementType : {} which has {} variables .",variable_index,element.kind_name(),var_len));
        }

        // validate them
        if element.kind() == ElementType::Resistor && start == 0.0 {
         return Err("Can not sweep from start = 0 for registors.".to_string())   
        }

        if element.core().nodes.borrow().is_empty(){
            return Err("Can not sweep as the number of nodes connected to the elements is 0. Hence it is a isolated node.".to_string())  
        }

        if (start-stop) * step > 0.0 || !start.is_finite() || !stop.is_finite() || !step.is_finite() || step == 0.0  {
            return Err("The start,stop and step is such that simulation will go in a inf loop. Please correct them".to_string())
        }



        if element.kind() == ElementType::Resistor {

            if start <= 0.0 || stop <= 0.0 {

                return Err("Can not sweep via val = 0 for registors. Please check the range".to_string()) 

            } 

            self.dc_sweep = Some(Arc::<E>::clone(element));
            self.sweep = (start,stop,step,variable_index);
            return Ok(true);

        }
      
        self.dc_sweep = Some(Arc::<E>::clone(element));
        self.sweep = (start,stop,step,variable_index);
        return Ok(true);


    }

    pub fn get_sweep(&self) -> Option<(Arc<dyn Element> , f64 , f64 , f64 , usize)> {
        if self.dc_sweep.is_none() {
            return None;
        }

        return Some((Arc::clone(self.dc_sweep.as_ref().unwrap()),self.sweep.0,self.sweep.1,self.sweep.2,self.sweep.3));
    }

    pub fn push_element(&mut self, e: Arc<dyn Element>) {
        self.elements_index.insert(e.name().to_string(), self.elements.len());

        if !e.current_dependent_on_raw(){
            self.current_holding_ele.insert(e.name().to_string()); // push it to here
        }
        self.elements.push(e);
    }

    pub fn element_by_name(&self, name: &str) -> Option<&Arc<dyn Element>> {
        return self.elements_index.get(name).map(|&i| &self.elements[i]);
    }

    pub fn elements_current_independent_of_simulation(&self) -> &HashSet<String> {
        return &self.current_holding_ele;
    }

    pub fn push_node(&mut self , e : Arc<Node>) {

        self.node_names.insert(e.name.to_string(),self.nodes.len());
        self.nodes.push(e);  

    }

    pub fn node_exists_by_name(&self , name : &String) -> bool {
        return self.node_names.contains_key(name);
    }

    pub  fn node_by_name(&self , name : &str) -> Option<Arc<Node>>{


        let index = self.node_names.get(name);
        
        if index.is_none() {
            return None;
        }

        return Some(self.nodes[*index.unwrap()].clone());

    }
}
