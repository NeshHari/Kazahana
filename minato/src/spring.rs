//! A damped spring of unit mass, solved exactly, so that a late frame lands
//! where it should and the motion is the same at every refresh rate.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    pub at: f64,
    pub vel: f64,
    pub to: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pull {
    pub stiffness: f64,
    pub damping: f64,
}

impl Spring {
    pub fn still(at: f64) -> Self {
        Spring { at, vel: 0.0, to: at }
    }

    /// Goes there at once.
    pub fn jump(&mut self, to: f64) {
        *self = Spring::still(to);
    }

    /// Moves the value and the target alike: the way that is left, and the speed, stay as they are.
    pub fn shift(&mut self, by: f64) {
        self.at += by;
        self.to += by;
    }

    /// Moves on by `dt` seconds. True while it still moves by more than `near`.
    pub fn step(&mut self, dt: f64, pull: Pull, near: f64) -> bool {
        if pull.stiffness <= 0.0 {
            self.jump(self.to);
            return false;
        }
        let (x, v) = (self.at - self.to, self.vel);
        let w = pull.stiffness.sqrt();
        let half = pull.damping / 2.0;
        let gap = pull.stiffness - half * half;
        let e = (-half * dt).exp();
        let (nx, nv) = if gap > 1e-6 {
            let wd = gap.sqrt();
            let (s, c) = (wd * dt).sin_cos();
            let b = (v + half * x) / wd;
            (e * (x * c + b * s), e * ((b * wd - half * x) * c - (x * wd + half * b) * s))
        } else if gap < -1e-6 {
            let r = (-gap).sqrt();
            let (r1, r2) = (-half + r, -half - r);
            let a = (v - r2 * x) / (r1 - r2);
            let b = x - a;
            let (e1, e2) = ((r1 * dt).exp(), (r2 * dt).exp());
            (a * e1 + b * e2, a * r1 * e1 + b * r2 * e2)
        } else {
            let b = v + half * x;
            (e * (x + b * dt), e * (b - half * (x + b * dt)))
        };
        self.at = self.to + nx;
        self.vel = nv;
        if nx.abs() < near && (nv / w).abs() < near {
            self.jump(self.to);
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pull: Pull, steps: usize) -> Spring {
        let mut s = Spring { at: 0.0, vel: 300.0, to: 100.0 };
        for _ in 0..steps {
            s.step(0.12 / steps as f64, pull, 0.0);
        }
        s
    }

    #[test]
    fn one_long_step_equals_many_short_ones() {
        // looser than critical, critical, stiffer than critical
        for damping in [12.0, 40.0, 70.0] {
            let pull = Pull { stiffness: 400.0, damping };
            let (a, b) = (run(pull, 1), run(pull, 600));
            assert!((a.at - b.at).abs() < 1e-6 && (a.vel - b.vel).abs() < 1e-4, "{damping}: {a:?} {b:?}");
        }
    }

    #[test]
    fn turning_round_keeps_the_speed() {
        let pull = Pull { stiffness: 400.0, damping: 30.0 };
        let mut s = Spring { at: 0.0, vel: 0.0, to: 100.0 };
        s.step(0.05, pull, 0.01);
        let (at, vel) = (s.at, s.vel);
        s.to = 0.0;
        s.step(1e-6, pull, 0.0);
        assert!((s.at - at).abs() < 0.01 && (s.vel - vel).abs() < 0.2);
    }

    #[test]
    fn comes_to_rest_exactly() {
        let pull = Pull { stiffness: 400.0, damping: 30.0 };
        let mut s = Spring { at: 0.0, vel: 0.0, to: 100.0 };
        let mut n = 0;
        while s.step(1.0 / 60.0, pull, 0.1) {
            n += 1;
            assert!(n < 120);
        }
        assert_eq!(s, Spring::still(100.0));
    }

    #[test]
    fn no_stiffness_is_at_once() {
        let mut s = Spring { at: 0.0, vel: 5.0, to: 9.0 };
        assert!(!s.step(0.01, Pull::default(), 0.1));
        assert_eq!(s.at, 9.0);
    }
}
