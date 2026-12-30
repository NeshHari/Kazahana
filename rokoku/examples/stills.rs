//! Pictures without a desktop, for looking at shapes, colours and movement while they are made:
//!   stills THEMES THEME WIDTHxHEIGHT SECONDS LASTS [dry] | ffmpeg -f rawvideo -pix_fmt rgb24 …
//! writes 60 pictures a second, from that second on, for as long as it says.
use rokoku::{
    dress::Dress,
    face::Face,
    shape::{Shapes, Want},
};
use std::{env, fs, io::Write, sync::Arc};
use utakata_face::look::Look;

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    let look = Look::of(&fs::read_to_string(format!("{}/{}.json", a[0], a[1])).unwrap(), None).unwrap();
    let (w, h) = a[2].split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())).unwrap();
    let (from, lasts): (u64, f64) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let mut f = Face::new(Dress { opacity: 1.0, ..Dress::of(&look) });
    f.water = a.len() < 6;
    f.resize(w, h, 1.0, false);
    f.cast(Arc::new(Shapes::find(&Want::of(&look)).unwrap()));
    f.calm = true;
    f.show(from, true);
    f.tick(1.0);
    f.calm = false;
    let mut out = std::io::stdout().lock();
    for n in 0..(lasts * 60.0) as u64 {
        f.show(from + n / 60, true);
        f.tick(1.0 / 60.0);
        let p = f.picture();
        let mut px = vec![0; p.whole().area() as usize];
        f.paint(&p, &mut px, &[p.whole()]);
        let rgb: Vec<u8> = px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
        // Whoever reads may have seen enough.
        if out.write_all(&rgb).is_err() {
            return;
        }
    }
}
