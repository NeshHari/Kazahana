//! The keyboards, mice, touchpads, touch screens and tablets, and their settings. Those come from
//! two places: the window manager, over River's input management protocol (xmonad sets the key repeat
//! there), and a file, ~/.config/minato/input, which wins. Each line of the file names a device or a
//! kind of device, a setting and its value:
//!
//!   touchpad tap off
//!   mouse accel-speed -0.3
//!   keyboard layout us,de
//!   keyboard options grp:alt_shift_toggle,compose:ralt
//!   "Some Company Keyboard" layout de
//!   touch map-to-output DP-2
//!
//! The first word is keyboard, mouse, touchpad, touch or tablet, or a device's name in quotes (the
//! order `devices` prints the names). A name wins over a kind, a later line over an earlier one. The
//! file is read again when it changes. `KNOWN` lists every setting.
//!
//! ~/.config/minato/hyper has lines of the same kind. The desktop writes it, and `input` wins.

use crate::Minato;
use crate::input::In;
use crate::proto::devices::{
    river_input_device_v1::{self as device, RiverInputDeviceV1},
    river_input_manager_v1::{self as manager, RiverInputManagerV1},
};
use crate::typing::REAL;
use smithay::input::keyboard::{KeyboardTarget, LedState, XkbConfig};
use smithay::output::Output;
use smithay::reexports::input::{
    self as libinput, AccelProfile, ClickMethod, DeviceCapability, DeviceConfigError, DeviceConfigResult, ScrollMethod,
    SendEventsMode, TapButtonMap,
};
use smithay::utils::{Logical, Point, Rectangle, SERIAL_COUNTER};
use smithay::wayland::tablet_manager::{TabletDescriptor, TabletSeatTrait};
use std::path::PathBuf;
use std::time::SystemTime;
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, backend::ClientId};

/// Every setting, and the kinds of device that have it.
const KNOWN: [(&str, &str); 26] = [
    ("tap", "touchpad"),
    ("tap-button-map", "touchpad"),
    ("drag", "touchpad"),
    ("drag-lock", "touchpad"),
    ("dwt", "touchpad"),
    ("click-method", "touchpad"),
    ("natural-scroll", "touchpad mouse"),
    ("scroll-method", "touchpad mouse"),
    ("scroll-button", "touchpad mouse"),
    ("scroll-factor", "touchpad mouse"),
    ("accel-speed", "touchpad mouse"),
    ("accel-profile", "touchpad mouse"),
    ("left-handed", "touchpad mouse tablet"),
    ("middle-emulation", "touchpad mouse"),
    ("events", "touchpad mouse touch tablet keyboard"),
    ("map-to-output", "touch tablet mouse"),
    ("map-to-rectangle", "touch tablet mouse"),
    ("rules", "keyboard"),
    ("model", "keyboard"),
    ("layout", "keyboard"),
    ("variant", "keyboard"),
    ("options", "keyboard"),
    ("num-lock", "keyboard"),
    ("repeat-rate", "keyboard"),
    ("repeat-delay", "keyboard"),
    ("hyper", "keyboard"),
];
/// What a touchpad does unless the file says otherwise.
const TOUCHPAD: [(&str, &str); 3] = [("tap", "on"), ("natural-scroll", "on"), ("dwt", "on")];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Keyboard,
    Mouse,
    Touchpad,
    Touch,
    Tablet,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Keyboard => "keyboard",
            Kind::Mouse => "mouse",
            Kind::Touchpad => "touchpad",
            Kind::Touch => "touch",
            Kind::Tablet => "tablet",
        }
    }
    pub fn of(name: &str) -> Option<Kind> {
        [Kind::Keyboard, Kind::Mouse, Kind::Touchpad, Kind::Touch, Kind::Tablet].into_iter().find(|k| k.name() == name)
    }
}

/// One line of the file.
#[derive(Debug, PartialEq)]
struct Wish {
    who: Who,
    what: String,
    how: String,
}
#[derive(Debug, PartialEq)]
enum Who {
    All(Kind),
    Named(String),
}

/// The names that make an XKB keymap. Empty ones come from XKB_DEFAULT_LAYOUT and the like.
#[derive(Clone, Default, PartialEq, Debug)]
struct Keymap {
    rules: String,
    model: String,
    layout: String,
    variant: String,
    options: Option<String>,
    /// `caps` or `escape`, see hyper.rs. Empty if Caps Lock stays as it is.
    hyper: String,
}

pub struct Dev {
    id: u32,
    name: String,
    kind: Kind,
    /// None for a made-up device (`device add`).
    raw: Option<libinput::Device>,
    objs: Vec<RiverInputDeviceV1>,
    /// Keys per second and the delay in ms, as the window manager set them.
    repeat: Option<(i32, i32)>,
    scroll: f64,
    on: Option<Output>,
    within: Option<Rectangle<i32, Logical>>,
    keymap: Keymap,
    /// The layout that was active when this keyboard was last in use.
    group: u32,
}

#[derive(Default)]
pub struct Devices {
    list: Vec<Dev>,
    last: u32,
    managers: Vec<RiverInputManagerV1>,
    wishes: Vec<Wish>,
    read: [Option<SystemTime>; 2],
    /// The keyboard whose keymap is in use, and the one the last key came from.
    typing: u32,
    came: u32,
}

/// One device can be of several kinds: some keyboards are a mouse as well.
fn kinds(d: &libinput::Device) -> Vec<Kind> {
    let has = |c| d.has_capability(c);
    let mut all = vec![];
    if has(DeviceCapability::Keyboard) {
        all.push(Kind::Keyboard);
    }
    if has(DeviceCapability::Pointer) {
        // only a touchpad can be tapped
        all.push(if d.config_tap_finger_count() > 0 { Kind::Touchpad } else { Kind::Mouse });
    }
    if has(DeviceCapability::Touch) {
        all.push(Kind::Touch);
    }
    if has(DeviceCapability::TabletTool) {
        all.push(Kind::Tablet);
    }
    all
}

/// The device's name. libinput's own `name()` panics on invalid UTF-8, which Bluetooth devices do
/// have: a long name is cut off in the middle of a character.
fn name_of(d: &libinput::Device) -> String {
    use smithay::reexports::input::{AsRaw, ffi};
    // SAFETY: the name is there for as long as the device is, and is copied.
    let name = unsafe { std::ffi::CStr::from_ptr(ffi::libinput_device_get_name(d.as_raw() as *mut _)) };
    name.to_string_lossy().into_owned()
}

pub fn about_tablet(d: &libinput::Device) -> TabletDescriptor {
    use smithay::backend::input::Device;
    TabletDescriptor { name: name_of(d), usb_id: Device::usb_id(d), syspath: Device::syspath(d) }
}

/// The desktop's file, and the user's.
fn files() -> Option<[PathBuf; 2]> {
    let base = std::env::var_os("XDG_CONFIG_HOME").filter(|p| !p.is_empty()).map(PathBuf::from);
    let base = base.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(["minato/hyper", "minato/input"].map(|f| base.join(f)))
}

/// The valid lines, and an error for each of the others.
fn wishes(text: &str) -> (Vec<Wish>, Vec<String>) {
    let (mut good, mut bad) = (vec![], vec![]);
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let read = || {
            let (who, rest) = if let Some(l) = line.strip_prefix('"') {
                let (name, rest) = l.split_once('"').ok_or("a quote is missing")?;
                (Who::Named(name.into()), rest)
            } else {
                let (kind, rest) =
                    line.split_once(char::is_whitespace).ok_or("it needs a device, a setting and a value")?;
                (Who::All(Kind::of(kind).ok_or("no such kind of device")?), rest)
            };
            let (what, how) =
                rest.trim().split_once(char::is_whitespace).ok_or("it needs a device, a setting and a value")?;
            let on = KNOWN.iter().find(|k| k.0 == what).ok_or("no such setting")?.1;
            if matches!(&who, Who::All(k) if !on.split(' ').any(|o| o == k.name())) {
                return Err("this kind of device has no such setting");
            }
            let how = how.trim().to_string();
            fits(what, &how).then_some(()).ok_or("the setting cannot have this value")?;
            Ok(Wish { who, what: what.into(), how })
        };
        match read() {
            Ok(w) => good.push(w),
            Err(e) => bad.push(format!("line {}: {e}: {line}", n + 1)),
        }
    }
    (good, bad)
}

fn fits(what: &str, how: &str) -> bool {
    let number = |from: f64, to: f64| how.parse::<f64>().is_ok_and(|n| (from..=to).contains(&n));
    match what {
        "tap" | "drag" | "drag-lock" | "dwt" | "natural-scroll" | "left-handed" | "middle-emulation" | "num-lock" => {
            matches!(how, "on" | "off")
        }
        "hyper" => matches!(how, "caps" | "escape" | "off"),
        "tap-button-map" => matches!(how, "lrm" | "lmr"),
        "click-method" => matches!(how, "button-areas" | "clickfinger" | "none"),
        "scroll-method" => matches!(how, "two-finger" | "edge" | "on-button-down" | "none"),
        "accel-profile" => matches!(how, "flat" | "adaptive"),
        "events" => matches!(how, "on" | "off" | "off-with-mouse"),
        "accel-speed" => number(-1.0, 1.0),
        "scroll-factor" => number(0.0, 100.0),
        "scroll-button" => how.parse::<u32>().is_ok(),
        "repeat-rate" | "repeat-delay" => how.parse::<i32>().is_ok_and(|n| n >= 0),
        "map-to-rectangle" => rectangle(how).is_some(),
        // xkbcommon panics at a NUL byte, which a file can hold if the power went while it was written
        _ => !how.contains('\0'),
    }
}

fn rectangle(how: &str) -> Option<Rectangle<i32, Logical>> {
    let n: Vec<i32> = how.split_whitespace().map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let [x, y, w, h] = n[..] else { return None };
    (w > 0 && h > 0).then(|| Rectangle::new((x, y).into(), (w, h).into()))
}

impl Devices {
    fn wish(&self, d: &Dev, what: &str) -> Option<&str> {
        let last = |named: bool| {
            self.wishes.iter().rev().find(|w| {
                w.what == what
                    && match &w.who {
                        Who::Named(n) => named && *n == d.name,
                        Who::All(k) => !named && *k == d.kind,
                    }
            })
        };
        last(true).or_else(|| last(false)).map(|w| w.how.as_str())
    }

    /// Sets everything libinput has a setting for, asked for or not: a line taken out of the file
    /// brings back the default.
    fn set_up(&self, d: &Dev) {
        let Some(mut raw) = d.raw.clone() else { return };
        let wish = |what: &str| {
            self.wish(d, what)
                .or_else(|| TOUCHPAD.iter().find(|t| d.kind == Kind::Touchpad && t.0 == what).map(|t| t.1))
        };
        let on = |what: &str, else_: bool| wish(what).map_or(else_, |h| h == "on");
        let say = |what: &str, r: DeviceConfigResult| match r {
            // a mouse that has no tapping is no error, unless the file asks for it
            Err(DeviceConfigError::Unsupported) if self.wish(d, what).is_none() => {}
            Err(e) => eprintln!("minato: {} of {}: {e:?}", what, d.name),
            Ok(()) => {}
        };
        let events = match wish("events") {
            Some("off") => SendEventsMode::DISABLED,
            Some("off-with-mouse") => SendEventsMode::DISABLED_ON_EXTERNAL_MOUSE,
            _ => SendEventsMode::ENABLED,
        };
        say("events", raw.config_send_events_set_mode(events));
        if raw.config_left_handed_is_available() {
            say("left-handed", raw.config_left_handed_set(on("left-handed", raw.config_left_handed_default())));
        }
        if !matches!(d.kind, Kind::Mouse | Kind::Touchpad) {
            return;
        }
        if raw.config_tap_finger_count() > 0 {
            say("tap", raw.config_tap_set_enabled(on("tap", raw.config_tap_default_enabled())));
            say(
                "tap-button-map",
                raw.config_tap_set_button_map(if wish("tap-button-map") == Some("lmr") {
                    TapButtonMap::LeftMiddleRight
                } else {
                    TapButtonMap::LeftRightMiddle
                }),
            );
            say("drag", raw.config_tap_set_drag_enabled(on("drag", raw.config_tap_default_drag_enabled())));
            say(
                "drag-lock",
                raw.config_tap_set_drag_lock_enabled(on("drag-lock", raw.config_tap_default_drag_lock_enabled())),
            );
        }
        if raw.config_dwt_is_available() {
            say("dwt", raw.config_dwt_set_enabled(on("dwt", raw.config_dwt_default_enabled())));
        }
        if raw.config_scroll_has_natural_scroll() {
            say(
                "natural-scroll",
                raw.config_scroll_set_natural_scroll_enabled(on(
                    "natural-scroll",
                    raw.config_scroll_default_natural_scroll_enabled(),
                )),
            );
        }
        if raw.config_middle_emulation_is_available() {
            say(
                "middle-emulation",
                raw.config_middle_emulation_set_enabled(on(
                    "middle-emulation",
                    raw.config_middle_emulation_default_enabled(),
                )),
            );
        }
        if raw.config_accel_is_available() {
            let profile = match wish("accel-profile") {
                Some("flat") => Some(AccelProfile::Flat),
                Some(_) => Some(AccelProfile::Adaptive),
                None => raw.config_accel_default_profile(),
            };
            if let Some(p) = profile {
                say("accel-profile", raw.config_accel_set_profile(p));
            }
            say(
                "accel-speed",
                raw.config_accel_set_speed(
                    wish("accel-speed").and_then(|s| s.parse().ok()).unwrap_or(raw.config_accel_default_speed()),
                ),
            );
        }
        let click = match wish("click-method") {
            Some("clickfinger") => Some(ClickMethod::Clickfinger),
            Some("button-areas") => Some(ClickMethod::ButtonAreas),
            Some(_) => None,
            None => raw.config_click_default_method(),
        };
        if let Some(m) = click.filter(|_| !raw.config_click_methods().is_empty()) {
            say("click-method", raw.config_click_set_method(m));
        }
        let scroll = match wish("scroll-method") {
            Some("two-finger") => Some(ScrollMethod::TwoFinger),
            Some("edge") => Some(ScrollMethod::Edge),
            Some("on-button-down") => Some(ScrollMethod::OnButtonDown),
            Some(_) => Some(ScrollMethod::NoScroll),
            None => raw.config_scroll_default_method(),
        };
        if let Some(m) = scroll {
            say("scroll-method", raw.config_scroll_set_method(m));
        }
        if raw.config_scroll_methods().contains(&ScrollMethod::OnButtonDown) {
            say(
                "scroll-button",
                raw.config_scroll_set_button(
                    wish("scroll-button").and_then(|b| b.parse().ok()).unwrap_or(raw.config_scroll_default_button()),
                ),
            );
        }
    }

    fn keymap(&self, d: &Dev) -> Keymap {
        let word = |what| self.wish(d, what).unwrap_or_default().to_string();
        let hyper = self.wish(d, "hyper").filter(|h| *h != "off").unwrap_or_default().to_string();
        Keymap {
            rules: word("rules"),
            model: word("model"),
            layout: word("layout"),
            variant: word("variant"),
            options: self.wish(d, "options").map(String::from),
            hyper,
        }
    }

    fn repeat(&self, d: &Dev) -> (i32, i32) {
        let asked = d.repeat.unwrap_or((25, 600));
        let number = |what, else_| self.wish(d, what).and_then(|n| n.parse().ok()).unwrap_or(else_);
        (number("repeat-rate", asked.0), number("repeat-delay", asked.1))
    }

    fn of_raw(&self, raw: &libinput::Device, kind: impl Fn(Kind) -> bool) -> Option<&Dev> {
        self.list.iter().find(|d| kind(d.kind) && d.raw.as_ref() == Some(raw))
    }

    /// How much further, or less far, a wheel or touchpad scrolls.
    pub fn scroll_factor(&self, raw: &libinput::Device) -> f64 {
        self.of_raw(raw, |k| matches!(k, Kind::Mouse | Kind::Touchpad))
            .map_or(1.0, |d| self.wish(d, "scroll-factor").and_then(|f| f.parse().ok()).unwrap_or(d.scroll))
    }

    pub fn any(&self, kind: Kind) -> bool {
        self.list.iter().any(|d| d.kind == kind)
    }

    /// All keyboards share caps lock and num lock, so they share the LEDs too.
    pub fn lights(&self, leds: LedState) {
        for mut raw in self.list.iter().filter(|d| d.kind == Kind::Keyboard).filter_map(|d| d.raw.clone()) {
            raw.led_update(leds.into());
        }
    }
}

impl Minato {
    pub fn device_came(&mut self, raw: libinput::Device) {
        for kind in kinds(&raw) {
            self.add_device(kind, name_of(&raw), Some(raw.clone()));
        }
        // a new keyboard starts with its LEDs off
        self.gear.devices.lights(self.gear.hands.real_lights().unwrap_or_else(|| self.keyboard.led_state()));
    }

    pub fn add_device(&mut self, kind: Kind, name: String, raw: Option<libinput::Device>) {
        let all = &mut self.gear.devices;
        all.last += 1;
        let mut d = Dev {
            id: all.last,
            name,
            kind,
            raw,
            objs: vec![],
            repeat: None,
            scroll: 1.0,
            on: None,
            within: None,
            keymap: Keymap::default(),
            group: 0,
        };
        all.set_up(&d);
        d.keymap = all.keymap(&d);
        println!("minato: {} {:?}", kind.name(), d.name);
        for m in &all.managers {
            tell(&self.dh, m, &mut d);
        }
        if let Some(raw) = d.raw.as_ref().filter(|_| kind == Kind::Tablet) {
            self.seat.tablet_seat().add_tablet::<Minato>(&self.dh, &about_tablet(raw));
        }
        let (id, first) = (d.id, kind == Kind::Keyboard && !all.list.iter().any(|d| d.kind == Kind::Keyboard));
        self.gear.devices.list.push(d);
        if kind == Kind::Touch && self.seat.get_touch().is_none() {
            self.seat.add_touch();
        }
        if first {
            self.type_on(id);
        }
    }

    pub fn device_went(&mut self, is: impl Fn(&str, Option<&libinput::Device>) -> bool) {
        let (gone, stay): (Vec<Dev>, Vec<Dev>) =
            std::mem::take(&mut self.gear.devices.list).into_iter().partition(|d| is(&d.name, d.raw.as_ref()));
        self.gear.devices.list = stay;
        for d in gone {
            d.objs.iter().for_each(|o| o.removed());
            if let Some(raw) = d.raw.as_ref().filter(|_| d.kind == Kind::Tablet) {
                self.pen_away();
                self.seat.tablet_seat().remove_tablet(&about_tablet(raw));
            }
            if d.kind == Kind::Touch && !self.gear.devices.any(Kind::Touch) {
                self.fingers_away();
                self.seat.remove_touch();
            }
        }
    }

    /// Once a second: reads the files again if one has changed.
    pub fn look_at_settings(&mut self) {
        let Some(files) = files() else { return };
        let changed = [0, 1].map(|n| std::fs::metadata(&files[n]).and_then(|m| m.modified()).ok());
        if changed == self.gear.devices.read {
            return;
        }
        let all = &mut self.gear.devices;
        all.read = changed;
        all.wishes.clear();
        for path in files.iter().zip(changed).filter_map(|(f, there)| there.and(Some(f))) {
            let text = std::fs::read_to_string(path).unwrap_or_else(|e| {
                eprintln!("minato: {}: {e}", path.display());
                String::new()
            });
            let (good, bad) = wishes(&text);
            bad.iter().for_each(|b| eprintln!("minato: {}, {b}", path.display()));
            all.wishes.extend(good);
        }
        for n in 0..all.list.len() {
            all.set_up(&all.list[n]);
            all.list[n].keymap = all.keymap(&all.list[n]);
        }
        let now = std::mem::take(&mut all.typing);
        if now != 0 {
            // a line about a mouse must not change the active layout
            self.use_hand(REAL);
            let group = self.keyboard.modifier_state().serialized.layout_effective;
            self.gear.devices.list.iter_mut().filter(|d| d.id == now).for_each(|d| d.group = group);
            self.type_on(now);
        }
    }

    /// A key came from this keyboard. The switch to its keymap is queued like the key itself.
    pub fn keyboard_used(&mut self, raw: &libinput::Device) {
        if let Some(id) = self.gear.devices.of_raw(raw, |k| k == Kind::Keyboard).map(|d| d.id) {
            self.keys_come_from(id);
        }
    }
    fn keys_come_from(&mut self, id: u32) {
        if std::mem::replace(&mut self.gear.devices.came, id) != id {
            self.input(In::From(id));
        }
    }
    pub fn keys_from_named(&mut self, name: &str) {
        if let Some(id) =
            self.gear.devices.list.iter().find(|d| d.kind == Kind::Keyboard && d.name == name).map(|d| d.id)
        {
            self.keys_come_from(id);
        }
    }

    /// Switches to the keymap and layout of this keyboard. Caps lock and num lock carry over; the
    /// file's `num-lock` counts only at the start and when the file is read again.
    pub fn type_on(&mut self, id: u32) {
        self.use_hand(REAL);
        let all = &mut self.gear.devices;
        let before = std::mem::replace(&mut all.typing, id);
        if before == id {
            return;
        }
        let kb = self.keyboard.clone();
        let Some(d) = all.list.iter().find(|d| d.id == id) else { return };
        let (map, group) = (d.keymap.clone(), d.group);
        let ((rate, delay), num) = (all.repeat(d), all.wish(d, "num-lock").map(|n| n == "on"));
        kb.change_repeat_info(rate, delay);
        let was = kb.modifier_state();
        if let Some(b) = all.list.iter_mut().find(|d| d.id == before) {
            b.group = was.serialized.layout_effective;
        }
        let fresh = before == 0;
        if self.gear.map.as_ref() != Some(&map.words()) {
            let config = XkbConfig {
                rules: &map.rules,
                model: &map.model,
                layout: &map.layout,
                variant: &map.variant,
                options: map.options.clone(),
            };
            if let Err(e) = kb.set_xkb_config(self, config.clone()) {
                eprintln!("minato: no such keymap: {map:?}: {e}");
            }
            self.gear.map = Some(map.words());
            self.make_hyper(&map.hyper, config);
        }
        let mut mods = kb.modifier_state();
        (mods.caps_lock, mods.num_lock) = (was.caps_lock, num.filter(|_| fresh).unwrap_or(was.num_lock));
        kb.set_modifier_state(mods);
        kb.with_xkb_state(self, |mut c| {
            // SAFETY: only a number is read, while the lock is held.
            let there =
                unsafe { c.xkb().lock().unwrap_or_else(std::sync::PoisonError::into_inner).keymap().num_layouts() };
            if group < there {
                c.set_layout(smithay::input::keyboard::Layout(group));
            }
        });
        self.gear.devices.lights(kb.led_state());
        if let Some(f) = kb.current_focus() {
            let seat = self.seat.clone();
            f.modifiers(&seat, self, kb.modifier_state(), SERIAL_COUNTER.next_serial());
        }
    }

    /// Takes caps lock and num lock over from the host, where they may have changed meanwhile.
    pub fn locks_are(&mut self, caps: bool, num: bool) {
        let kb = self.keyboard.clone();
        let mut mods = kb.modifier_state();
        if (mods.caps_lock, mods.num_lock) == (caps, num) {
            return;
        }
        (mods.caps_lock, mods.num_lock) = (caps, num);
        kb.set_modifier_state(mods);
        if let Some(f) = kb.current_focus() {
            let seat = self.seat.clone();
            f.modifiers(&seat, self, kb.modifier_state(), SERIAL_COUNTER.next_serial());
        }
    }

    /// The desktop position of a point on a device, given as 0 to 1 across the device.
    pub fn place_on(
        &self,
        raw: Option<&libinput::Device>,
        kind: Kind,
        (x, y): (f64, f64),
    ) -> Option<Point<f64, Logical>> {
        let all = &self.gear.devices;
        let d = all.list.iter().find(|d| d.kind == kind && d.raw.as_ref() == raw)?;
        let across = |r: Rectangle<i32, Logical>| {
            Point::from((r.loc.x as f64 + x * r.size.w as f64, r.loc.y as f64 + y * r.size.h as f64))
        };
        if let Some(r) = all.wish(d, "map-to-rectangle").and_then(rectangle).or(d.within) {
            return Some(across(r));
        }
        let named = |name: &str| self.heads.iter().find(|h| h.output.name() == name);
        let head = all
            .wish(d, "map-to-output")
            .and_then(named)
            .or_else(|| self.heads.iter().find(|h| Some(&h.output) == d.on.as_ref()))
            .or_else(|| d.raw.as_ref()?.output_name().and_then(named))
            .or_else(|| {
                self.heads.iter().find(|h| matches!(kind, Kind::Touch | Kind::Tablet) && same_size(d, &h.output))
            })
            // A laptop's touch screen belongs to its built-in display.
            .or_else(|| {
                self.heads
                    .iter()
                    .filter(|_| kind == Kind::Touch)
                    .find(|h| ["eDP", "LVDS", "DSI"].iter().any(|p| h.output.name().starts_with(p)))
            })
            .or_else(|| self.heads.first().filter(|_| kind == Kind::Touch));
        let Some(h) = head else {
            // A tablet that lies on the table covers all screens together.
            return self.heads.iter().map(|h| h.area()).reduce(|a, b| a.merge(b)).map(across);
        };
        // The touch panel is rotated with the screen.
        let (turn, area) = (h.output.current_transform(), h.area().to_f64());
        let sent = turn.invert().transform_size(area.size);
        Some(area.loc + turn.transform_point_in((x * sent.w, y * sent.h).into(), &sent))
    }

    pub fn say_devices(&self) {
        let all = &self.gear.devices;
        for d in &all.list {
            let on = |b| if b { "on" } else { "off" };
            let more = match (&d.raw, d.kind) {
                (_, Kind::Keyboard) => format!(
                    " layout {:?} repeat {:?}{}",
                    d.keymap.layout,
                    all.repeat(d),
                    if all.typing == d.id { " in use" } else { "" }
                ),
                (Some(r), Kind::Mouse | Kind::Touchpad) => format!(
                    " tap {} drag {} natural-scroll {} dwt {} left-handed {} middle-emulation {} speed {} profile {:?} click {:?} scroll {:?}",
                    on(r.config_tap_enabled()),
                    on(r.config_tap_drag_enabled()),
                    on(r.config_scroll_natural_scroll_enabled()),
                    on(r.config_dwt_enabled()),
                    on(r.config_left_handed()),
                    on(r.config_middle_emulation_enabled()),
                    r.config_accel_speed(),
                    r.config_accel_profile(),
                    r.config_click_method(),
                    r.config_scroll_method()
                ),
                _ => String::new(),
            };
            println!("device {} {:?}{more}", d.kind.name(), d.name);
        }
    }
}

impl Keymap {
    fn words(&self) -> [String; 6] {
        [
            self.rules.clone(),
            self.model.clone(),
            self.layout.clone(),
            self.variant.clone(),
            self.options.clone().unwrap_or("-".into()),
            self.hyper.clone(),
        ]
    }
}

/// Whether the device is as large as the screen, to 5 %: then it is part of it.
fn same_size(d: &Dev, o: &Output) -> bool {
    let Some((w, h)) = d.raw.as_ref().and_then(|r| r.size()) else { return false };
    let s = o.physical_properties().size;
    let near = |a: f64, b: i32| b > 0 && (a - b as f64).abs() < b as f64 * 0.05;
    near(w, s.w) && near(h, s.h)
}

/// Announces a device to a window manager.
fn tell(dh: &DisplayHandle, m: &RiverInputManagerV1, d: &mut Dev) {
    let Some(client) = m.client() else { return };
    let Ok(obj) = client.create_resource::<RiverInputDeviceV1, u32, Minato>(dh, m.version(), d.id) else { return };
    m.input_device(&obj);
    obj._type(match d.kind {
        Kind::Keyboard => device::Type::Keyboard,
        Kind::Mouse | Kind::Touchpad => device::Type::Pointer,
        Kind::Touch => device::Type::Touch,
        Kind::Tablet => device::Type::Tablet,
    });
    obj.name(d.name.clone());
    if obj.version() >= 2 {
        obj.done();
    }
    d.objs.push(obj);
}

/// User data of the objects made here, to tell them from the same interfaces elsewhere.
pub struct Ours;

impl GlobalDispatch<RiverInputManagerV1, Ours> for Minato {
    fn bind(
        q: &mut Self,
        dh: &DisplayHandle,
        _: &Client,
        new: New<RiverInputManagerV1>,
        _: &Ours,
        init: &mut DataInit<'_, Self>,
    ) {
        let m = init.init(new, Ours);
        q.gear.devices.list.iter_mut().for_each(|d| tell(dh, &m, d));
        q.gear.devices.managers.push(m);
    }
    crate::not_for_the_boxed!(Ours);
}
impl Dispatch<RiverInputManagerV1, Ours> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &RiverInputManagerV1,
        req: manager::Request,
        _: &Ours,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        match req {
            manager::Request::Stop => {
                q.gear.devices.managers.retain(|m| m != obj);
                obj.finished();
            }
            manager::Request::Destroy if q.gear.devices.managers.contains(obj) => {
                obj.post_error(manager::Error::InvalidDestroy, "it has not been stopped")
            }
            // There is only one seat: create_seat and destroy_seat do nothing.
            _ => {}
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &RiverInputManagerV1, _: &Ours) {
        q.gear.devices.managers.retain(|m| m != obj);
    }
}
impl Dispatch<RiverInputDeviceV1, u32> for Minato {
    fn request(
        q: &mut Self,
        c: &Client,
        obj: &RiverInputDeviceV1,
        req: device::Request,
        id: &u32,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use device::Request::*;
        // Only the window manager may set devices up.
        if !crate::river::may_apart(q, c) {
            return;
        }
        let all = &mut q.gear.devices;
        let Some(n) = all.list.iter().position(|d| d.id == *id) else { return };
        let d = &mut all.list[n];
        match req {
            SetRepeatInfo { rate, delay } if rate < 0 || delay < 0 => {
                obj.post_error(device::Error::InvalidRepeatInfo, "a rate or a delay below zero")
            }
            SetRepeatInfo { rate, delay } if d.kind == Kind::Keyboard => {
                d.repeat = Some((rate.min(1000), delay.min(60_000)));
                if all.typing == *id {
                    let (rate, delay) = all.repeat(&all.list[n]);
                    q.keyboard.change_repeat_info(rate, delay);
                }
            }
            SetScrollFactor { factor } if factor < 0.0 => {
                obj.post_error(device::Error::InvalidScrollFactor, "a factor below zero")
            }
            SetScrollFactor { factor } => d.scroll = factor.min(1000.0),
            MapToOutput { output } => d.on = output.and_then(|o| Output::from_resource(&o)),
            MapToRectangle { width, height, .. } if width < 0 || height < 0 => {
                obj.post_error(device::Error::InvalidMapToRectangle, "a size below zero")
            }
            MapToRectangle { x, y, width, height } => {
                d.within = (width > 0 && height > 0).then(|| {
                    // clamped, so that adding them cannot overflow
                    let short = |v: i32| v.clamp(-1 << 20, 1 << 20);
                    Rectangle::new((short(x), short(y)).into(), (short(width), short(height)).into())
                })
            }
            _ => {}
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &RiverInputDeviceV1, _: &u32) {
        q.gear.devices.list.iter_mut().for_each(|d| d.objs.retain(|o| o != obj));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(kind: Kind, name: &str) -> Dev {
        Dev {
            id: 1,
            name: name.into(),
            kind,
            raw: None,
            objs: vec![],
            repeat: None,
            scroll: 1.0,
            on: None,
            within: None,
            keymap: Keymap::default(),
            group: 0,
        }
    }

    #[test]
    fn a_name_goes_before_a_kind_and_later_before_earlier() {
        let (wishes, bad) = wishes(
            "# one\n\"My Pad\" tap off\ntouchpad tap on\ntouchpad accel-speed 0.1\n touchpad  accel-speed  0.3 \n",
        );
        assert!(bad.is_empty(), "{bad:?}");
        let all = Devices { wishes, ..Default::default() };
        assert_eq!(all.wish(&dev(Kind::Touchpad, "My Pad"), "tap"), Some("off"));
        assert_eq!(all.wish(&dev(Kind::Touchpad, "Other"), "tap"), Some("on"));
        assert_eq!(all.wish(&dev(Kind::Touchpad, "Other"), "accel-speed"), Some("0.3"));
        assert_eq!(all.wish(&dev(Kind::Mouse, "Other"), "tap"), None);
    }

    #[test]
    fn what_is_wrong_is_said_and_the_rest_counts() {
        let (good, bad) = wishes(
            "mouse tap on\nmouse accel-speed 7\nmouse\nfoot tap on\n\"x tap on\ntouchpad tapp on\ntouch map-to-rectangle 0 0 100\nmouse accel-speed 1",
        );
        assert_eq!((good.len(), bad.len()), (1, 7), "{bad:?}");
        assert!(bad[1].starts_with("line 2: "));
    }

    #[test]
    fn a_file_that_was_half_written_is_no_keymap() {
        let (good, bad) = wishes("keyboard layout us\0\0\0\nkeyboard variant \0\nkeyboard layout us,de");
        assert_eq!((good.len(), bad.len()), (1, 2), "{bad:?}");
        assert_eq!(good[0].how, "us,de");
    }

    #[test]
    fn the_window_managers_repeat_counts_until_the_file_says_another() {
        let mut d = dev(Kind::Keyboard, "k");
        d.repeat = Some((35, 350));
        assert_eq!(Devices::default().repeat(&d), (35, 350));
        let all = Devices { wishes: wishes("keyboard repeat-delay 200").0, ..Default::default() };
        assert_eq!(all.repeat(&d), (35, 200));
    }
}
