use std::{collections::HashMap, ptr, rc::Rc};

use crate::{core::spice::reader::Variable, graph::elements::{DcBehavior, Element, ElementCore, ElementType, Graph, Node, ValueType}, validation::validation_return::{BaseReturnValidation, ErrorType}};


// terminal 0 = value from ngspice, terminal 1 = its negative (current into each terminal)
// This is the current derivation implementation for the two terminal networks like R L or C
fn two_terminal(raw: &HashMap<String, Variable>, key: &str) -> Result<Vec<Vec<f64>>, String> {
    
     let var = raw.get(key).ok_or_else(|| format!("no current found for '{}'", key))?; 

     if var.values.is_empty() {
         return Err(format!("'{}' has no values", key));
     }

    Ok(var.values.iter().map(|&x| vec![x, -x]).collect())

}


pub struct VoltageSource { core: ElementCore, value: f64 }
pub struct CurrentSource { core: ElementCore, value: f64 }

// Dependent Voltage sources
pub struct VCVSource {core : ElementCore ,dep_node_1 : Rc<Node> , dep_node_2 : Rc<Node> , multiplier : f64  }
pub struct VCCSource {core : ElementCore , dep_node_1: Rc<Node> , dep_node_2 : Rc<Node> , multiplier : f64  }


// Current dependent Sources
pub struct CCVSource {core : ElementCore ,controlling_current_sensor : Rc<VoltageSource> ,multiplier : f64 }
pub struct CCCSource {core : ElementCore ,controlling_current_sensor : Rc<VoltageSource> ,multiplier : f64 }


impl Element for CurrentSource {

    fn core(&self) -> &ElementCore { &self.core }
    fn kind(&self) -> ElementType { ElementType::CurrentSource }
    fn kind_name(&self) -> &'static str {
        "Current Source"
    }
    fn value(&self) -> f64 {self.value}
    fn dc_behavior(&self) -> DcBehavior { DcBehavior::ForcesCurrent }
    fn value_text(&self) -> String { self.value.to_string() }
    fn allow_value(&self) -> (bool,bool,ValueType) {
        return (true,true,ValueType::Real);
    }
    fn current_dependent_on_raw(&self) -> bool {
        false
    }
    fn probes(&self) -> Vec<String> {vec![]}
    fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<Vec<f64>>, String> {

        if raw.contains_key(key) {
            return Ok(two_terminal(raw, "I-SWEEP")?);
            
        }
        return Ok(vec![vec![self.value , -self.value]]);
    }

}


impl Element for VoltageSource {

    fn core(&self) -> &ElementCore { &self.core }

    fn kind(&self) -> ElementType { ElementType::VoltageSource }
    fn kind_name(&self) -> &'static str {
        "Voltage Source"
    }

    fn dc_behavior(&self) -> DcBehavior { DcBehavior::ForcesVoltage }
    fn value_text(&self) -> String { format!("DC {}", self.value) }
    fn allow_value(&self) -> (bool,bool,ValueType) {
        return (true,true,ValueType::Real);
    }
    fn current_dependent_on_raw(&self) -> bool {
        true
    }

    fn value(&self) -> f64 {self.value}
    fn probes(&self) -> Vec<String> { vec![] } // ngspice always saves i(v1) for sources
    fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<Vec<f64>>, String> {
        two_terminal(raw, key)
    }

}

// Voltage Controlled Voltage Source
impl Element for VCVSource {

    fn core(&self) -> &ElementCore { &self.core }
    fn kind(&self) -> ElementType { ElementType::VoltageSource }
    fn kind_name(&self) -> &'static str {
        "Voltage Controlled Voltage Source"
    }

    fn dc_behavior(&self) -> DcBehavior { DcBehavior::Conducts }
    fn value_text(&self) -> String { format!("DC VCVSource({} - {})",self.dep_node_1.name,self.dep_node_2.name) }
    fn allow_value(&self) -> (bool,bool,ValueType) {
        return (true,false,ValueType::Real);
    }
    fn current_dependent_on_raw(&self) -> bool {
        true
    }

    fn value(&self) -> f64 { return self.multiplier;} // TODO : VCVS source always has a -1 value. No meaning just keeps validation safe
    fn probes(&self) -> Vec<String> { vec![] } // ngspice always saves i(v1) for sources

   fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<Vec<f64>>, String> {
        two_terminal(raw, key)
    }
    fn validation_extra(&self,graph : &Graph) -> Vec<BaseReturnValidation> {

        let mut issues : Vec<BaseReturnValidation> = Vec::new();

        // check if the nodes are same or not
        if !graph.node_exists(&self.dep_node_1.uid_name)  {
            issues.push(BaseReturnValidation { 
                is_error: true, 
                error_type: Some(ErrorType::WiringIssue), 
                error_msg: Some(format!("Node with uid:{} and name:{} is not a part of this graph.",self.dep_node_1.uid_name,self.dep_node_1.name)) });
        }

        if !graph.node_exists(&self.dep_node_2.uid_name)  {
            issues.push(BaseReturnValidation { 
                is_error: true, 
                error_type: Some(ErrorType::WiringIssue), 
                error_msg: Some(format!("Node with uid:{} and name : {} is not a part of this graph.",self.dep_node_2.uid_name , self.dep_node_2.name)) });
        }

        if self.dep_node_1.elements.borrow().is_empty() {

            issues.push(BaseReturnValidation { 
                is_error: true, 
                error_type: Some(ErrorType::WiringIssue), 
                error_msg: Some(format!("Node with uid:{} and name : {} has no element (isolated) connected to it hence it's voltage can not be determined.Connect it to the circuit graph for using it in a dependent source.  ",self.dep_node_1.uid_name , self.dep_node_1.name)) });

        }

        if self.dep_node_2.elements.borrow().is_empty(){

            issues.push(BaseReturnValidation { 
                is_error: true, 
                error_type: Some(ErrorType::WiringIssue), 
                error_msg: Some(format!("Node with uid:{} and name : {} has no element (isolated) connected to it hence it's voltage can not be determined.Connect it to the circuit graph for using it in a dependent source.  ",self.dep_node_2.uid_name , self.dep_node_2.name)) });

        }



        issues
        
    }

    fn netlist_line(&self, gnd: Option<&Rc<Node>>) -> String {

        let mut node_1 = "".to_string();
        let mut node_2 = "".to_string();

        // Resolve if the nodes are ground make them == 0
        // Make sure the nodes are not same
        if Rc::ptr_eq(&self.dep_node_1, gnd.unwrap()) {node_1 = "0".to_string();} else {node_1 = self.dep_node_1.name.to_string()}
        if Rc::ptr_eq(&self.dep_node_2, gnd.unwrap()) {node_2 = "0".to_string();} else {node_2 = self.dep_node_2.name.to_string()}

        let nodes: Vec<String> = self.core().nodes.borrow().iter()
        .map(|n| match gnd {
            Some(g) if Rc::ptr_eq(g, n) => "0".to_string(),
            _ => n.name.clone(),
        })
        .collect();

        format!("{} {} {} {}", self.name(),nodes.join(" "), format!("{} {}",node_1,node_2),self.multiplier)
    }


}

// Voltage Controlled Current Source
impl Element for VCCSource {

    fn core(&self) -> &ElementCore { &self.core }

    fn kind(&self) -> ElementType { ElementType::CurrentSource }
    fn kind_name(&self) -> &'static str {
        "Voltage Controlled Current Source"
    }

    fn dc_behavior(&self) -> DcBehavior { DcBehavior::Conducts }

    fn value_text(&self) -> String { format!("DC VCCSource({} - {})",self.dep_node_1.name,self.dep_node_2.name) }

    fn validation_extra(&self,graph : &Graph) -> Vec<BaseReturnValidation> {

        let mut issues : Vec<BaseReturnValidation> = Vec::new();

        // check if the nodes are same or not
        if !graph.node_exists(&self.dep_node_1.uid_name)  {
            issues.push(BaseReturnValidation { 
                is_error: true, 
                error_type: Some(ErrorType::WiringIssue), 
                error_msg: Some(format!("Node with uid:{} and name:{} is not a part of this graph.",self.dep_node_1.uid_name,self.dep_node_1.name)) });
        }

        if !graph.node_exists(&self.dep_node_2.uid_name)  {
            issues.push(BaseReturnValidation { 
                is_error: true, 
                error_type: Some(ErrorType::WiringIssue), 
                error_msg: Some(format!("Node with uid:{} and name : {} is not a part of this graph.",self.dep_node_2.uid_name , self.dep_node_2.name)) });
        }

 
        if self.dep_node_1.elements.borrow().is_empty() {

            issues.push(BaseReturnValidation { 
                is_error: true, 
                error_type: Some(ErrorType::WiringIssue), 
                error_msg: Some(format!("Node with uid:{} and name : {} has no element (isolated) connected to it hence it's voltage can not
                be determined.Connect it to the circuit graph for using it in a dependent source.  ",self.dep_node_1.uid_name , self.dep_node_1.name)) });

        }

        if self.dep_node_2.elements.borrow().is_empty(){

            issues.push(BaseReturnValidation { 
                is_error: true, 
                error_type: Some(ErrorType::WiringIssue), 
                error_msg: Some(format!("Node with uid:{} and name : {} has no element (isolated) connected to it hence it's voltage can not
                be determined.Connect it to the circuit graph for using it in a dependent source.  ",self.dep_node_2.uid_name , self.dep_node_2.name)) });

        }



        issues
        
    }

    fn allow_value(&self) -> (bool,bool,ValueType) {
        return (true,false,ValueType::Real);
    }
    fn current_dependent_on_raw(&self) -> bool {
        true
    }

    fn value(&self) -> f64 { return self.multiplier;} 

    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] } 

   fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<Vec<f64>>, String> {
        two_terminal(raw, key)
    }

    fn netlist_line(&self, gnd: Option<&Rc<Node>>) -> String {

        let mut node_1 = "".to_string();
        let mut node_2 = "".to_string();

        // Resolve if the nodes are ground make them == 0
        // Make sure the nodes are not same
        if Rc::ptr_eq(&self.dep_node_1, gnd.unwrap()){node_1 = "0".to_string();} else {node_1 = self.dep_node_1.name.to_string()}
        if Rc::ptr_eq(&self.dep_node_2, gnd.unwrap()) {node_2 = "0".to_string();} else {node_2 = self.dep_node_2.name.to_string()}

        let nodes: Vec<String> = self.core().nodes.borrow().iter()
        .map(|n| match gnd {
            Some(g) if Rc::ptr_eq(g, n) => "0".to_string(),
            _ => n.name.clone(),
        })
        .collect();

        format!("{} {} {} {}", self.name(),nodes.join(" "), format!("{} {}",node_1,node_2),self.multiplier)
    }
}

// Current Controlled Voltage Source
impl Element for CCVSource {

    fn core(&self) -> &ElementCore { &self.core }

    fn kind(&self) -> ElementType { ElementType::VoltageSource }
    fn kind_name(&self) -> &'static str {
        "Current Controlled Voltage Source"
    }

    fn dc_behavior(&self) -> DcBehavior { DcBehavior::Conducts }

    fn value_text(&self) -> String { format!("DC CCVSource({})",self.controlling_current_sensor.name() ) }

    fn allow_value(&self) -> (bool,bool,ValueType) {
        return (true,false,ValueType::Real);
    }
    fn current_dependent_on_raw(&self) -> bool {
        true
    }
    
    fn validation_extra(&self,graph : &Graph) -> Vec<BaseReturnValidation> {
        match graph.element_by_name(self.controlling_current_sensor.name()) {
            Some(ele) => {
                if ptr::addr_eq(Rc::as_ptr(ele) as *const (),Rc::as_ptr(&self.controlling_current_sensor) as *const ()) {
                    return vec![];
                }
                return  vec![
                    BaseReturnValidation{
                        is_error : true,
                        error_msg : Some(format!("The given current-sensor named : {} no not belong to this graph. This might be from some other graphs.",self.controlling_current_sensor.name())),
                        error_type : Some(ErrorType::WiringIssue)
                    }
                ];
            }

            None => {
                return  vec![
                    BaseReturnValidation{
                        is_error : true,
                        error_msg : Some(format!("The given current-sensor named : {} no not belong to this graph. This might be from some other graphs.",self.controlling_current_sensor.name())),
                        error_type : Some(ErrorType::WiringIssue)
                    }
                ];
            }
        }
    }

    fn value(&self) -> f64 { return self.multiplier;} 

    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] } 

    fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<Vec<f64>>, String> {
        two_terminal(raw, key)
    }

    fn netlist_line(&self, gnd: Option<&Rc<Node>>) -> String {

        let nodes: Vec<String> = self.core().nodes.borrow().iter()
        .map(|n| match gnd {
            Some(g) if Rc::ptr_eq(g, n) => "0".to_string(),
            _ => n.name.clone(),
        })
        .collect();

        format!("{} {} {} {}", self.name(),nodes.join(" "), self.controlling_current_sensor.name(),self.multiplier)
    }


}

// Current Controlled Current Source
impl Element for CCCSource {

    fn core(&self) -> &ElementCore { &self.core }

    fn kind(&self) -> ElementType { ElementType::VoltageSource }
    fn kind_name(&self) -> &'static str {
        "Current Controlled Current Source"
    }

    fn dc_behavior(&self) -> DcBehavior { DcBehavior::Conducts }

    fn value_text(&self) -> String { format!("DC CCCSource({})",self.controlling_current_sensor.name() ) }

    fn allow_value(&self) -> (bool,bool,ValueType) {
        return (true,false,ValueType::Real);
    }
    fn current_dependent_on_raw(&self) -> bool {
        true
    }
    
    fn validation_extra(&self,graph : &Graph) -> Vec<BaseReturnValidation> {
        match graph.element_by_name(self.controlling_current_sensor.name()) {
            Some(ele) => {
                if ptr::addr_eq(Rc::as_ptr(ele) as *const (),Rc::as_ptr(&self.controlling_current_sensor) as *const ()) {
                    return vec![];
                }
                return  vec![
                    BaseReturnValidation{
                        is_error : true,
                        error_msg : Some(format!("The given current-sensor named : {} no not belong to this graph. This might be from some other graphs.",self.controlling_current_sensor.name())),
                        error_type : Some(ErrorType::WiringIssue)
                    }
                ];
            }

            None => {
                return  vec![
                    BaseReturnValidation{
                        is_error : true,
                        error_msg : Some(format!("The given current-sensor named : {} no not belong to this graph. This might be from some other graphs.",self.controlling_current_sensor.name())),
                        error_type : Some(ErrorType::WiringIssue)
                    }
                ];
            }
        }
    }

    fn value(&self) -> f64 { return self.multiplier;} 

    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] } 

    fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<Vec<f64>>, String> {
        two_terminal(raw, key)
    }

    fn netlist_line(&self, gnd: Option<&Rc<Node>>) -> String {

        let nodes: Vec<String> = self.core().nodes.borrow().iter()
        .map(|n| match gnd {
            Some(g) if Rc::ptr_eq(g, n) => "0".to_string(),
            _ => n.name.clone(),
        })
        .collect();

        format!("{} {} {} {}", self.name(),nodes.join(" "), self.controlling_current_sensor.name(),self.multiplier)
    }


}


// implement attachements of elements separately
impl Graph {


    pub fn add_isource(&mut self, value: f64) -> (Rc<CurrentSource>,String) {
        let name = self.next_name('I');
        let i = Rc::new(CurrentSource { core: ElementCore::new(name.clone()), value:value });
        self.push_element(i.clone());

        (i,name)
    }

    pub fn add_vsource(&mut self, value: f64) -> (Rc<VoltageSource>,String) {
        let name = self.next_name('V');
        let v = Rc::new(VoltageSource { core: ElementCore::new(name.clone()), value:value });
        self.push_element(v.clone());

        (v,name)
    }

    // dependent source
    pub fn add_vcvsource(&mut self,controlling_node_1 : &Rc<Node> , controlling_node_2 : &Rc<Node> , multiplier : f64) -> (Rc<VCVSource>,String)
    {

        let name = self.next_name('E');
        let v = Rc::new(VCVSource { core: ElementCore::new(name.clone()), 
            dep_node_1: Rc::clone(controlling_node_1), 
            dep_node_2: Rc::clone(controlling_node_2), 
            multiplier : multiplier });

        self.push_element(v.clone());

        (v,name)
        
    }

    pub fn add_vccsource(&mut self,controlling_node_1 : &Rc<Node> , controlling_node_2 : &Rc<Node> , multiplier : f64) -> (Rc<VCCSource>,String)
    {

        let name = self.next_name('G');
        let c = Rc::new(VCCSource { core: ElementCore::new(name.clone()), 
            dep_node_1: Rc::clone(controlling_node_1), 
            dep_node_2: Rc::clone(controlling_node_2), 
            multiplier : multiplier });

        self.push_element(c.clone());

        (c,name)
        
    }

    pub fn add_currentsensor(&mut self) -> (Rc<VoltageSource> , String) {

        let name = "V".to_string() + &self.next_name('S'); // VSx
        let vsense = Rc::new(VoltageSource { core: ElementCore::new(name.clone()), value:0.0 });
        self.push_element(vsense.clone());

        (vsense,name)

    }

    pub fn add_ccvsource(&mut self,controlling_current_sensor : &Rc<VoltageSource> , multiplier : f64) -> (Rc<CCVSource> , String) {

        let name = self.next_name('H');
        let ccvs = Rc::new(CCVSource {core : ElementCore::new(name.clone()) , 
            controlling_current_sensor : Rc::clone(controlling_current_sensor),
            multiplier : multiplier});
        self.push_element(ccvs.clone());

        (ccvs,name)

        

    }

    pub fn add_cccsource(&mut self,controlling_current_sensor : &Rc<VoltageSource> , multiplier : f64) -> (Rc<CCCSource> , String) {

        let name = self.next_name('F');
        let cccs = Rc::new(CCCSource {core : ElementCore::new(name.clone()) , 
            controlling_current_sensor : Rc::clone(controlling_current_sensor),
            multiplier : multiplier});
        self.push_element(cccs.clone());

        (cccs,name)

        

    }



    

    
}