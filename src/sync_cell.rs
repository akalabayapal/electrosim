use parking_lot::{RwLock, RwLockReadGuard, RwLockWriteGuard};

// For changing from Rc<> to RwLock so that Graph can cross thread boundary


// This is same as RefCell making it easier for changing
pub struct SyncCell<T>(RwLock<T>);

impl<T> SyncCell<T> {
    pub fn new(v: T) -> Self { Self(RwLock::new(v)) }
    pub fn borrow(&self) -> RwLockReadGuard<'_, T> { self.0.read() }
    pub fn borrow_mut(&self) -> RwLockWriteGuard<'_, T> { self.0.write() }
}