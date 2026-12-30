//! What a second costs: cost THEMES THEME WIDTHxHEIGHT. The time of each part, in milliseconds a second.
use rokoku::{
    dress::Dress,
    face::Face,
    shape::{Shapes, Want},
};
use std::{env, fs, sync::Arc, time::Instant};
use utakata_face::look::Look;

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    let look = Look::of(&fs::read_to_string(format!("{}/{}.json", a[0], a[1])).unwrap(), None).unwrap();
    let (w, h) = a[2].split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())).unwrap();
    let mut f = Face::new(Dress::of(&look));
    f.resize(w, h, 1.0, false);
    f.cast(Arc::new(Shapes::find(&Want::of(&look)).unwrap()));
    let mut old = f.picture();
    let mut px = vec![0; old.whole().area() as usize];
    let (mut spent, mut frames, mut painted) = ([0.0f64; 4], 0, 0);
    const SECONDS: u64 = 60;
    for n in 0..SECONDS * 60 {
        f.show(100 + n / 60, true);
        if !f.moving() {
            continue;
        }
        frames += 1;
        let mut at = Instant::now();
        let mut lap = |i: usize| spent[i] += std::mem::replace(&mut at, Instant::now()).elapsed().as_secs_f64() * 1e3;
        f.tick(1.0 / 60.0);
        lap(0);
        let p = f.picture();
        lap(1);
        let areas = p.changed(&old, &f);
        lap(2);
        f.paint(&p, &mut px, &areas);
        lap(3);
        painted += areas.iter().map(|a| a.area()).sum::<i64>();
        old = p;
    }
    let s = SECONDS as f64;
    let [t, p, c, d] = spent.map(|v| v / s);
    println!("{} frames a second, {} px each", frames / SECONDS, painted / frames as i64);
    println!("moving {t:.2} ms, picture {p:.2}, comparing {c:.2}, painting {d:.2}: {:.2} ms a second", t + p + c + d);
}
