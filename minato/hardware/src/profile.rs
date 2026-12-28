//! What a card is made of, read from a file in cards/, and the screens that hang on it.

use std::collections::HashMap;

pub const ATOMIC: u32 = 0x8000_0000;
pub const IMMUTABLE: u32 = 4;
pub const RANGE: u32 = 2;
pub const ENUM: u32 = 8;
pub const BLOB: u32 = 16;
pub const BITMASK: u32 = 32;
pub const OBJECT: u32 = 64;
pub const SIGNED: u32 = 128;

#[derive(Clone, Debug)]
pub struct Prop {
    pub name: String,
    pub flags: u32,
    pub range: Vec<u64>,
    pub names: Vec<(u64, String)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Crtc,
    Connector,
    Encoder,
    Plane,
}
pub struct Object {
    pub id: u32,
    pub kind: Kind,
    /// crtc: gamma size; encoder: type; connector: type; plane: 0 overlay, 1 primary, 2 cursor
    pub sort: u32,
    /// encoder and plane: the crtcs they can go to
    pub reach: u32,
    pub encoders: Vec<u32>,
    pub formats: Vec<u32>,
    pub modifiers: Vec<(u64, Vec<u32>)>,
}

#[derive(Default)]
pub struct Profile {
    pub driver: (String, String, [i32; 3]),
    pub caps: HashMap<String, u64>,
    pub atomic: bool,
    pub props: HashMap<u32, Prop>,
    pub objects: Vec<Object>,
    /// what each property of each object is at first
    pub values: HashMap<(u32, u32), u64>,
    /// the properties of an object, in order
    pub of: HashMap<u32, Vec<u32>>,
    pub blobs: HashMap<u32, Vec<u8>>,
    /// how the driver behaves, beyond its shape; see the file `habits`
    pub habits: HashMap<String, i64>,
    /// which release of NVIDIA's driver it is taken for; 0 for all others
    pub release: u32,
}

impl Profile {
    /// `name`: the file's, for habits of one card and not of all with its driver.
    /// `release` in the place of what the file says; `more`: habits that win over those of `habits`.
    pub fn read(text: &str, habits: &str, name: &str, release: Option<u32>, more: &str) -> Profile {
        let mut p = Profile::default();
        type Group = (Vec<u32>, Vec<(String, Vec<(u64, Vec<u32>)>)>);
        let mut groups: HashMap<u32, Group> = HashMap::new();
        let (mut next, hex) = (90_000, |w: &str| u32::from_str_radix(w, 16).unwrap());
        for line in text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let (what, rest) = line.split_once(' ').unwrap();
            let words: Vec<&str> = rest.split_whitespace().collect();
            let num = |n: usize| words[n].parse::<u32>().unwrap();
            let mut object = None;
            match what {
                "driver" => {
                    let mut parts = rest.split('|');
                    let mut part = || parts.next().unwrap().to_string();
                    p.driver = (part(), part(), Default::default());
                    part().split(' ').zip(&mut p.driver.2).for_each(|(w, v)| *v = w.parse().unwrap());
                }
                "release" => p.release = num(0),
                "cap" => drop(p.caps.insert(words[0].into(), words[1].parse().unwrap())),
                "client" => p.atomic |= words == ["ATOMIC", "1"],
                "formats" => {
                    let g = groups.entry(num(0)).or_default();
                    if words[1] == "plain" {
                        g.0 = words[2..].iter().map(|w| hex(w)).collect();
                    } else {
                        if g.1.last().is_none_or(|(n, _)| n != words[1]) {
                            g.1.push((words[1].into(), vec![]));
                        }
                        g.1.last_mut().unwrap().1.push((
                            u64::from_str_radix(words[2], 16).unwrap(),
                            words[3..].iter().map(|w| hex(w)).collect(),
                        ));
                    }
                }
                "prop" => {
                    let mut parts = rest.splitn(3, '|');
                    let (id, flags) = parts.next().unwrap().split_once(' ').unwrap();
                    let (name, values) = (parts.next().unwrap().to_string(), parts.next().unwrap());
                    let mut prop = Prop { name, flags: flags.parse().unwrap(), range: vec![], names: vec![] };
                    if prop.flags & (RANGE | SIGNED) != 0 {
                        prop.range =
                            values.split(',').filter_map(|v| v.parse::<i128>().ok()).map(|v| v as u64).collect();
                    } else if prop.flags & (ENUM | BITMASK) != 0 {
                        prop.names = values
                            .split(';')
                            .filter_map(|v| v.split_once('='))
                            .map(|(v, n)| (v.parse::<i128>().unwrap() as u64, n.to_string()))
                            .collect();
                    }
                    if prop.flags & 0xffc0 == OBJECT {
                        prop.range = vec![kind_of(&prop.name)];
                    }
                    p.props.insert(id.parse().unwrap(), prop);
                }
                "crtc" => {
                    object = Some((
                        Object {
                            id: num(0),
                            kind: Kind::Crtc,
                            sort: num(1),
                            reach: 0,
                            encoders: vec![],
                            formats: vec![],
                            modifiers: vec![],
                        },
                        2,
                    ))
                }
                "encoder" => {
                    object = Some((
                        Object {
                            id: num(0),
                            kind: Kind::Encoder,
                            sort: num(1),
                            reach: num(2),
                            encoders: vec![],
                            formats: vec![],
                            modifiers: vec![],
                        },
                        4,
                    ))
                }
                "connector" => {
                    let encoders = words[2].split(',').map(|e| e.parse().unwrap()).collect();
                    object = Some((
                        Object {
                            id: num(0),
                            kind: Kind::Connector,
                            sort: num(1),
                            reach: 0,
                            encoders,
                            formats: vec![],
                            modifiers: vec![],
                        },
                        3,
                    ));
                }
                "plane" => {
                    let g = &groups[&num(2)];
                    let modifiers =
                        g.1.iter().find(|(n, _)| n == "IN_FORMATS").map(|(_, m)| m.clone()).unwrap_or_default();
                    object = Some((
                        Object {
                            id: num(0),
                            kind: Kind::Plane,
                            sort: 0,
                            reach: num(1),
                            encoders: vec![],
                            formats: g.0.clone(),
                            modifiers,
                        },
                        3,
                    ));
                }
                _ => panic!("the profile has a line of no known kind: {line}"),
            }
            if let Some((mut o, from)) = object {
                for (id, value) in words[from..].iter().map(|w| w.split_once('=').unwrap()) {
                    let (id, mut value) = (id.parse::<u32>().unwrap(), value.parse::<i128>().unwrap() as u64);
                    let name = p.props[&id].name.clone();
                    // only for programs that ask for colour pipelines, and this card has none to give
                    if name == "COLOR_PIPELINE" {
                        continue;
                    }
                    if name == "type" {
                        o.sort = value as u32;
                    }
                    if let Some((_, m)) = Some(o.kind)
                        .filter(|k| *k == Kind::Plane)
                        .and_then(|_| groups.get(&num(2)))
                        .and_then(|g| g.1.iter().find(|(n, _)| *n == name))
                    {
                        next += 1;
                        value = next as u64;
                        p.blobs.insert(next, in_formats(&groups[&num(2)].0, m));
                    }
                    p.values.insert((o.id, id), value);
                    p.of.entry(o.id).or_default().push(id);
                }
                p.of.entry(o.id).or_default();
                p.objects.push(o);
            }
        }
        // A driver without atomic commits does not list these properties, but it keeps the values.
        type Needed = (&'static str, u32, [u64; 2]);
        let needed: [(Kind, &[Needed]); 3] = [
            (
                Kind::Plane,
                &[
                    ("FB_ID", OBJECT, [0, 0]),
                    ("CRTC_ID", OBJECT, [0, 0]),
                    ("SRC_X", RANGE, [0, 0xffffffff]),
                    ("SRC_Y", RANGE, [0, 0xffffffff]),
                    ("SRC_W", RANGE, [0, 0xffffffff]),
                    ("SRC_H", RANGE, [0, 0xffffffff]),
                    ("CRTC_X", SIGNED, [-0x80000000i64 as u64, 0x7fffffff]),
                    ("CRTC_Y", SIGNED, [-0x80000000i64 as u64, 0x7fffffff]),
                    ("CRTC_W", RANGE, [0, 0x7fffffff]),
                    ("CRTC_H", RANGE, [0, 0x7fffffff]),
                ],
            ),
            (Kind::Crtc, &[("ACTIVE", RANGE, [0, 1]), ("MODE_ID", BLOB, [0, 0])]),
            (Kind::Connector, &[("CRTC_ID", OBJECT, [0, 0])]),
        ];
        for (kind, names) in needed {
            for (name, flags, range) in names {
                let range = if *flags == OBJECT { &[kind_of(name)][..] } else { &range[..] };
                let ids: Vec<u32> =
                    p.objects.iter().filter(|o| o.kind == kind && p.find(o.id, name).is_none()).map(|o| o.id).collect();
                if !ids.is_empty() {
                    next += 1;
                    p.props.insert(
                        next,
                        Prop { name: name.to_string(), flags: flags | ATOMIC, range: range.to_vec(), names: vec![] },
                    );
                    for id in ids {
                        p.of.get_mut(&id).unwrap().push(next);
                        p.values.insert((id, next), 0);
                    }
                }
            }
        }
        // The screens were on when the card was recorded. Here it starts dark.
        for ((_, prop), value) in p.values.iter_mut() {
            if matches!(p.props[prop].name.as_str(), "ACTIVE" | "VRR_ENABLED")
                || p.props[prop].name.starts_with("SRC_")
                || p.props[prop].name.starts_with("CRTC_")
            {
                *value = 0;
            }
        }
        p.release = release.filter(|_| p.release > 0).unwrap_or(p.release);
        // `DRIVER NAME VALUE`, with * for every driver, or one card's name; the last that fits counts. DRIVER<560 and DRIVER>=560 mean its releases
        let means = |who: &str| match who.split_once(['<', '>']) {
            None => who == "*" || who == p.driver.0 || who == name,
            Some((driver, n)) => {
                driver == p.driver.0
                    && match n.strip_prefix('=') {
                        Some(n) => p.release >= n.parse().unwrap(),
                        None => p.release < n.parse().unwrap(),
                    }
            }
        };
        for w in habits
            .lines()
            .map(|l| l.split('#').next().unwrap().split_whitespace().collect::<Vec<_>>())
            .filter(|w| w.len() == 3)
        {
            if means(w[0]) {
                p.habits.insert(w[1].into(), w[2].parse().unwrap());
            }
        }
        for (n, v) in more.split_whitespace().filter_map(|w| w.split_once('=')) {
            p.habits.insert(n.into(), v.parse().unwrap());
        }
        p
    }

    pub fn find(&self, object: u32, name: &str) -> Option<u32> {
        self.of.get(&object)?.iter().copied().find(|p| self.props[p].name == name)
    }
    pub fn all(&self, kind: Kind) -> impl Iterator<Item = &Object> {
        self.objects.iter().filter(move |o| o.kind == kind)
    }
    pub fn object(&self, id: u32) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }
    pub fn habit(&self, name: &str) -> i64 {
        self.habits.get(name).copied().unwrap_or(0)
    }
    /// The modifiers that the primary plane takes for this format. The stand-in draws into these, too.
    pub fn drawn(&self, format: u32) -> Vec<u64> {
        self.all(Kind::Plane)
            .find(|p| p.sort == 1)
            .map(|p| p.modifiers.iter().filter(|(_, f)| f.contains(&format)).map(|m| m.0).collect())
            .unwrap_or_default()
    }
}

/// The kernel's number for the kind of object that a property names.
fn kind_of(name: &str) -> u64 {
    if name == "CRTC_ID" { 0xcccccccc } else { 0xfbfbfbfb }
}

/// The bytes of an IN_FORMATS property: a head, the formats, and for each modifier which of them.
fn in_formats(plain: &[u32], mods: &[(u64, Vec<u32>)]) -> Vec<u8> {
    let at = (24 + plain.len() * 4).next_multiple_of(8);
    let mut b: Vec<u8> =
        [1, 0, plain.len() as u32, 24, mods.iter().map(|m| place(plain, &m.1).len() as u32).sum(), at as u32]
            .iter()
            .flat_map(|w| w.to_ne_bytes())
            .collect();
    plain.iter().for_each(|f| b.extend(f.to_ne_bytes()));
    b.resize(at, 0);
    for (m, formats) in mods {
        for (first, bits) in place(plain, formats) {
            b.extend(bits.to_ne_bytes());
            b.extend(first.to_ne_bytes());
            b.extend(0u32.to_ne_bytes());
            b.extend(m.to_ne_bytes());
        }
    }
    b
}

/// Which of `plain` are in `formats`, sixty-four at a time.
fn place(plain: &[u32], formats: &[u32]) -> Vec<(u32, u64)> {
    plain
        .chunks(64)
        .enumerate()
        .map(|(n, c)| {
            (
                n as u32 * 64,
                c.iter().enumerate().filter(|(_, f)| formats.contains(f)).fold(0u64, |a, (i, _)| a | 1 << i),
            )
        })
        .filter(|b| b.1 != 0)
        .collect()
}

/// One screen: `WIDTHxHEIGHT[@HZ]`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Screen(pub u16, pub u16, pub u32);

impl Screen {
    pub fn read(text: &str) -> Option<Screen> {
        let (size, hz) = text.trim().split_once('@').unwrap_or((text.trim(), "60"));
        let (w, h) = size.split_once('x')?;
        Some(Screen(w.parse().ok()?, h.parse().ok()?, hz.parse().ok()?))
    }

    /// The mode, with the short blanking of today's screens.
    pub fn mode(self, preferred: bool) -> drm_sys::drm_mode_modeinfo {
        let Screen(w, h, hz) = self;
        let (across, down) = (w as u32 + 160, h as u32 + (h as u32 / 30).max(30));
        let mut m = drm_sys::drm_mode_modeinfo {
            clock: across * down * hz / 1000,
            hdisplay: w,
            hsync_start: w + 48,
            hsync_end: w + 80,
            htotal: across as u16,
            hskew: 0,
            vdisplay: h,
            vsync_start: h + 3,
            vsync_end: h + 8,
            vtotal: down as u16,
            vscan: 0,
            vrefresh: hz,
            flags: 5,
            type_: if preferred { 72 } else { 64 },
            name: [0; 32],
        };
        format!("{w}x{h}").bytes().zip(&mut m.name).for_each(|(b, n)| *n = b as _);
        m
    }

    /// Its own mode first, then two common smaller ones and its own size at 50 Hz.
    pub fn modes(self) -> Vec<drm_sys::drm_mode_modeinfo> {
        let more = [Screen(1280, 720, 60), Screen(1024, 768, 60), Screen(self.0, self.1, 50)];
        std::iter::once(self.mode(true))
            .chain(more.into_iter().filter(|m| *m != self && m.0 <= self.0 && m.1 <= self.1).map(|m| m.mode(false)))
            .collect()
    }

    /// What it says of itself: maker PLY (played), and its size.
    pub fn edid(self) -> Vec<u8> {
        let mut e = vec![0u8; 128];
        e[1..7].fill(255);
        e[8..10].copy_from_slice(&((16u16 << 10) | (12 << 5) | 25).to_be_bytes());
        (e[18], e[19], e[20], e[21], e[22], e[23]) = (1, 4, 0x80, 60, 34, 120);
        e[54 + 3] = 0xfc;
        e[59..72].fill(b' ');
        format!("Played {}\n", self.0).bytes().zip(&mut e[59..72]).for_each(|(b, t)| *t = b);
        e[127] = e.iter().fold(0u8, |a, b| a.wrapping_sub(*b));
        e
    }
}
