use std::{collections::HashMap, ptr, sync::Arc};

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
pub struct VCVSource {core : ElementCore ,dep_node_1 : Arc<Node> , dep_node_2 : Arc<Node> , multiplier : f64  }
pub struct VCCSource {core : ElementCore , dep_node_1: Arc<Node> , dep_node_2 : Arc<Node> , multiplier : f64  }


// Current dependent Sources
pub struct CCVSource {core : ElementCore ,controlling_current_sensor : Arc<VoltageSource> ,multiplier : f64 }
pub struct CCCSource {core : ElementCore ,controlling_current_sensor : Arc<VoltageSource> ,multiplier : f64 }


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
            return Ok(two_terminal(raw, &self.sweep_interupt().unwrap())?);
            
        }
        return Ok(vec![vec![self.value , -self.value]]);
    }

    fn sweep_interupt(&self) -> Option<String> {
        return Some("I-SWEEP".to_string());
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
    fn kind_name(&self) -> &'static str { "Voltage Controlled Voltage Source" }
    fn dc_behavior(&self) -> DcBehavior { DcBehavior::ForcesVoltage }
    fn is_dependent(&self) -> bool { true }
    fn value_text(&self) -> String { format!("DC VCVSource({} - {})", self.dep_node_1.name, self.dep_node_2.name) }
    fn allow_value(&self) -> (bool, bool, ValueType) { (true, false, ValueType::Real) }
    fn current_dependent_on_raw(&self) -> bool { true }
    fn value(&self) -> f64 { self.multiplier }
    fn probes(&self) -> Vec<String> { vec![] }

    fn terminal_currents(&self, raw: &HashMap<String, Variable>, key: &String) -> Result<Vec<Vec<f64>>, String> {
        two_terminal(raw, key)
    }

    fn validation_extra(&self, graph: &Graph) -> Vec<BaseReturnValidation> {
        let mut issues = Vec::new();

        for dep in [&self.dep_node_1, &self.dep_node_2] {
            if !graph.node_exists_by_name(&dep.name) {
                issues.push(BaseReturnValidation {
                    is_error: true,
                    error_type: Some(ErrorType::WiringIssue),
                    error_msg: Some(format!(
                        "Node with uid:{} and name:{} is not a part of this graph.",
                        dep.uid_name, dep.name
                    )),
                });
            } else if dep.elements.borrow().is_empty() {
                issues.push(BaseReturnValidation {
                    is_error: true,
                    error_type: Some(ErrorType::WiringIssue),
                    error_msg: Some(format!(
                        "Node with uid:{} and name:{} has no element (isolated) connected to it, hence its voltage cannot be determined. Connect it to the circuit graph before using it in a dependent source.",
                        dep.uid_name, dep.name
                    )),
                });
            }
        }

        issues
    }

    fn netlist_line(&self, gnd: Option<&Arc<Node>> , value : Option<Vec<f64>>) -> String {
        let resolve = |n: &Arc<Node>| match gnd {
            Some(g) if Arc::ptr_eq(n, g) => "0".to_string(),
            _ => n.name.clone(),
        };

        let nodes: Vec<String> = self.core().nodes.borrow().iter().map(resolve).collect();

        if value.is_none() {
        return format!(
            "{} {} {} {} {}",
            self.name(),
            nodes.join(" "),
            resolve(&self.dep_node_1),
            resolve(&self.dep_node_2),
            self.multiplier
        );
    }

    return format!("{} {} {} {} {}",
            self.name(),
            nodes.join(" "),
            resolve(&self.dep_node_1),
            resolve(&self.dep_node_2),
            value.unwrap()[0]
        ); 


    }
}

// Voltage Controlled Current Source
impl Element for VCCSource {
    fn core(&self) -> &ElementCore { &self.core }
    fn kind(&self) -> ElementType { ElementType::CurrentSource }
    fn kind_name(&self) -> &'static str { "Voltage Controlled Current Source" }
    fn dc_behavior(&self) -> DcBehavior { DcBehavior::ForcesCurrent }
    fn is_dependent(&self) -> bool { true }
    fn value_text(&self) -> String { format!("DC VCCSource({} - {})", self.dep_node_1.name, self.dep_node_2.name) }
    fn allow_value(&self) -> (bool, bool, ValueType) { (true, false, ValueType::Real) }
    fn current_dependent_on_raw(&self) -> bool { true }
    fn value(&self) -> f64 { self.multiplier }
    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] }

    fn terminal_currents(&self, raw: &HashMap<String, Variable>, key: &String) -> Result<Vec<Vec<f64>>, String> {
        two_terminal(raw, key)
    }

    fn validation_extra(&self, graph: &Graph) -> Vec<BaseReturnValidation> {
        let mut issues = Vec::new();

        for dep in [&self.dep_node_1, &self.dep_node_2] {
            if !graph.node_exists_by_name(&dep.name) {
                issues.push(BaseReturnValidation {
                    is_error: true,
                    error_type: Some(ErrorType::WiringIssue),
                    error_msg: Some(format!(
                        "Node with uid:{} and name:{} is not a part of this graph.",
                        dep.uid_name, dep.name
                    )),
                });
            } else if dep.elements.borrow().is_empty() {
                issues.push(BaseReturnValidation {
                    is_error: true,
                    error_type: Some(ErrorType::WiringIssue),
                    error_msg: Some(format!(
                        "Node with uid:{} and name:{} has no element (isolated) connected to it, hence its voltage cannot be determined. Connect it to the circuit graph before using it in a dependent source.",
                        dep.uid_name, dep.name
                    )),
                });
            }
        }

        issues
    }

    fn netlist_line(&self, gnd: Option<&Arc<Node>> , value : Option<Vec<f64>> ) -> String {
        let resolve = |n: &Arc<Node>| match gnd {
            Some(g) if Arc::ptr_eq(n, g) => "0".to_string(),
            _ => n.name.clone(),
        };

        let nodes: Vec<String> = self.core().nodes.borrow().iter().map(resolve).collect();

        if value.is_none() {
        
        return format!(
            "{} {} {} {} {}",
            self.name(),
            nodes.join(" "),
            resolve(&self.dep_node_1),
            resolve(&self.dep_node_2),
            self.multiplier
        )
    }

    return format!(
            "{} {} {} {} {}",
            self.name(),
            nodes.join(" "),
            resolve(&self.dep_node_1),
            resolve(&self.dep_node_2),
            value.unwrap()[0]
        )

    }
}

// Current Controlled Voltage Source
impl Element for CCVSource {
    fn core(&self) -> &ElementCore { &self.core }
    fn kind(&self) -> ElementType { ElementType::VoltageSource }
    fn kind_name(&self) -> &'static str { "Current Controlled Voltage Source" }
    fn dc_behavior(&self) -> DcBehavior { DcBehavior::ForcesVoltage }
    fn is_dependent(&self) -> bool { true }
    fn value_text(&self) -> String { format!("DC CCVSource({})", self.controlling_current_sensor.name()) }
    fn allow_value(&self) -> (bool, bool, ValueType) { (true, false, ValueType::Real) }
    fn current_dependent_on_raw(&self) -> bool { true }
    fn value(&self) -> f64 { self.multiplier }
    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] }

    fn validation_extra(&self, graph: &Graph) -> Vec<BaseReturnValidation> {
        let valid = graph
            .element_by_name(self.controlling_current_sensor.name())
            .is_some_and(|ele| {
                ptr::addr_eq(
                    Arc::as_ptr(ele) as *const (),
                    Arc::as_ptr(&self.controlling_current_sensor) as *const (),
                )
            });

        if valid {
            vec![]
        } else {
            vec![BaseReturnValidation {
                is_error: true,
                error_msg: Some(format!(
                    "The given current-sensor named: {} does not belong to this graph. It may belong to a different graph.",
                    self.controlling_current_sensor.name()
                )),
                error_type: Some(ErrorType::WiringIssue),
            }]
        }
    }

    fn terminal_currents(&self, raw: &HashMap<String, Variable>, key: &String) -> Result<Vec<Vec<f64>>, String> {
        two_terminal(raw, key)
    }

    fn netlist_line(&self, gnd: Option<&Arc<Node>> , value : Option<Vec<f64>>) -> String {

        let nodes: Vec<String> = self.core().nodes.borrow().iter()
            .map(|n| match gnd {
                Some(g) if Arc::ptr_eq(g, n) => "0".to_string(),
                _ => n.name.clone(),
            })
            .collect();

        if value.is_none() {
        
        return format!("{} {} {} {}", self.name(), nodes.join(" "), self.controlling_current_sensor.name(), self.multiplier);
        }
        return format!("{} {} {} {}", self.name(), nodes.join(" "), self.controlling_current_sensor.name(), value.unwrap()[0]);
    }
}

// Current Controlled Current Source
impl Element for CCCSource {
    fn core(&self) -> &ElementCore { &self.core }
    fn kind(&self) -> ElementType { ElementType::CurrentSource }
    fn kind_name(&self) -> &'static str { "Current Controlled Current Source" }
    fn dc_behavior(&self) -> DcBehavior { DcBehavior::ForcesCurrent }
    fn is_dependent(&self) -> bool { true }
    fn value_text(&self) -> String { format!("DC CCCSource({})", self.controlling_current_sensor.name()) }
    fn allow_value(&self) -> (bool, bool, ValueType) { (true, false, ValueType::Real) }
    fn current_dependent_on_raw(&self) -> bool { true }
    fn value(&self) -> f64 { self.multiplier }
    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] }

    fn validation_extra(&self, graph: &Graph) -> Vec<BaseReturnValidation> {
        let valid = graph
            .element_by_name(self.controlling_current_sensor.name())
            .is_some_and(|ele| {
                ptr::addr_eq(
                    Arc::as_ptr(ele) as *const (),
                    Arc::as_ptr(&self.controlling_current_sensor) as *const (),
                )
            });

        if valid {
            vec![]
        } else {
            vec![BaseReturnValidation {
                is_error: true,
                error_msg: Some(format!(
                    "The given current-sensor named: {} does not belong to this graph. It may belong to a different graph.",
                    self.controlling_current_sensor.name()
                )),
                error_type: Some(ErrorType::WiringIssue),
            }]
        }
    }

    fn terminal_currents(&self, raw: &HashMap<String, Variable>, key: &String) -> Result<Vec<Vec<f64>>, String> {
        two_terminal(raw, key)
    }

    fn netlist_line(&self, gnd: Option<&Arc<Node>> , value : Option<Vec<f64>> ) -> String {
        let nodes: Vec<String> = self.core().nodes.borrow().iter()
            .map(|n| match gnd {
                Some(g) if Arc::ptr_eq(g, n) => "0".to_string(),
                _ => n.name.clone(),
            })
            .collect();

        if value.is_none() {
        
        return format!("{} {} {} {}", self.name(), nodes.join(" "), self.controlling_current_sensor.name(), self.multiplier);
        }
        return format!("{} {} {} {}", self.name(), nodes.join(" "), self.controlling_current_sensor.name(), value.unwrap()[0]);
    }
}


// implement attachements of elements separately
impl Graph {


    pub fn add_isource(&mut self, value: f64) -> Arc<CurrentSource> {
        let name = self.next_name('I');
        let i = Arc::new(CurrentSource { core: ElementCore::new(name.clone()), value:value });
        self.push_element(i.clone());

        i
    }

    pub fn add_vsource(&mut self, value: f64) -> Arc<VoltageSource> {
        let name = self.next_name('V');
        let v = Arc::new(VoltageSource { core: ElementCore::new(name.clone()), value:value });
        self.push_element(v.clone());

        v
    }

    // dependent source
    pub fn add_vcvsource(&mut self,controlling_node_1 : &Arc<Node> , controlling_node_2 : &Arc<Node> , multiplier : f64) -> Arc<VCVSource>
    {

        let name = self.next_name('E');
        let v = Arc::new(VCVSource { core: ElementCore::new(name.clone()), 
            dep_node_1: Arc::clone(controlling_node_1), 
            dep_node_2: Arc::clone(controlling_node_2), 
            multiplier : multiplier });

        self.push_element(v.clone());

        v
        
    }

    pub fn add_vccsource(&mut self,controlling_node_1 : &Arc<Node> , controlling_node_2 : &Arc<Node> , multiplier : f64) -> Arc<VCCSource>
    {

        let name = self.next_name('G');
        let c = Arc::new(VCCSource { core: ElementCore::new(name.clone()), 
            dep_node_1: Arc::clone(controlling_node_1), 
            dep_node_2: Arc::clone(controlling_node_2), 
            multiplier : multiplier });

        self.push_element(c.clone());

        c
        
    }

    pub fn add_currentsensor(&mut self) -> Arc<VoltageSource> {

        let name = "V".to_string() + &self.next_name('S'); // VSx
        let vsense = Arc::new(VoltageSource { core: ElementCore::new(name.clone()), value:0.0 });
        self.push_element(vsense.clone());

        vsense

    }

    pub fn add_ccvsource(&mut self,controlling_current_sensor : &Arc<VoltageSource> , multiplier : f64) -> Arc<CCVSource> {
        

        let name = self.next_name('H');
        let ccvs = Arc::new(CCVSource {core : ElementCore::new(name.clone()) , 
            controlling_current_sensor : Arc::clone(controlling_current_sensor),
            multiplier : multiplier});
        self.push_element(ccvs.clone());

        ccvs

        

    }

    pub fn add_cccsource(&mut self,controlling_current_sensor : &Arc<VoltageSource> , multiplier : f64) -> Arc<CCCSource> {

        let name = self.next_name('F');
        let cccs = Arc::new(CCCSource {core : ElementCore::new(name.clone()) , 
            controlling_current_sensor : Arc::clone(controlling_current_sensor),
            multiplier : multiplier});
        self.push_element(cccs.clone());

        cccs

        

    }



    

    
}