//! Writes down the shape of the graphics card of this machine, in the form of the files in
//! cards/: objects, properties, formats, limits. The stand-in can then take that shape.
//!
//!   shape [/dev/dri/cardN]
//!   shape --text        gives this console its letters and keys back, whoever took them
//!
//! It only asks and changes nothing. Of the screens it says maker, size and modes, no serial
//! numbers; of the machine nothing but the version of its kernel.

use drm_sys::*;
use std::collections::BTreeMap;
use std::os::fd::AsRawFd;

struct Dev(std::fs::File);
impl Dev {
    /// DRM_IOWR of this number, which is how all of these are.
    fn ask<T>(&self, nr: u32, v: &mut T) -> bool {
        let request = 3 << 30 | (size_of::<T>() as u32) << 16 | (b'd' as u32) << 8 | nr;
        // SAFETY: the number says how large the value is, and the kernel stays inside it and the lists it names.
        unsafe { libc::ioctl(self.0.as_raw_fd(), request as _, v as *mut T) == 0 }
    }
    fn text(&self, id: u32) -> Vec<u8> {
        let mut b = drm_mode_get_blob { blob_id: id, length: 0, data: 0 };
        if id == 0 || !self.ask(0xac, &mut b) {
            return vec![];
        }
        let mut v = vec![0u8; b.length as usize];
        b.data = v.as_mut_ptr() as u64;
        self.ask(0xac, &mut b);
        v
    }
    fn props(&self, id: u32, kind: u32) -> Vec<(u32, u64)> {
        let mut p = drm_mode_obj_get_properties {
            props_ptr: 0,
            prop_values_ptr: 0,
            count_props: 0,
            obj_id: id,
            obj_type: kind,
        };
        if !self.ask(0xb9, &mut p) {
            return vec![];
        }
        let (mut ids, mut values) = (vec![0u32; p.count_props as usize], vec![0u64; p.count_props as usize]);
        (p.props_ptr, p.prop_values_ptr) = (ids.as_mut_ptr() as u64, values.as_mut_ptr() as u64);
        self.ask(0xb9, &mut p);
        ids.into_iter().zip(values).collect()
    }
}
fn name(n: &[std::ffi::c_char]) -> String {
    n.iter().take_while(|c| **c != 0).map(|c| c.to_ne_bytes()[0] as char).collect()
}
fn list<T: Clone>(n: u32, zero: T) -> Vec<T> {
    vec![zero; n as usize]
}
fn word(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |w| u32::from_ne_bytes(w.try_into().unwrap()))
}

#[derive(Default)]
struct Told {
    props: BTreeMap<u32, (u32, String, String)>,
    groups: Vec<Vec<String>>,
}
impl Told {
    /// `P=V` for each property, and what the property is, once.
    fn of(&mut self, d: &Dev, id: u32, kind: u32) -> (String, BTreeMap<String, u64>) {
        let (mut said, mut named) = (vec![], BTreeMap::new());
        for (p, value) in d.props(id, kind) {
            // SAFETY: numbers and pointers, for which nothing is a value.
            let mut g: drm_mode_get_property = unsafe { std::mem::zeroed() };
            g.prop_id = p;
            if !d.ask(0xaa, &mut g) {
                continue;
            }
            let mut values = list(g.count_values, 0u64);
            let mut names = list(g.count_enum_blobs, drm_mode_property_enum { value: 0, name: [0; 32] });
            (g.values_ptr, g.enum_blob_ptr) = (values.as_mut_ptr() as u64, names.as_mut_ptr() as u64);
            d.ask(0xaa, &mut g);
            let plain = g.flags & 0xffc0 & !0x8000_0000;
            let of = if g.flags & (8 | 32) != 0 {
                names.iter().map(|n| format!("{}={}", n.value, name(&n.name))).collect::<Vec<_>>().join(";")
            } else if g.flags & 2 != 0 {
                values.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
            } else if plain == 128 {
                values.iter().map(|v| (*v as i64).to_string()).collect::<Vec<_>>().join(",")
            } else {
                String::new()
            };
            // numbers of blobs and objects mean nothing elsewhere
            let value_said = if g.flags & 16 != 0 || plain == 64 {
                "0".into()
            } else if plain == 128 {
                (value as i64).to_string()
            } else {
                value.to_string()
            };
            said.push(format!("{p}={value_said}"));
            named.insert(name(&g.name), value);
            self.props.insert(p, (g.flags, name(&g.name), of));
        }
        (said.join(" "), named)
    }
    fn group(&mut self, d: &Dev, plain: &[u32], named: &BTreeMap<String, u64>) -> usize {
        let hex = |f: &[u32]| f.iter().map(|f| format!("{f:08x}")).collect::<Vec<_>>().join(" ");
        let mut g = vec![format!("plain {}", hex(plain))];
        for n in ["IN_FORMATS", "IN_FORMATS_ASYNC"] {
            let b = d.text(named.get(n).copied().unwrap_or(0) as u32);
            if b.is_empty() {
                continue;
            }
            let formats: Vec<u32> = (0..word(&b, 8)).map(|n| word(&b, (word(&b, 12) + n * 4) as usize)).collect();
            for m in 0..word(&b, 16) {
                let at = (word(&b, 20) + m * 24) as usize;
                let (bits, first) = (word(&b, at) as u64 | (word(&b, at + 4) as u64) << 32, word(&b, at + 8) as usize);
                let its: Vec<u32> =
                    (0..64).filter(|n| bits >> n & 1 != 0).filter_map(|n| formats.get(first + n).copied()).collect();
                g.push(format!("{n} {:x} {}", word(&b, at + 16) as u64 | (word(&b, at + 20) as u64) << 32, hex(&its)));
            }
        }
        self.groups.iter().position(|o| *o == g).unwrap_or_else(|| {
            self.groups.push(g);
            self.groups.len() - 1
        })
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--text") {
        // KDSETMODE to KD_TEXT, KDSKBMODE to K_UNICODE; on anything but a console they do nothing
        // SAFETY: plain numbers.
        unsafe { (libc::ioctl(0, 0x4b3a, 0), libc::ioctl(0, 0x4b45, 3)) };
        return;
    }
    let path = std::env::args().nth(1).unwrap_or_else(|| {
        (0..64)
            .map(|n| format!("/dev/dri/card{n}"))
            .find(|p| std::path::Path::new(p).exists())
            .expect("a graphics card in /dev/dri")
    });
    let d =
        Dev(std::fs::OpenOptions::new().read(true).write(true).open(&path).unwrap_or_else(|e| panic!("{path}: {e}")));
    let (mut n, mut desc, mut date) = ([0u8; 64], [0u8; 128], [0u8; 64]);
    // SAFETY: as above.
    let mut v: drm_version = unsafe { std::mem::zeroed() };
    (v.name, v.name_len, v.desc, v.desc_len, v.date, v.date_len) =
        (n.as_mut_ptr().cast(), 63, desc.as_mut_ptr().cast(), 127, date.as_mut_ptr().cast(), 63);
    assert!(d.ask(0, &mut v), "{path} is no graphics card");
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim_end_matches('\0').to_string();
    let release = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    println!(
        "# {}, recorded with minato/hardware/report; Linux {}",
        text(&n),
        release.split(|c: char| !c.is_ascii_digit() && c != '.').next().unwrap_or("?")
    );
    let id = |f: &str| {
        std::fs::read_to_string(format!("/sys/class/drm/{}/device/{f}", path.rsplit('/').next().unwrap()))
            .unwrap_or_default()
            .trim()
            .to_string()
    };
    println!("# chip {} {}", id("vendor"), id("device"));
    println!("driver {}|{}|{} {} {}", text(&n), text(&desc), v.version_major, v.version_minor, v.version_patchlevel);
    let caps = [
        ("DUMB_BUFFER", 1),
        ("VBLANK_HIGH_CRTC", 2),
        ("DUMB_PREFERRED_DEPTH", 3),
        ("DUMB_PREFER_SHADOW", 4),
        ("PRIME", 5),
        ("TIMESTAMP_MONOTONIC", 6),
        ("ASYNC_PAGE_FLIP", 7),
        ("CURSOR_WIDTH", 8),
        ("CURSOR_HEIGHT", 9),
        ("ADDFB2_MODIFIERS", 0x10),
        ("PAGE_FLIP_TARGET", 0x11),
        ("CRTC_IN_VBLANK_EVENT", 0x12),
        ("SYNCOBJ", 0x13),
        ("SYNCOBJ_TIMELINE", 0x14),
        ("ATOMIC_ASYNC_PAGE_FLIP", 0x15),
    ];
    for (name, capability) in caps {
        let mut c = drm_get_cap { capability, value: 0 };
        d.ask(0x0c, &mut c);
        println!("cap {name} {}", c.value);
    }
    for (name, capability) in [
        ("STEREO_3D", 1),
        ("UNIVERSAL_PLANES", 2),
        ("ATOMIC", 3),
        ("ASPECT_RATIO", 4),
        ("WRITEBACK_CONNECTORS", 5),
        ("CURSOR_PLANE_HOTSPOT", 6),
    ] {
        // DRM_IOW, unlike the others
        let c = drm_set_client_cap { capability, value: 1 };
        // SAFETY: a value of the size that the number says.
        let ok =
            unsafe { libc::ioctl(d.0.as_raw_fd(), (1u32 << 30 | 16 << 16 | (b'd' as u32) << 8 | 0x0d) as _, &c) == 0 };
        println!("client {name} {}", ok as i32);
    }
    // SAFETY: as above.
    let mut r: drm_mode_card_res = unsafe { std::mem::zeroed() };
    d.ask(0xa0, &mut r);
    let (mut crtcs, mut plugs, mut encoders) =
        (list(r.count_crtcs, 0u32), list(r.count_connectors, 0u32), list(r.count_encoders, 0u32));
    (r.crtc_id_ptr, r.connector_id_ptr, r.encoder_id_ptr, r.count_fbs) =
        (crtcs.as_mut_ptr() as u64, plugs.as_mut_ptr() as u64, encoders.as_mut_ptr() as u64, 0);
    d.ask(0xa0, &mut r);
    let (mut told, mut lines, mut screens) = (Told::default(), vec![], vec![]);
    for id in crtcs {
        // SAFETY: as above.
        let mut c: drm_mode_crtc = unsafe { std::mem::zeroed() };
        c.crtc_id = id;
        d.ask(0xa1, &mut c);
        lines.push(format!("crtc {id} {} {}", c.gamma_size, told.of(&d, id, 0xcccccccc).0));
    }
    for id in encoders {
        let mut e =
            drm_mode_get_encoder { encoder_id: id, encoder_type: 0, crtc_id: 0, possible_crtcs: 0, possible_clones: 0 };
        d.ask(0xa6, &mut e);
        lines.push(format!("encoder {id} {} {} {}", e.encoder_type, e.possible_crtcs, e.possible_clones));
    }
    for id in plugs {
        // SAFETY: as above.
        let mut c: drm_mode_get_connector = unsafe { std::mem::zeroed() };
        c.connector_id = id;
        d.ask(0xa7, &mut c);
        // SAFETY: as above.
        let (mut e, mut modes) =
            (list(c.count_encoders, 0u32), list(c.count_modes, unsafe { std::mem::zeroed::<drm_mode_modeinfo>() }));
        (c.encoders_ptr, c.modes_ptr, c.count_props) = (e.as_mut_ptr() as u64, modes.as_mut_ptr() as u64, 0);
        d.ask(0xa7, &mut c);
        let (said, named) = told.of(&d, id, 0xc0c0c0c0);
        lines.push(format!(
            "connector {id} {} {} {said}",
            c.connector_type,
            e.iter().map(|e| e.to_string()).collect::<Vec<_>>().join(",")
        ));
        if c.connection == 1 {
            let edid = d.text(named.get("EDID").copied().unwrap_or(0) as u32);
            let maker: String = edid.get(8..10).map_or("unknown".into(), |m| {
                [10, 5, 0].iter().map(|s| (b'@' + (u16::from_be_bytes([m[0], m[1]]) >> s & 31) as u8) as char).collect()
            });
            let hz = |m: &drm_mode_modeinfo| m.clock as f64 * 1000.0 / (m.htotal as f64 * m.vtotal as f64).max(1.0);
            let first =
                modes.first().map_or("no mode".into(), |m| format!("{}x{} at {:.2} Hz", m.hdisplay, m.vdisplay, hz(m)));
            screens.push(format!("# screen on connector {id}: maker {maker}, {}x{} mm, first mode {first}, {} modes up to {:.0} Hz, variable refresh rate: {}", c.mm_width, c.mm_height, modes.len(), modes.iter().map(hz).fold(0.0, f64::max), named.get("vrr_capable").map_or("not known", |v| if *v == 1 { "yes" } else { "no" })));
        }
    }
    // SAFETY: as above.
    let mut p: drm_mode_get_plane_res = unsafe { std::mem::zeroed() };
    d.ask(0xb5, &mut p);
    let mut planes = list(p.count_planes, 0u32);
    p.plane_id_ptr = planes.as_mut_ptr() as u64;
    d.ask(0xb5, &mut p);
    for id in planes {
        // SAFETY: as above.
        let mut p: drm_mode_get_plane = unsafe { std::mem::zeroed() };
        p.plane_id = id;
        d.ask(0xb6, &mut p);
        let mut formats = list(p.count_format_types, 0u32);
        p.format_type_ptr = formats.as_mut_ptr() as u64;
        d.ask(0xb6, &mut p);
        let (said, named) = told.of(&d, id, 0xeeeeeeee);
        let g = told.group(&d, &formats, &named);
        lines.push(format!("plane {id} {} {g} {said}", p.possible_crtcs));
    }
    screens.iter().for_each(|s| println!("{s}"));
    told.groups.iter().enumerate().for_each(|(n, g)| g.iter().for_each(|l| println!("formats {n} {l}")));
    told.props.iter().for_each(|(id, (flags, name, values))| println!("prop {id} {flags}|{name}|{values}"));
    lines.iter().for_each(|l| println!("{l}"));
}
