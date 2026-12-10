use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

use crate::{graph::elements::*, sync_cell::SyncCell};

impl Graph {
    

    pub fn next_name(&mut self, prefix: char) -> String {
        let n = self.counters.entry(prefix).or_insert(0);
        *n += 1;
        format!("{}{}", prefix, n) // R1, R2, C1, N1, ... never collides
    }

    pub fn add_node(&mut self) -> Arc<Node> {
        let name = self.next_name('N');
        let node = Arc::new(Node { name:name.clone() , uid_name :Uuid::new_v4().to_string()  , elements: SyncCell::new(Vec::new()) });
        self.push_node(Arc::clone(&node));
        node
    }

    pub fn set_gnd_node(&mut self, node: &Arc<Node>) { self.gnd_node = Some(Arc::clone(node)); }

    /// Generic on purpose: `&Arc<Resistor>` does not coerce to `&Arc<dyn Element>`,
    /// but a generic parameter accepts every element type.
    pub fn attach<E: Element + 'static>(
        &self,
        element: &Arc<E>,
        nodes: &[&Arc<Node>],
    ) -> Result<(), AttachError> {
        let dynamic: Arc<dyn Element> = element.clone();

        if !dynamic.core().nodes.borrow().is_empty() {
            return Err(AttachError::AlreadyAttached);
        }
        let expected = dynamic.terminal_count();
        if nodes.len() != expected {
            return Err(AttachError::WrongTerminalCount { expected, got: nodes.len() });
        }
        for i in 0..nodes.len() {
            for j in (i + 1)..nodes.len() {
                if Arc::ptr_eq(nodes[i], nodes[j]) {
                    return Err(AttachError::DuplicateNode);
                }
            }
        }

        // all checks passed: only now change anything
        for node in nodes {
            dynamic.core().nodes.borrow_mut().push(Arc::clone(node));
            node.elements.borrow_mut().push(Arc::clone(&dynamic));
        }
        Ok(())
    }

}