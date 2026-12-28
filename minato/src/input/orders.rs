//! Orders that the checks write to a pipe: made-up input, screens that come and go, and questions about what is there.
//! Nobody else can use them, see `listen_for_orders`.

use super::{Fingers, In, Pen, Pinch, Rest, Touch};
use crate::Minato;
use crate::devices::Kind;
use crate::tablets::Axes;
use calloop::{Interest, Mode as Poll, PostAction, generic::Generic};
use smithay::backend::input::{AxisSource, TabletToolCapabilities, TabletToolDescriptor, TabletToolType};
use smithay::wayland::tablet_manager::TabletDescriptor;
use std::io::Read;
use std::time::Duration;

/// Tests write orders to $XDG_RUNTIME_DIR/minato: `key logo+j`, `shot FILE`, `stats`, `windows`,
/// `screens`, `plug SIZE`, `unplug SCREEN`. The pipe exists only if MINATO_ORDERS is set, and only
/// its owner can write to it, as with the Wayland socket beside it.
pub fn listen_for_orders(q: &mut Minato) -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("MINATO_ORDERS").is_none() {
        return Ok(());
    }
    let path = std::path::Path::new(&std::env::var("XDG_RUNTIME_DIR")?).join("minato");
    let _ = std::fs::remove_file(&path);
    let c = std::ffi::CString::new(path.to_str().unwrap())?;
    // SAFETY: a plain call with a valid string.
    if unsafe { libc::mkfifo(c.as_ptr(), 0o600) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    use std::os::unix::fs::OpenOptionsExt;
    let pipe = std::fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NONBLOCK).open(&path)?;
    let mut rest = String::new();
    q.handle.insert_source(Generic::new(pipe, Interest::READ, Poll::Level), move |_, pipe, q| {
        let mut buf = [0u8; 4096];
        // SAFETY: the file is read, never replaced or closed.
        let pipe = unsafe { pipe.get_mut() };
        while let Ok(n) = pipe.read(&mut buf) {
            if n == 0 {
                break;
            }
            rest.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
        while let Some(end) = rest.find('\n') {
            let line: String = rest.drain(..=end).collect();
            q.order(line.trim());
        }
        Ok(PostAction::Continue)
    })?;
    Ok(())
}

impl Minato {
    /// The time of a made-up touchpad report. On a busy machine orders come late and all at once;
    /// a real touchpad stamps its reports itself, at least 8 ms apart.
    fn made_up_beat(&mut self, ms: u64) -> Duration {
        self.gear.beat = Duration::from(self.clock.now()).max(self.gear.beat + Duration::from_millis(ms));
        self.gear.beat
    }

    fn order(&mut self, line: &str) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let two = |a: &str, b: &str| Some((a.parse().ok()?, b.parse().ok()?));
        match words[..] {
            ["key", keys] => {
                let codes: Vec<u32> = keys.split('+').filter_map(code_of).collect();
                codes.iter().for_each(|c| self.input(In::Key(*c, true)));
                codes.iter().rev().for_each(|c| self.input(In::Key(*c, false)));
            }
            ["hold", key] => code_of(key).into_iter().for_each(|c| self.input(In::Key(c, true))),
            ["let", key] => code_of(key).into_iter().for_each(|c| self.input(In::Key(c, false))),
            ["pointer", x, y] => two(x, y).into_iter().for_each(|(x, y)| self.input(In::MoveTo(x, y))),
            ["move", x, y] => two(x, y).into_iter().for_each(|by| self.input(In::Move(by, by))),
            ["press", b] => self.input(In::Button(button_of(b), true)),
            ["release", b] => self.input(In::Button(button_of(b), false)),
            // notches of a wheel, down if more than 0
            ["wheel", n] => n.parse().into_iter().for_each(|n: f64| {
                self.input(In::Scroll {
                    x: None,
                    y: Some(n * 15.0),
                    steps: Some((0.0, n * 120.0)),
                    from: AxisSource::Wheel,
                    turned: false,
                });
            }),
            ["swipe", "down"] => self.input(In::Swipe(Fingers::Down(3))),
            ["swipe", "down", n] => n.parse().into_iter().for_each(|n| self.input(In::Swipe(Fingers::Down(n)))),
            ["swipe", "up"] => {
                let at = self.made_up_beat(0);
                self.input(In::Swipe(Fingers::Up(false, at)));
            }
            ["swipe", x, y] => two(x, y).into_iter().for_each(|(x, y)| {
                let at = self.made_up_beat(8);
                self.input(In::Swipe(Fingers::By(x, y, at)));
            }),
            // that many reports, 8 ms apart and the last one now, then the fingers are lifted
            ["flick", x, y, times] => {
                let (now, times): (Duration, u32) = (self.clock.now().into(), times.parse().unwrap_or(0));
                self.input(In::Swipe(Fingers::Down(3)));
                for (n, (x, y)) in (0..times).rev().zip(two(x, y).into_iter().cycle()) {
                    self.input(In::Swipe(Fingers::By(x, y, now.saturating_sub(Duration::from_millis(8) * n))));
                }
                self.input(In::Swipe(Fingers::Up(false, now)));
            }
            ["pinch", "down", n] => n.parse().into_iter().for_each(|n| self.input(In::Pinch(Pinch::Down(n)))),
            ["pinch", "up"] => self.input(In::Pinch(Pinch::Up(false))),
            ["pinch", scale, turn] => two(scale, turn)
                .into_iter()
                .for_each(|(scale, turn)| self.input(In::Pinch(Pinch::By { x: 0.0, y: 0.0, scale, turn }))),
            ["rest", "down", n] => n.parse().into_iter().for_each(|n| self.input(In::Rest(Rest::Down(n)))),
            ["rest", "up"] => self.input(In::Rest(Rest::Up(false))),
            // a finger's number, then its position on the touch screen, from 0 to 1
            ["touch", n, how, x, y] => {
                let at = two(x, y).and_then(|at| self.place_on(None, Kind::Touch, at));
                if let (Ok(n), Some(at)) = (n.parse(), at) {
                    self.input(In::Touch(n, if how == "down" { Touch::Down(at) } else { Touch::By(at) }));
                    self.input(In::Touch(n, Touch::Frame));
                }
            }
            ["touch", n, "up"] => n.parse().into_iter().for_each(|n| {
                self.input(In::Touch(n, Touch::Up));
                self.input(In::Touch(n, Touch::Frame));
            }),
            // position on the tablet, pressure, and what it does: there, down, up, press, release or away
            ["pen", x, y, pressure, what] => {
                let tool = TabletToolDescriptor {
                    tool_type: TabletToolType::Pen,
                    hardware_serial: 7,
                    hardware_id_wacom: 0,
                    capabilities: TabletToolCapabilities::PRESSURE | TabletToolCapabilities::TILT,
                };
                let tablet = TabletDescriptor { name: "made up".into(), usb_id: None, syspath: None };
                let at = two(x, y).and_then(|at| self.place_on(None, Kind::Tablet, at));
                let axes = Axes { pressure: pressure.parse().ok(), tilt: Some((10.0, -20.0)), ..Default::default() };
                let what = match what {
                    "down" => Pen::Tip(true),
                    "up" => Pen::Tip(false),
                    "press" => Pen::Button(0x14b, true),
                    "release" => Pen::Button(0x14b, false),
                    "away" => Pen::Away,
                    _ => Pen::There,
                };
                at.into_iter().for_each(|at| {
                    self.input(In::Pen(Box::new((tool.clone(), tablet.clone(), at, axes.clone(), what.clone()))))
                });
            }
            ["device", "add", kind, ..] => {
                Kind::of(kind).into_iter().for_each(|k| self.add_device(k, words[3..].join(" "), None))
            }
            ["device", "remove", ..] => self.device_went(|name, _| name == words[2..].join(" ")),
            ["device", "type", ..] => self.keys_from_named(&words[2..].join(" ")),
            ["devices"] => self.say_devices(),
            ["touched"] => self.say_touched(),
            ["lost"] => self.everything_up(),
            ["held"] => {
                let kb = self.keyboard.clone();
                let mut keys: Vec<u32> = kb.pressed_keys().iter().map(|k| k.raw() - 8).collect();
                keys.sort();
                let mods = kb.modifier_state();
                println!(
                    "held {keys:?} caps {} num {} focus {}",
                    mods.caps_lock,
                    mods.num_lock,
                    kb.current_focus().is_some()
                );
                self.say_pen();
            }
            ["colours"] => {
                for h in &self.heads {
                    let third =
                        h.gamma.as_ref().map(|t| t.chunks(t.len() / 3).map(|c| *c.last().unwrap()).collect::<Vec<_>>());
                    println!("colours of {}: {third:?}", h.output.name());
                }
            }
            ["shot", path] => self.shoot(0, path),
            ["shot", path, screen] => {
                if let Some(n) = self.heads.iter().position(|h| h.output.name() == screen) {
                    self.shoot(n, path);
                }
            }
            ["let-go"] => self.gpu.iter_mut().for_each(|g| g.let_go()),
            ["rounds"] => println!("rounds {}", std::mem::take(&mut self.river.rounds)),
            ["yutori"] => println!("{}", self.yutori.said()),
            ["memory"] => {
                println!("{} | woken {}", crate::memory::said(self), std::mem::take(&mut self.woken));
            }
            ["stats"] => {
                for h in &mut self.heads {
                    let refresh = h.refresh();
                    h.pace.hitches().iter().for_each(|w| println!("hitch: {w}"));
                    println!(
                        "stats: {} | blurs {} of {} pixels",
                        h.pace.report(refresh),
                        std::mem::take(&mut h.scene.blurs),
                        std::mem::take(&mut h.scene.blurred)
                    );
                }
            }
            // under a name: the same one again
            ["plug", size, ref name @ ..] if matches!(self.screens, crate::Screens::Headless) => {
                crate::headless::plug(self, crate::asked_size(size), name.first().copied())
            }
            ["unplug", screen] => {
                let id = self.heads.iter().chain(&self.spare).find(|h| h.output.name() == screen).map(|h| h.id);
                id.into_iter().for_each(|id| self.unplug(id));
            }
            ["lid", how] => self.lid_moves(how == "shut"),
            ["where"] => println!("pointer {:?}", self.pointer.current_location()),
            ["shape"] => println!("shape {:?}", self.cursor),
            ["seen"] => println!("the pointer is {}", if self.pointer_shown { "seen" } else { "away" }),
            ["screens"] => self.say_screens(),
            ["windows"] => {
                for w in &self.river.wins {
                    println!(
                        "window {} at {:?} drawn {:?} hidden {} full {} focused {}",
                        w.id,
                        w.goal(),
                        crate::scene::now_at(w, crate::scene::View::PLAIN),
                        w.look.hidden,
                        w.full_on.is_some(),
                        w.focused
                    );
                }
            }
            // Answered once everything asked for before has happened and been drawn.
            ["rest", word] => self.rests.push(word.to_string()),
            // Marks the end of the answers for whoever reads them.
            ["echo", word] => println!("{word}"),
            ["quit"] => self.end("an order"),
            _ => eprintln!("minato: not an order: {line}"),
        }
    }
    /// Answers `rest`: no key waits, the window manager has no more to do, every program has the size
    /// it was asked to take, and the last frame of a movement is drawn.
    pub fn say_rests(&mut self) {
        let still = !self.rests.is_empty()
            && !self.moving
            && !self.river.busy()
            && self.river.gate.is_none()
            && self.waiting_input.is_empty()
            && !self.river.wins.iter().any(|w| w.owes())
            && !self.heads.iter().any(|h| h.lit() && h.pace.wanted);
        if still {
            self.rests.drain(..).for_each(|word| println!("{word}"));
        }
    }
}

fn button_of(name: &str) -> u32 {
    match name {
        "right" => 0x111,
        "middle" => 0x112,
        _ => 0x110,
    }
}

/// The evdev code of a key, by its name on an American keyboard or by its number, as in #58.
fn code_of(name: &str) -> Option<u32> {
    if let Some(number) = name.strip_prefix('#') {
        return number.parse().ok();
    }
    let rows = [("1234567890-=", 2), ("qwertyuiop[]", 16), ("asdfghjkl;'`", 30), ("\\zxcvbnm,./", 43)];
    if name.len() == 1 {
        return rows.iter().find_map(|(row, from)| row.find(name).map(|n| from + n as u32));
    }
    Some(match name {
        "logo" => 125,
        "shift" => 42,
        "ctrl" => 29,
        "alt" => 56,
        "return" => 28,
        "escape" => 1,
        "space" => 57,
        "tab" => 15,
        "backspace" => 14,
        "left" => 105,
        "right" => 106,
        "up" => 103,
        "down" => 108,
        _ => {
            eprintln!("minato: no key {name}");
            return None;
        }
    })
}
