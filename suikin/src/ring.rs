//! A queue from one thread to one other. Neither ever waits for the other, and neither takes memory
//! for it or gives some back: the thread that plays must do none of these.

use std::cell::UnsafeCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::*};

struct Ring<T> {
    slots: Box<[UnsafeCell<Option<T>>]>,
    /// How many were ever put in, and how many taken out.
    put: AtomicUsize,
    took: AtomicUsize,
}
// Safety: a slot belongs to `In` until `put` has passed it, and then to `Out` until `took` has. There is one of each.
unsafe impl<T: Send> Sync for Ring<T> {}
impl<T> Ring<T> {
    fn slot(&self, n: usize) -> *mut Option<T> {
        self.slots[n % self.slots.len()].get()
    }
}
pub struct In<T>(Arc<Ring<T>>);
pub struct Out<T>(Arc<Ring<T>>);

pub fn ring<T>(room: usize) -> (In<T>, Out<T>) {
    let slots = (0..room).map(|_| UnsafeCell::new(None)).collect();
    let ring = Arc::new(Ring { slots, put: AtomicUsize::new(0), took: AtomicUsize::new(0) });
    (In(ring.clone()), Out(ring))
}
impl<T> In<T> {
    /// Hands it back if there is no room.
    pub fn put(&mut self, what: T) -> Result<(), T> {
        let at = self.0.put.load(Relaxed);
        if at - self.0.took.load(Acquire) == self.0.slots.len() {
            return Err(what);
        }
        unsafe { *self.0.slot(at) = Some(what) };
        self.0.put.store(at + 1, Release);
        Ok(())
    }
}
impl<T> Out<T> {
    pub fn take(&mut self) -> Option<T> {
        if self.len() == 0 {
            return None;
        }
        let at = self.0.took.load(Relaxed);
        let what = unsafe { (*self.0.slot(at)).take() };
        self.0.took.store(at + 1, Release);
        what
    }
    /// How many there are to take.
    pub fn len(&self) -> usize {
        self.0.put.load(Acquire) - self.0.took.load(Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_arrives_once_and_in_order() {
        let (mut into, mut out) = ring(3);
        assert!(out.take().is_none());
        assert!((0..4).map(|n| into.put(Box::new(n))).eq([Ok(()), Ok(()), Ok(()), Err(Box::new(3))]) && out.len() == 3);
        while out.take().is_some() {}
        let many = if cfg!(miri) { 200 } else { 100_000 };
        std::thread::scope(|s| {
            s.spawn(move || {
                for mut n in (0..many).map(Box::new) {
                    while let Err(full) = into.put(n) {
                        n = full;
                        std::thread::yield_now();
                    }
                }
            });
            for n in 0..many {
                let got = std::iter::repeat_with(|| {
                    std::thread::yield_now();
                    out.take()
                })
                .flatten()
                .next();
                assert_eq!(got.as_deref(), Some(&n));
            }
        });
        assert!(out.take().is_none());
    }
}
