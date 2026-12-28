//! Processor time of this thread, so that other programs on the machine do not count.
unsafe extern "C" {
    fn clock_gettime(clock: i32, to: *mut [i64; 2]) -> i32;
}
#[derive(Clone, Copy)]
pub struct Spent(f64);
impl Spent {
    pub fn now() -> Spent {
        const THREAD: i32 = 3;
        let mut t = [0; 2];
        // SAFETY: on 64 bits a timespec is two i64.
        unsafe { clock_gettime(THREAD, &mut t) };
        Spent(t[0] as f64 * 1e3 + t[1] as f64 / 1e6)
    }
    /// In milliseconds.
    pub fn since(self) -> f64 {
        Spent::now().0 - self.0
    }
}
