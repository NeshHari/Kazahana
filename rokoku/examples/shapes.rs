//! How long a font's figures take, and all ten of them in a row, large: shapes THEMES THEME >row.gray
//! The size of the picture is written beside the times.
use rokoku::shape::{Field, From, Shapes, Want};
use std::{env, fs, io::Write, time::Instant};
use utakata_face::look::Look;

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    let look = Look::of(&fs::read_to_string(format!("{}/{}.json", a[0], a[1])).unwrap(), None).unwrap();
    let begin = Instant::now();
    let s = Shapes::find(&Want::of(&look)).unwrap();
    let took = begin.elapsed();
    // Each row: a figure at rest, and on its way into the next.
    let ways: Vec<f32> = a.get(2).map_or(vec![0.0], |w| w.split(',').map(|w| w.parse().unwrap()).collect());
    let (mut f, mut out) = (Field::default(), vec![]);
    let begin = Instant::now();
    for way in &ways {
        let mut all = vec![];
        for n in 0..10 {
            match *way {
                0.0 => s.still(n, &mut f),
                way => s.melt(From::Figure(n), (n + 1) % 10, way, &mut f),
            }
            all.push(f.0.clone());
        }
        for y in 0..s.ny {
            out.extend(
                all.iter()
                    .flat_map(|f| f[y * s.nx..][..s.nx].iter())
                    .map(|d| ((d * Shapes::FINE + 0.5).clamp(0.0, 1.0) * 255.0) as u8),
            );
        }
    }
    eprintln!(
        "found in {took:?}, {} moments in {:?}: {}x{}",
        ways.len() * 10,
        begin.elapsed(),
        s.nx * 10,
        s.ny * ways.len()
    );
    std::io::stdout().write_all(&out).unwrap();
}
