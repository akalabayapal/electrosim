use std::{collections::HashMap, rc::Rc};

use crate::{core::spice::reader::Variable, graph::elements::*};

// terminal 0 = value from ngspice, terminal 1 = its negative (current into each terminal)
// This is the current derivation implementation for the two terminal networks like R L or C
fn two_terminal(raw: &HashMap<String, Variable>, key: &str) -> Result<Vec<f64>, String> {
    let var = raw.get(key).ok_or_else(|| format!("no current found for '{}'", key))?;
    let x = *var.values.first().ok_or_else(|| format!("'{}' has no values", key))?;
    Ok(vec![x, -x])

}


// ======================= Defination of elements =========================
pub struct Resistor { pub core: ElementCore, pub value: f64 }
pub struct Capacitor { pub core: ElementCore, pub value: f64 }
pub struct Inductor { pub core: ElementCore, pub value: f64 }
pub struct VoltageSource { pub core: ElementCore, pub value: f64 }
pub struct CurrentSource { pub core: ElementCore, pub value: f64 }
// =======================================================================


// Implementations of elements

impl Element for Resistor {

    fn core(&self) -> &ElementCore { &self.core }

    fn kind(&self) -> ElementType { ElementType::Resistor }

    fn kind_name(&self) -> &'static str {
        return "Resistor";
    }

    fn value(&self) -> f64 {self.value}

    fn dc_behavior(&self) -> DcBehavior { DcBehavior::Conducts }

    fn value_text(&self) -> String { self.value.to_string() }

    fn allow_value(&self) -> (bool,bool,ValueType) {
        return (false,false,ValueType::Real);
    }
    
    fn current_dependent_on_raw(&self) -> bool {
        true
    }

    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] }

    fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<f64>, String> {
        two_terminal(raw, key)
    }
  
    

}

impl Element for Capacitor {
    fn core(&self) -> &ElementCore { &self.core }
    fn kind(&self) -> ElementType { ElementType::Capacitor }
    fn kind_name(&self) -> &'static str {
        "Capacitor"
    }
    fn dc_behavior(&self) -> DcBehavior { DcBehavior::Open } 

    fn value(&self) -> f64 {self.value}
    fn value_text(&self) -> String { self.value.to_string() }
    fn allow_value(&self) -> (bool,bool,ValueType) {
        return (false,false,ValueType::Real);
    }
    fn current_dependent_on_raw(&self) -> bool {
        true
    }

    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] }
   fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<f64>, String> {
        two_terminal(raw, key)
    }

}

impl Element for Inductor {

    fn core(&self) -> &ElementCore { &self.core }
    fn kind(&self) -> ElementType { ElementType::Inductor }
    fn kind_name(&self) -> &'static str {
        "Inductor"
    }
    fn value(&self) -> f64 {self.value}
    fn dc_behavior(&self) -> DcBehavior { DcBehavior::ForcesVoltage }
    fn value_text(&self) -> String { self.value.to_string() }

    fn allow_value(&self) -> (bool,bool,ValueType) {
        return (false,false,ValueType::Real);
    }

    fn current_dependent_on_raw(&self) -> bool {
        true
    }
    

    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] }
    fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<f64>, String> {
        two_terminal(raw, key)
    }

}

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
        return (true,false,ValueType::Real);
    }
    fn current_dependent_on_raw(&self) -> bool {
        false
    }
    fn probes(&self) -> Vec<String> {vec![]}
    fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<f64>, String> {
        return Ok(vec![self.value , -self.value]);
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
        return (true,false,ValueType::Real);
    }
    fn current_dependent_on_raw(&self) -> bool {
        true
    }

    fn value(&self) -> f64 {self.value}

    fn probes(&self) -> Vec<String> { vec![] } // ngspice always saves i(v1) for sources
   fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<f64>, String> {
        two_terminal(raw, key)
    }

}

// implement attachements of elements separately
impl Graph {

    // Returns the concrete type, but stores it as `dyn Element`.
    pub fn add_resistor(&mut self, value: f64) -> (Rc<Resistor>,String) {
        let name = self.next_name('R');
        let r = Rc::new(Resistor { core: ElementCore::new(name.clone()), value : value });
    
        self.push_element(r.clone());
        (r,name)
    }

    pub fn add_capacitor(&mut self, value: f64) -> (Rc<Capacitor>,String) {
        let name =  self.next_name('C');
        let c = Rc::new(Capacitor { core:ElementCore::new(name.clone()),  value :value });
        self.push_element(c.clone());

        println!("PRobe : {:?} Value : {}" , c.probes() ,c.value);
        
        (c,name)
    }

    pub fn add_inductor(&mut self, value: f64) -> (Rc<Inductor>,String) {
        let name =  self.next_name('L');
        let i = Rc::new(Inductor { core:ElementCore::new(name.clone()),  value :value });
        self.push_element(i.clone());
        (i,name)
    }

    pub fn add_csource(&mut self, value: f64) -> (Rc<CurrentSource>,String) {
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

    
}