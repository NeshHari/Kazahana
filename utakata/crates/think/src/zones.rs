//! The time in other places. Each place is a name for a time zone; the rules of the zones, summer
//! time included, come from the `jiff` crate.
use crate::units::small;
use jiff::{
    Timestamp, civil,
    tz::{TimeZone, TimeZoneDatabase},
};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

const PLACES: &str = "Europe/London london,uk,england,britain,edinburgh,manchester|Europe/Dublin dublin,ireland|Europe/Lisbon lisbon,porto,portugal|Atlantic/Reykjavik reykjavik,iceland
Europe/Paris paris,france,lyon,marseille|Europe/Berlin berlin,germany,munich,hamburg,cologne,frankfurt|Europe/Madrid madrid,barcelona,spain|Europe/Rome rome,milan,italy,naples|Europe/Amsterdam amsterdam,netherlands
Europe/Brussels brussels,belgium|Europe/Luxembourg luxembourg|Europe/Zurich zurich,geneva,switzerland,bern|Europe/Vienna vienna,austria|Europe/Prague prague,czechia|Europe/Warsaw warsaw,krakow,poland|Europe/Budapest budapest,hungary
Europe/Stockholm stockholm,sweden|Europe/Oslo oslo,norway|Europe/Copenhagen copenhagen,denmark|Europe/Helsinki helsinki,finland|Europe/Athens athens,greece|Europe/Bucharest bucharest,romania|Europe/Sofia sofia,bulgaria
Europe/Belgrade belgrade,serbia|Europe/Zagreb zagreb,croatia|Europe/Ljubljana ljubljana,slovenia|Europe/Kyiv kyiv,kiev,ukraine|Europe/Istanbul istanbul,ankara,turkey|Europe/Moscow moscow
Africa/Cairo cairo,egypt|Africa/Lagos lagos,nigeria|Africa/Nairobi nairobi,kenya|Africa/Johannesburg johannesburg,cape town,south africa|Africa/Casablanca casablanca,morocco
Asia/Jerusalem jerusalem,tel aviv,israel|Asia/Dubai dubai,abu dhabi|Asia/Riyadh riyadh,saudi arabia|Asia/Tehran tehran,iran|Asia/Karachi karachi,pakistan|Asia/Kolkata mumbai,delhi,new delhi,bangalore,kolkata,chennai,india
Asia/Kathmandu kathmandu,nepal|Asia/Dhaka dhaka,bangladesh|Asia/Bangkok bangkok,thailand|Asia/Ho_Chi_Minh hanoi,ho chi minh city,saigon,vietnam|Asia/Jakarta jakarta|Asia/Singapore singapore|Asia/Kuala_Lumpur kuala lumpur,malaysia
Asia/Manila manila,philippines|Asia/Hong_Kong hong kong|Asia/Shanghai shanghai,beijing,shenzhen,china|Asia/Taipei taipei,taiwan|Asia/Seoul seoul,korea,south korea|Asia/Tokyo tokyo,osaka,kyoto,japan
Australia/Perth perth|Australia/Adelaide adelaide|Australia/Brisbane brisbane|Australia/Sydney sydney,canberra|Australia/Melbourne melbourne|Pacific/Auckland auckland,wellington,new zealand|Pacific/Honolulu honolulu,hawaii
America/Anchorage anchorage,alaska|America/Los_Angeles los angeles,san francisco,seattle,la,sf,california,san diego,portland,las vegas|America/Vancouver vancouver|America/Phoenix phoenix|America/Denver denver,salt lake city
America/Chicago chicago,dallas,houston,austin,texas|America/New_York new york,nyc,boston,washington,miami,atlanta,philadelphia,detroit|America/Toronto toronto,montreal,ottawa|America/Halifax halifax|America/Mexico_City mexico city
America/Bogota bogota,colombia|America/Lima lima,peru|America/Santiago santiago,chile|America/Sao_Paulo sao paulo,são paulo,rio de janeiro,rio,brazil|America/Argentina/Buenos_Aires buenos aires,argentina|UTC utc,gmt";

/// Letters for a zone's time, and a city that has it. PT, ET and MT are whatever the clocks there
/// show; the others hold only in summer or in winter. CST and IST mean several times, so they are not here.
const LETTERS: &[(&str, &str)] = &[
    ("pt", "America/Los_Angeles"),
    ("et", "America/New_York"),
    ("mt", "America/Denver"),
    ("pst", "America/Los_Angeles"),
    ("pdt", "America/Los_Angeles"),
    ("est", "America/New_York"),
    ("edt", "America/New_York"),
    ("mst", "America/Denver"),
    ("mdt", "America/Denver"),
    ("bst", "Europe/London"),
    ("cet", "Europe/Berlin"),
    ("cest", "Europe/Berlin"),
    ("eet", "Europe/Athens"),
    ("eest", "Europe/Athens"),
    ("jst", "Asia/Tokyo"),
    ("aest", "Australia/Sydney"),
    ("aedt", "Australia/Sydney"),
];

/// The name of a place, and its time zone.
pub type Place = (&'static str, &'static str);

fn places() -> &'static HashMap<&'static str, &'static str> {
    static ALL: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    ALL.get_or_init(|| {
        PLACES
            .split(['|', '\n'])
            .filter_map(|l| l.split_once(' '))
            .flat_map(|(zone, names)| names.split(',').map(move |n| (n, zone)))
            .collect()
    })
}
pub fn names() -> impl Iterator<Item = &'static str> {
    places().keys().copied()
}

/// The longest place name this text begins with, and its length. At most four words.
pub fn longest(text: &str) -> Option<(usize, Place)> {
    let mut found = None;
    let (mut words, mut name, mut inside) = (0, String::new(), false);
    let mut look = |name: &str, at: usize| {
        if let Some((n, z)) = places()
            .get_key_value(name)
            .map(|(n, z)| (*n, *z))
            .or_else(|| LETTERS.iter().find(|l| l.0 == name).copied())
        {
            found = Some((at, (n, z)));
        }
    };
    for (i, c) in text.char_indices() {
        if c.is_alphabetic() {
            if !inside {
                words += 1;
                if words > 4 {
                    break;
                }
            }
            inside = true;
            name.push(small(c));
        } else {
            if inside {
                look(&name, i);
            }
            if c != ' ' || !inside {
                inside = false;
                break;
            }
            inside = false;
            name.push(' ');
        }
        if name.len() > 40 {
            return found;
        }
    }
    if inside {
        look(&name, text.len());
    }
    found
}

fn zone(name: &'static str) -> Option<TimeZone> {
    static HAD: Mutex<Option<(TimeZoneDatabase, HashMap<&str, TimeZone>)>> = Mutex::new(None);
    let mut had = HAD.lock().unwrap_or_else(|e| e.into_inner());
    let (db, had) = had.get_or_insert_with(|| (TimeZoneDatabase::bundled(), HashMap::new()));
    if let Some(z) = had.get(name) {
        return Some(z.clone());
    }
    let z = db.get(name).ok()?;
    had.insert(name, z.clone());
    Some(z)
}

/// What the clocks show there at that moment, if it is not what the letters say.
pub fn other(place: Place, at: i64) -> Option<String> {
    if place.0.len() < 3 || !LETTERS.iter().any(|l| l.0 == place.0) {
        return None;
    }
    let zone = zone(place.1)?;
    let now = zone.to_offset_info(Timestamp::from_second(at).ok()?).abbreviation().to_string();
    (!now.eq_ignore_ascii_case(place.0)).then_some(now)
}
/// A place's distance from UTC in seconds, at a moment given in seconds since 1970.
pub fn offset(place: Place, at: i64) -> Option<i64> {
    Some(zone(place.1)?.to_offset(Timestamp::from_second(at).ok()?).seconds().into())
}

/// The moment when it is this time of this day there. `day` counts from 1970.
pub fn moment(place: Place, day: i64, second: i64) -> Option<i64> {
    let t = Timestamp::from_second(day * 86400 + second).ok()?;
    let local: civil::DateTime = TimeZone::UTC.to_datetime(t);
    Some(zone(place.1)?.to_ambiguous_timestamp(local).compatible().ok()?.as_second())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_place_has_a_zone() {
        for (n, z) in places().iter().map(|(n, z)| (*n, *z)).chain(LETTERS.iter().copied()) {
            assert!(zone(z).is_some(), "{n}: {z}");
        }
    }
    #[test]
    fn summer_and_winter() {
        let ny = longest("New York").unwrap().1;
        assert_eq!(offset(ny, 1782129600), Some(-4 * 3600));
        assert_eq!(offset(ny, 1797940800), Some(-5 * 3600));
        assert_eq!(moment(ny, 0, 0), Some(5 * 3600));
    }
    #[test]
    fn the_longest_name() {
        assert_eq!(longest("new delhi today").map(|x| x.0), Some(9));
        assert_eq!(longest("ho chi minh city").map(|x| x.0), Some(16));
        assert_eq!(longest("land").map(|x| x.0), None);
        assert_eq!(longest("la, sf").map(|x| x.0), Some(2));
    }
}
