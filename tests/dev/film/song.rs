// "Slow Honey": a song of our own for the demo, made of nothing but sums, so nobody else has a right to it.
//   rustc -O song.rs && ./song out.wav [boost]
// 112 beats a minute. In bars: 0 opens, 8 the beat, 15 the quiet one, 16 all of it, 32 rests, 40 rises, 44 all of it again,
// 64 ends. The films are cut to these bars. "boost" is the same song with a little more to hold on to: a small tune of
// glass, warm keys off the beat, fingers that snap, bubbles for a drum. Without the word it is the song as it was first made.
use std::f32::consts::TAU;
const R: f32 = 48000.0;
const BPM: f32 = 112.0;
fn hz(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}
struct Rng(u32);
impl Rng {
    fn n(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}
// A state variable filter (trapezoidal): low, band, high.
#[derive(Clone, Copy, Default)]
struct Svf {
    a: f32,
    b: f32,
}
impl Svf {
    fn go(&mut self, x: f32, f: f32, q: f32) -> (f32, f32, f32) {
        let g = (std::f32::consts::PI * (f / R).min(0.45)).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * self.a + g * a1 * v3;
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v2, v1, x - k * v1 - v2)
    }
}
fn saw(p: f32, d: f32) -> f32 {
    let mut v = 2.0 * p - 1.0;
    if p < d {
        let t = p / d;
        v -= t + t - t * t - 1.0;
    } else if p > 1.0 - d {
        let t = (p - 1.0) / d;
        v -= t * t + t + t + 1.0;
    }
    v
}
type Bus = Vec<[f32; 2]>;
fn main() {
    let boost = std::env::args().nth(2).is_some();
    let beat = 60.0 / BPM;
    let bar = beat * 4.0;
    let bars = 72usize;
    let n = ((bars as f32 * bar + 3.0) * R) as usize;
    let mut rng = Rng(0x5EED);
    let zero = || vec![[0f32; 2]; n];
    // F maj9, G6, A m9, E m7 / C: warm, never quite home.
    let chords: [&[f32]; 8] = [
        &[53., 60., 64., 67., 72.],
        &[55., 59., 62., 64., 71.],
        &[57., 60., 64., 67., 71.],
        &[52., 59., 62., 67., 71.],
        &[53., 60., 64., 67., 69.],
        &[55., 59., 62., 67., 74.],
        &[48., 60., 64., 67., 74.],
        &[52., 59., 62., 66.9, 71.],
    ];
    let roots = [41., 43., 45., 40., 41., 43., 36., 40.];
    // The parts of the song, in bars: 0 opens, 8 warms, 14 rises, 16 first swell, 32 rests, 40 rises, 44 second swell, 64 ends.
    let drop = |b: usize| (16..32).contains(&b) || (44..64).contains(&b);
    let kick_on = |b: usize| (8..15).contains(&b) || drop(b) || (40..43).contains(&b);
    // Kick, and how much it makes room for itself.
    let mut kick = zero();
    let mut duck = vec![1f32; n];
    for b in 0..bars {
        if !kick_on(b) {
            continue;
        }
        for q in 0..4 {
            let s = ((b as f32 * bar + q as f32 * beat) * R) as usize;
            let soft = if drop(b) { 1.0 } else { 0.72 };
            let mut p = 0.0f32;
            for i in 0..(0.42 * R) as usize {
                if s + i >= n {
                    break;
                }
                let t = i as f32 / R;
                p += (47.0 + 105.0 * (-t * 38.0).exp() + 320.0 * (-t * 260.0).exp()) / R;
                let e = (-t * 7.5).exp() * (1.0 - (-t * 900.0).exp()) * ((0.42 - t) * 40.0).min(1.0);
                let v = ((p * TAU).sin() * 1.5).tanh() * e * soft;
                kick[s + i][0] += v;
                kick[s + i][1] += v;
            }
            for i in 0..(beat * R) as usize {
                if s + i >= n {
                    break;
                }
                let t = i as f32 / (beat * R);
                let g = 1.0 - soft * 0.82 * (1.0 - (t * 1.55).min(1.0)).powf(1.6);
                duck[s + i] = duck[s + i].min(g);
            }
        }
    }
    // Pads: five saws a voice, a filter that opens as the song does.
    let mut pad = zero();
    let bright = |b: f32| -> f32 {
        let b = b as f64;
        (match b {
            x if x < 8.0 => 420.0 + 60.0 * x,
            x if x < 14.0 => 900.0 + 110.0 * (x - 8.0),
            x if x < 16.0 => 1560.0 + 1500.0 * (x - 14.0),
            x if x < 32.0 => 3600.0,
            x if x < 40.0 => 1100.0 - 60.0 * (x - 32.0),
            x if x < 44.0 => 700.0 + 850.0 * (x - 40.0),
            x if x < 64.0 => 4300.0,
            x => (4300.0 - 520.0 * (x - 64.0)).max(300.0),
        }) as f32
    };
    for b in 0..bars {
        let c = chords[b % 8];
        let s = (b as f32 * bar * R) as usize;
        let len = (bar * R) as usize + 9000;
        let big = drop(b);
        for (vi, &note) in c.iter().enumerate() {
            let mut ph = [[0f32; 5]; 2];
            for x in ph.iter_mut().flatten() {
                *x = rng.n() * 0.5 + 0.5
            }
            let mut f = [Svf::default(); 2];
            for i in 0..len {
                if s + i >= n {
                    break;
                }
                let t = i as f32 / R;
                let e = (t / 0.09).min(1.0) * ((len - i) as f32 / 9000.0).min(1.0);
                // In the swells it breathes in short strokes.
                let step = (t / (beat / 4.0)) as usize;
                let open = if big {
                    [1., 1., 0.25, 1., 1., 0.3, 1., 0.8, 1., 1., 0.25, 1., 0.6, 1., 1., 0.4][step.min(15)]
                } else {
                    1.0
                };
                let cut = bright(b as f32 + t / bar) * (0.75 + 0.25 * (t * 0.9 + vi as f32).sin());
                for ch in 0..2 {
                    let mut v = 0.0;
                    for u in 0..5 {
                        let det = (u as f32 - 2.0) * 0.075 * if ch == 0 { 1.0 } else { -0.93 };
                        let d = hz(note + det) / R;
                        ph[ch][u] = (ph[ch][u] + d).fract();
                        v += saw(ph[ch][u], d);
                    }
                    let y = f[ch].go(v * 0.2, cut, 0.8).0;
                    f[ch].a *= 1.0;
                    pad[s + i][ch] += y * e * 0.17 * (0.45 + 0.55 * open);
                }
            }
        }
    }
    // Bass: a round sine with a little edge.
    let mut bass = zero();
    let mut p = 0f32;
    let mut lp = Svf::default();
    let mut env = 0f32;
    let mut pitch = hz(roots[0]);
    let beats = [1., 0., 0., 1., 0., 0., 1., 0., 0., 0., 1., 0., 0., 1., 0., 1.];
    for i in 0..n {
        let t = i as f32 / R;
        let b = (t / bar) as usize;
        if b >= bars {
            break;
        }
        let step = ((t % bar) / (beat / 4.0)) as usize;
        let within = (t % (beat / 4.0)) / (beat / 4.0);
        let on = if drop(b) {
            beats[step.min(15)] > 0.0 || (beats[(step.min(15) + 15) % 16] > 0.0 && within < 0.6)
        } else if kick_on(b) {
            step % 8 < 6
        } else {
            false
        };
        env += ((on as u8 as f32) - env) * if on { 0.004 } else { 0.0012 };
        let up = if drop(b) && (step == 10 || step == 15) { 12.0 } else { 0.0 };
        pitch += (hz(roots[b % 8] + up) - pitch) * 0.002;
        p = (p + pitch / R).fract();
        let raw = (p * TAU).sin() + 0.35 * saw(p, pitch / R);
        let y = lp.go(raw, 210.0 + 420.0 * env * if drop(b) { 1.0 } else { 0.3 }, 0.9).0;
        let v = (y * 1.5).tanh() * env * 0.42;
        bass[i] = [v, v];
    }
    // Plucks: two sines, one bending the other, like a drop into a glass.
    let mut pluck = zero();
    let mut put = |bus: &mut Bus, at: f32, note: f32, loud: f32, pan: f32, long: f32, sharp: f32| {
        let s = (at * R) as usize;
        let f = hz(note);
        for i in 0..(long * 4.5 * R) as usize {
            if s + i >= n {
                break;
            }
            let t = i as f32 / R;
            let e = (-t / long).exp() * (t * 700.0).min(1.0);
            let bend = 1.0 + 0.035 * (-t * 60.0).exp();
            let v = ((t * f * bend * TAU) + sharp * (-t / (long * 0.35)).exp() * (t * f * 2.0 * TAU).sin()).sin()
                * e
                * loud;
            bus[s + i][0] += v * (1.0 - pan * 0.6);
            bus[s + i][1] += v * (1.0 + pan * 0.6);
        }
    };
    let shape = [0, 2, 4, 1, 3, 4, 2, 3, 1, 4, 2, 0, 3, 4, 1, 2];
    for b in 0..bars {
        let c = chords[b % 8];
        let thin = b < 4 || (32..36).contains(&b) || b >= 68;
        for s in 0..16 {
            if thin && s % 2 == 1 {
                continue;
            }
            if !drop(b) && s % 4 == 3 && b % 2 == 0 {
                continue;
            }
            let note = c[shape[(s + b * 3) % 16]] + 12.0 + if (s + b) % 7 == 0 { 12.0 } else { 0.0 };
            let swing = if s % 2 == 1 { 0.012 } else { 0.0 };
            put(
                &mut pluck,
                b as f32 * bar + s as f32 * beat / 4.0 + swing,
                note,
                (0.085 + 0.035 * ((s * 5 + b) % 4) as f32 / 3.0) * if drop(b) { 0.8 } else { 1.0 },
                if s % 2 == 0 { -0.6 } else { 0.6 },
                0.16,
                1.1,
            );
        }
    }
    let mut keys = zero();
    let mut more = zero();
    if boost {
        // Two bars that anybody can hum, said four times, and each time they end another way. Small, high, and far behind.
        let hook = [
            (0., 76.),
            (0.75, 79.),
            (1.5, 76.),
            (2., 74.),
            (2.75, 72.),
            (3.5, 74.),
            (4., 74.),
            (5.5, 76.),
            (6., 74.),
            (7., 71.),
            (8., 76.),
            (8.75, 79.),
            (9.5, 81.),
            (10., 79.),
            (10.75, 76.),
            (11.5, 74.),
            (12., 76.),
            (13.5, 74.),
            (14., 71.),
            (16., 76.),
            (16.75, 79.),
            (17.5, 76.),
            (18., 81.),
            (18.75, 79.),
            (19.5, 76.),
            (20., 74.),
            (21.5, 76.),
            (22., 79.),
            (24., 76.),
            (24.75, 74.),
            (25.5, 72.),
            (26., 74.),
            (28., 71.),
        ];
        for (start, to, loud) in [
            (4f32, 16f32, 0.075f32),
            (8., 28., 0.085),
            (16., 32., 0.055),
            (24., 32., 0.07),
            (32., 32., 0.085),
            (44., 32., 0.055),
            (52., 32., 0.07),
            (64., 16., 0.08),
        ] {
            for &(at, note) in hook.iter().filter(|x| x.0 < to) {
                put(
                    &mut pluck,
                    start * bar + at * beat,
                    note + 12.0,
                    loud,
                    if (at as usize) % 2 == 0 { 0.3 } else { -0.3 },
                    0.34,
                    0.55,
                );
            }
        }
        // Warm keys that answer the beat.
        for b in 8..64 {
            if (32..40).contains(&b) || b == 15 || b == 43 {
                continue;
            }
            let c = chords[b % 8];
            for (q, g) in
                if drop(b) { &[(0.75f32, 0.8f32), (1.5, 1.0), (2.75, 0.8)][..] } else { &[(1.5, 0.8), (2.75, 0.6)][..] }
            {
                for (j, &note) in c.iter().take(4).enumerate() {
                    put(
                        &mut keys,
                        b as f32 * bar + q * beat + 0.007 * j as f32,
                        if note < 57. { note + 12. } else { note },
                        0.062 * g,
                        -0.5 + 0.33 * j as f32,
                        0.24,
                        0.7,
                    );
                }
            }
        }
        // Bubbles, tuned: each climbs as it gets smaller. And fingers, soft, with the clap and in the bars before there is one.
        let mut own = Rng(0xB0B);
        for b in 8..64 {
            if (32..40).contains(&b) || b == 15 || b == 43 {
                continue;
            }
            let c = chords[b % 8];
            for (k, s16) in [5, 13].iter().enumerate() {
                let s = ((b as f32 * bar + *s16 as f32 * beat / 4.0 + 0.012) * R) as usize;
                let (note, pan, mut p) = (c[(k + b) % 3 + 1] + 24.0, [0.5, -0.5][k], 0f32);
                for i in 0..(0.14 * R) as usize {
                    let t = i as f32 / R;
                    p += hz(note) * (0.72 + 3.0 * t) / R;
                    let v = (p * TAU).sin() * (-t * 30.0).exp() * (t * 900.0).min(1.0) * 0.07;
                    if s + i < n {
                        more[s + i][0] += v * (1.0 - pan);
                        more[s + i][1] += v * (1.0 + pan);
                    }
                }
            }
            for q in [1f32, 3.] {
                for (d, g, pan) in [(0f32, 1f32, -0.25f32), (0.012, 0.7, 0.3), (0.022, 0.5, 0.0)] {
                    let s = ((b as f32 * bar + q * beat + d) * R) as usize;
                    let mut f = Svf::default();
                    for i in 0..(0.1 * R) as usize {
                        let t = i as f32 / R;
                        let y = f.go(own.n(), 1900. + 400. * g, 2.6).1
                            * (-t * 52.0).exp()
                            * (t * 1500.0).min(1.0)
                            * 0.20
                            * g;
                        if s + i < n {
                            more[s + i][0] += y * (1.0 - pan);
                            more[s + i][1] += y * (1.0 + pan);
                        }
                    }
                }
            }
        }
    }
    // The tune, over the swells: long notes with room between them.
    let tune: [(f32, f32, f32); 26] = [
        (0., 76., 1.5),
        (1.5, 74., 0.5),
        (2., 72., 1.),
        (3., 67., 1.),
        (4., 74., 1.5),
        (5.5, 71., 0.5),
        (6., 67., 1.75),
        (8., 76., 1.5),
        (9.5, 79., 0.5),
        (10., 76., 1.),
        (11., 74., 1.),
        (12., 71., 2.5),
        (15., 67., 0.5),
        (15.5, 69., 0.5),
        (16., 72., 1.5),
        (17.5, 76., 0.5),
        (18., 79., 1.),
        (19., 76., 1.),
        (20., 74., 1.5),
        (21.5, 71., 0.5),
        (22., 74., 1.75),
        (24., 76., 1.),
        (25., 74., 1.),
        (26., 72., 1.75),
        (28., 71., 2.),
        (30., 67., 1.5),
    ];
    let mut lead = zero();
    for start in [16usize, 24, 44, 52, 56] {
        for &(at, note, long) in &tune {
            if start == 52 && at >= 16.0 {
                continue;
            }
            let s = ((start as f32 * bar + at * beat) * R) as usize;
            let len = ((long * beat + 0.25) * R) as usize;
            let (mut a, mut c) = (0f32, 0f32);
            let mut fl = Svf::default();
            for i in 0..len {
                if s + i >= n {
                    break;
                }
                let t = i as f32 / R;
                let e = (t / 0.03).min(1.0) * ((len - i) as f32 / (0.22 * R)).min(1.0);
                let vib = 0.12 * (t * 5.2 * TAU).sin() * (t * 2.0 - 0.5).clamp(0.0, 1.0);
                let f = hz(note + vib - 0.6 * (-t * 45.0).exp());
                a = (a + f / R).fract();
                c = (c + f * 1.004 / R).fract();
                let raw = 0.5 * saw(a, f / R) + 0.5 * saw(c, f / R) + 0.6 * (a * TAU).sin();
                let y = fl.go(raw, 900.0 + 1900.0 * (-t * 4.0).exp(), 1.1).0 * e * 0.115;
                lead[s + i][0] += y;
                lead[s + i][1] += y;
            }
        }
    }
    // Clap and hats.
    let mut air = zero();
    for b in 0..bars {
        if drop(b) || (12..15).contains(&b) {
            for q in [1, 3] {
                let s = ((b as f32 * bar + q as f32 * beat) * R) as usize;
                let mut f = Svf::default();
                for i in 0..(0.22 * R) as usize {
                    let t = i as f32 / R;
                    let e = (-t * 24.0).exp() * 0.6 + if t < 0.03 { (-(t % 0.011) * 330.0).exp() * 0.7 } else { 0.0 };
                    let y = f.go(rng.n(), 1650.0, 1.4).1 * e * 0.30;
                    if s + i < n {
                        air[s + i][0] += y * 0.9;
                        air[s + i][1] += y * 1.1;
                    }
                }
            }
        }
        if kick_on(b) && b >= 10 {
            for s16 in 0..16 {
                if !drop(b) && s16 % 4 != 2 {
                    continue;
                }
                let loud = [0.35, 0.18, 1.0, 0.28][s16 % 4] * 0.085;
                let long = if s16 % 4 == 2 { 26.0 } else { 70.0 };
                let s =
                    ((b as f32 * bar + s16 as f32 * beat / 4.0 + if s16 % 2 == 1 { 0.012 } else { 0.0 }) * R) as usize;
                let mut f = Svf::default();
                let pan = if s16 % 8 < 4 { 0.25 } else { -0.25 };
                for i in 0..(0.16 * R) as usize {
                    let t = i as f32 / R;
                    let y = f.go(rng.n(), 7800.0, 0.8).2 * (-t * long).exp() * loud;
                    if s + i < n {
                        air[s + i][0] += y * (1.0 - pan);
                        air[s + i][1] += y * (1.0 + pan);
                    }
                }
            }
        }
    }
    // A breath that rises into each swell, and falls out of it.
    for (from, to) in [(14.0, 16.0), (41.0, 44.0)] {
        let (s, e) = ((from * bar * R) as usize, (to * bar * R) as usize);
        let mut f = [Svf::default(); 2];
        for i in s..e {
            let t = (i - s) as f32 / (e - s) as f32;
            for ch in 0..2 {
                air[i][ch] += f[ch].go(rng.n(), 500.0 + 6500.0 * t * t, 1.6).1 * t * t * 0.13;
            }
        }
    }
    for at in [16.0f32, 44.0, 32.0, 64.0] {
        let s = (at * bar * R) as usize;
        let mut f = [Svf::default(); 2];
        for i in 0..(2.6 * R) as usize {
            let t = i as f32 / R;
            if s + i < n {
                for ch in 0..2 {
                    air[s + i][ch] +=
                        f[ch].go(rng.n(), 5200.0 * (-t * 1.1).exp() + 300.0, 0.7).0 * (-t * 1.9).exp() * 0.17;
                }
            }
        }
    }
    if boost {
        for i in 0..n {
            for ch in 0..2 {
                pad[i][ch] += keys[i][ch] * 0.75;
                air[i][ch] += more[i][ch];
            }
        }
    }
    // Echoes from side to side, and a room: eight lines that feed each other.
    let mut echo = zero();
    let d = (beat * 0.75 * R) as usize;
    for i in 0..n {
        let x = [pluck[i][0] + lead[i][0] * 0.5, pluck[i][1] + lead[i][1] * 0.5];
        let back = if i >= d { echo[i - d] } else { [0.0; 2] };
        echo[i] = [x[1] * 0.42 + back[1] * 0.46, x[0] * 0.42 + back[0] * 0.46];
    }
    let lens = [1427usize, 1777, 2039, 2399, 2777, 3209, 3659, 4127];
    let mut line: Vec<Vec<f32>> = lens.iter().map(|l| vec![0.0; *l]).collect();
    let mut damp = [0f32; 8];
    let mut out = zero();
    let mut hp = [Svf::default(); 2];
    for i in 0..n {
        let g = duck[i];
        let send = [
            (pad[i][0] * 0.5 + pluck[i][0] * 0.55 + echo[i][0] * 0.5 + lead[i][0] * 0.5 + air[i][0] * 0.35),
            (pad[i][1] * 0.5 + pluck[i][1] * 0.55 + echo[i][1] * 0.5 + lead[i][1] * 0.5 + air[i][1] * 0.35),
        ];
        let o: Vec<f32> = (0..8).map(|k| line[k][i % lens[k]]).collect();
        let sum: f32 = o.iter().sum::<f32>() * 0.25;
        let mut wet = [0f32; 2];
        for k in 0..8 {
            let v = (o[k] - sum) * 0.86;
            damp[k] += (v - damp[k]) * 0.42;
            line[k][i % lens[k]] = damp[k] + send[k % 2] * 0.35;
            wet[k % 2] += o[k] * 0.36;
        }
        for ch in 0..2 {
            let y = hp[ch].go(wet[ch], 190.0, 0.7).2;
            let v = kick[i][ch] * 0.62
                + bass[i][ch] * (0.25 + 0.75 * g)
                + (pad[i][ch] * 1.35 + pluck[i][ch] * 0.95 + echo[i][ch] * 0.7 + y) * (0.3 + 0.7 * g)
                + lead[i][ch] * (0.6 + 0.4 * g)
                + air[i][ch];
            out[i][ch] = v;
        }
    }
    let most = out.iter().flatten().fold(0f32, |m, v| m.max(v.abs()));
    eprintln!("peak {most}");
    let end = (bars as f32 * bar * R) as usize;
    let mut bytes = vec![];
    for (i, s) in out.iter().enumerate() {
        let fade = ((n - i) as f32 / (5.0 * R)).min(1.0) * (i as f32 / 400.0).min(1.0);
        for v in s {
            let v = (v * 1.25).tanh() * 0.86 * fade;
            bytes.extend(((v * 32000.0) as i16).to_le_bytes());
        }
    }
    let _ = end;
    let mut f = vec![];
    f.extend(b"RIFF");
    f.extend((36 + bytes.len() as u32).to_le_bytes());
    f.extend(b"WAVEfmt ");
    f.extend(16u32.to_le_bytes());
    f.extend(1u16.to_le_bytes());
    f.extend(2u16.to_le_bytes());
    f.extend(48000u32.to_le_bytes());
    f.extend(192000u32.to_le_bytes());
    f.extend(4u16.to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(b"data");
    f.extend((bytes.len() as u32).to_le_bytes());
    f.extend(&bytes);
    std::fs::write(std::env::args().nth(1).unwrap(), f).unwrap();
}
