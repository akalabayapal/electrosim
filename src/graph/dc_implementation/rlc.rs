// Implementations of RLC in electrosim

use std::{
    collections::HashMap, sync::Arc
    };

use crate::{
    core::spice::reader::reader_dc::Variable, graph::elements::{BadValue, DcBehavior, Element, ElementCore, ElementType, Graph, ValueType}
};

// terminal 0 = value from ngspice, terminal 1 = its negative (current into each terminal)
// This is the current derivation implementation for the two terminal networks like R L or C
fn two_terminal(raw: &HashMap<String, Variable>, key: &str) -> Result<Vec<Vec<f64>>, String> {
    let var = raw.get(key).ok_or_else(|| format!("no current found for '{}'", key))?; 
     if var.values.is_empty() {
         return Err(format!("'{}' has no values", key));
     }
    Ok(var.values.iter().map(|&x| vec![x, -x]).collect())
}

// RLC structures
pub struct Resistor { core: ElementCore, value: f64 }
pub struct Capacitor { core: ElementCore, value: f64 }
pub struct Inductor { core: ElementCore, value: f64 }


// Trait implementations
impl Element for Resistor {

    fn core(&self) -> &ElementCore { &self.core }

    fn kind(&self) -> ElementType { ElementType::Resistor }

    fn kind_name(&self) -> &'static str {
        return "Resistor";
    }

    fn value(&self) -> f64 {self.value}

    fn dc_behavior(&self) -> DcBehavior { DcBehavior::Conducts }

    fn value_text(&self) -> String { self.value.to_string() }

    fn verify_and_get_bad_value(&self , values : &[f64]) -> Option<Vec<BadValue>> {

        let mut bad_val : Vec<BadValue> = Vec::new();

        for (index,val) in Iterator::enumerate(values.iter()) {
            if !val.is_finite(){
                bad_val.push(BadValue::ValueNotFinite(format!("The value at index : {} is not finite.", index)));
            }
            else if *val <= 0.0 {

                bad_val.push(BadValue::ValueZeroOrNegetive(format!("The value at index : {} is less than equal to 0.", index)));
                
            }
        }

        // send none if len = 0
        if bad_val.len() == 0 {
            return None;
        }

        return Some(bad_val);
        
    }
    
    fn current_dependent_on_raw(&self) -> bool {
        true
    }

    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] }

    fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<Vec<f64>>, String> {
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
    

      fn verify_and_get_bad_value(&self , values : &[f64]) -> Option<Vec<BadValue>> {

        let mut bad_val : Vec<BadValue> = Vec::new();

        for (index,val) in Iterator::enumerate(values.iter()) {
            if !val.is_finite(){
                bad_val.push(BadValue::ValueNotFinite(format!("The value at index : {} is not finite.", index)));
            }
            else if *val <= 0.0 {

                bad_val.push(BadValue::ValueZeroOrNegetive(format!("The value at index : {} is less than equal to 0.", index)));
                
            }
        }

        // send none if len = 0
        if bad_val.len() == 0 {
            return None;
        }

        return Some(bad_val);
    }

    fn current_dependent_on_raw(&self) -> bool {
        true
    }

    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] }
   fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<Vec<f64>>, String> {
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

     fn verify_and_get_bad_value(&self , values : &[f64]) -> Option<Vec<BadValue>> {

        let mut bad_val : Vec<BadValue> = Vec::new();

        for (index,val) in Iterator::enumerate(values.iter()) {
            if !val.is_finite(){
                bad_val.push(BadValue::ValueNotFinite(format!("The value at index : {} is not finite.", index)));
            }
            else if *val <= 0.0 {

                bad_val.push(BadValue::ValueZeroOrNegetive(format!("The value at index : {} is less than equal to 0.", index)));
                
            }
        }

        // send none if len = 0
        if bad_val.len() == 0 {
            return None;
        }

        return Some(bad_val);
    }

    fn current_dependent_on_raw(&self) -> bool {
        true
    }
    

    fn probes(&self) -> Vec<String> { vec![format!("@{}[i]", self.core.name)] }
    fn terminal_currents(&self, raw: &HashMap<String, Variable> , key : &String) -> Result<Vec<Vec<f64>>, String> {
        two_terminal(raw, key)
    }

}

// Impl them in graph function

impl Graph {
    pub fn add_resistor(&mut self, value: f64) -> Arc<Resistor> {
        let name = self.next_name('R');
        let r = Arc::new(Resistor { core: ElementCore::new(name.clone()), value : value });
    
        self.push_element(r.clone());

        r
    }

    pub fn add_capacitor(&mut self, value: f64) -> Arc<Capacitor> {
        let name =  self.next_name('C');
        let c = Arc::new(Capacitor { core:ElementCore::new(name.clone()),  value :value });
        self.push_element(c.clone());

        println!("Probe : {:?} Value : {}" , c.probes() ,c.value);
        
        c
    }

    pub fn add_inductor(&mut self, value: f64) -> Arc<Inductor> {
        let name =  self.next_name('L');
        let i = Arc::new(Inductor { core:ElementCore::new(name.clone()),  value :value });
        self.push_element(i.clone());
        i
    }
}