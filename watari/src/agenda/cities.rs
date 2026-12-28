//! Cities for the world clock: those that time zones are named after, and other large
//! ones. Each has its position, to tell day from night.
use super::zone::Zone;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;

/// Large cities that no zone is named after: name, country, zone, latitude, longitude.
const MORE: &str = "
Abu Dhabi AE Asia/Dubai 24.5 54.4|Ahmedabad IN Asia/Kolkata 23.0 72.6|Alexandria EG Africa/Cairo 31.2 29.9|Ankara TR Europe/Istanbul 39.9 32.9
Antwerp BE Europe/Brussels 51.2 4.4|Atlanta US America/New_York 33.7 -84.4|Austin US America/Chicago 30.3 -97.7|Barcelona ES Europe/Madrid 41.4 2.2
Basel CH Europe/Zurich 47.6 7.6|Beijing CN Asia/Shanghai 39.9 116.4|Bengaluru IN Asia/Kolkata 13.0 77.6|Bergen NO Europe/Oslo 60.4 5.3
Bern CH Europe/Zurich 46.9 7.4|Birmingham GB Europe/London 52.5 -1.9|Bordeaux FR Europe/Paris 44.8 -0.6|Boston US America/New_York 42.4 -71.1
Brasilia BR America/Sao_Paulo -15.8 -47.9|Bristol GB Europe/London 51.5 -2.6|Busan KR Asia/Seoul 35.2 129.1|Calgary CA America/Edmonton 51.0 -114.1
Canberra AU Australia/Sydney -35.3 149.1|Cape Town ZA Africa/Johannesburg -33.9 18.4|Chengdu CN Asia/Shanghai 30.7 104.1|Chennai IN Asia/Kolkata 13.1 80.3
Cologne DE Europe/Berlin 50.9 7.0|Dallas US America/Chicago 32.8 -96.8|Delhi IN Asia/Kolkata 28.6 77.2|Doha QA Asia/Qatar 25.3 51.5
Durban ZA Africa/Johannesburg -29.9 31.0|Dusseldorf DE Europe/Berlin 51.2 6.8|Edinburgh GB Europe/London 55.9 -3.2|Florence IT Europe/Rome 43.8 11.3
Frankfurt DE Europe/Berlin 50.1 8.7|Fukuoka JP Asia/Tokyo 33.6 130.4|Geneva CH Europe/Zurich 46.2 6.1|Glasgow GB Europe/London 55.9 -4.3
Gothenburg SE Europe/Stockholm 57.7 12.0|Graz AT Europe/Vienna 47.1 15.4|Guangzhou CN Asia/Shanghai 23.1 113.3|Hamburg DE Europe/Berlin 53.6 10.0
Hangzhou CN Asia/Shanghai 30.3 120.2|Hanoi VN Asia/Ho_Chi_Minh 21.0 105.8|Hiroshima JP Asia/Tokyo 34.4 132.5|Houston US America/Chicago 29.8 -95.4
Hyderabad IN Asia/Kolkata 17.4 78.5|Islamabad PK Asia/Karachi 33.7 73.0|Kanazawa JP Asia/Tokyo 36.6 136.7|Krakow PL Europe/Warsaw 50.1 19.9
Kyoto JP Asia/Tokyo 35.0 135.8|Lahore PK Asia/Karachi 31.5 74.3|Las Vegas US America/Los_Angeles 36.2 -115.1|Leeds GB Europe/London 53.8 -1.5
Leipzig DE Europe/Berlin 51.3 12.4|Liverpool GB Europe/London 53.4 -3.0|Lyon FR Europe/Paris 45.8 4.8|Malmo SE Europe/Stockholm 55.6 13.0
Manchester GB Europe/London 53.5 -2.2|Marrakesh MA Africa/Casablanca 31.6 -8.0|Marseille FR Europe/Paris 43.3 5.4|Medellin CO America/Bogota 6.2 -75.6
Miami US America/New_York 25.8 -80.2|Milan IT Europe/Rome 45.5 9.2|Minneapolis US America/Chicago 45.0 -93.3|Montreal CA America/Toronto 45.5 -73.6
Mumbai IN Asia/Kolkata 19.1 72.9|Munich DE Europe/Berlin 48.1 11.6|Nagoya JP Asia/Tokyo 35.2 136.9|Naples IT Europe/Rome 40.9 14.3
Nice FR Europe/Paris 43.7 7.3|Osaka JP Asia/Tokyo 34.7 135.5|Ottawa CA America/Toronto 45.4 -75.7|Penang MY Asia/Kuala_Lumpur 5.4 100.3
Philadelphia US America/New_York 40.0 -75.2|Porto PT Europe/Lisbon 41.2 -8.6|Pretoria ZA Africa/Johannesburg -25.7 28.2|Pune IN Asia/Kolkata 18.5 73.9
Quebec CA America/Toronto 46.8 -71.2|Rio de Janeiro BR America/Sao_Paulo -22.9 -43.2|Rotterdam NL Europe/Amsterdam 51.9 4.5|Saint Petersburg RU Europe/Moscow 59.9 30.3
Salzburg AT Europe/Vienna 47.8 13.0|San Diego US America/Los_Angeles 32.7 -117.2|San Francisco US America/Los_Angeles 37.8 -122.4|Sapporo JP Asia/Tokyo 43.1 141.4
Seattle US America/Los_Angeles 47.6 -122.3|Seville ES Europe/Madrid 37.4 -6.0|Shenzhen CN Asia/Shanghai 22.5 114.1|Stuttgart DE Europe/Berlin 48.8 9.2
Tel Aviv IL Asia/Jerusalem 32.1 34.8|The Hague NL Europe/Amsterdam 52.1 4.3|Turin IT Europe/Rome 45.1 7.7|Utrecht NL Europe/Amsterdam 52.1 5.1
Valencia ES Europe/Madrid 39.5 -0.4|Venice IT Europe/Rome 45.4 12.3|Washington US America/New_York 38.9 -77.0|Wellington NZ Pacific/Auckland -41.3 174.8
Wroclaw PL Europe/Warsaw 51.1 17.0|Yokohama JP Asia/Tokyo 35.4 139.6";

/// The offset from UTC now, when it changes next, and the offset after that, in seconds.
pub fn clock(zone: &Zone, now: i64) -> Value {
    let next = zone.next(now);
    json!({"offset": zone.offset(now), "until": next.map(|n| n.0), "after": next.map(|n| n.1)})
}
/// "+3513+13945" or "+404251-0740023", as degrees.
fn place(s: &str) -> Option<(f64, f64)> {
    let cut = s.get(1..)?.find(['+', '-'])? + 1;
    let degrees = |s: &str, whole: usize| {
        let n = s.get(1..).unwrap_or("");
        let part = |a: usize, z: usize| n.get(a..z).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.);
        let all = part(0, whole) + part(whole, whole + 2) / 60. + part(whole + 2, whole + 4) / 3600.;
        ((if s.starts_with('-') { -all } else { all }) * 100.).round() / 100.
    };
    Some((degrees(&s[..cut], 2), degrees(&s[cut..], 3)))
}
pub fn all(now: i64) -> Value {
    let dir = Zone::folder();
    let read = |n: &str| fs::read_to_string(dir.join(n)).unwrap_or_default();
    let (codes, table) = (read("iso3166.tab"), read("zone.tab"));
    let countries: HashMap<&str, &str> =
        codes.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).collect();
    let mut clocks: HashMap<String, Value> = HashMap::new();
    let mut out: Vec<Value> = vec![];
    let mut add = |name: &str, code: &str, zone: &str, at: (f64, f64)| {
        if !clocks.contains_key(zone) {
            let Some(z) = Zone::named(zone) else { return };
            clocks.insert(zone.into(), clock(&z, now));
        }
        let country = countries.get(code).copied().unwrap_or("");
        // The table says "Britain (UK)".
        let country = match code {
            "GB" => "United Kingdom",
            _ => country,
        };
        out.push(
            json!({"name": name, "country": country, "zone": zone, "lat": at.0, "lon": at.1, "clock": clocks[zone]}),
        );
    };
    for l in table.lines().filter(|l| !l.starts_with('#')) {
        let mut parts = l.split('\t');
        if let (Some(code), Some(at), Some(zone)) = (parts.next(), parts.next().and_then(place), parts.next()) {
            add(&zone.rsplit('/').next().unwrap_or(zone).replace('_', " "), code, zone, at);
        }
    }
    for l in MORE.lines().flat_map(|l| l.split('|')).filter(|l| !l.is_empty()) {
        let p: Vec<&str> = l.rsplitn(5, ' ').collect();
        if let [lon, lat, zone, code, name] = p[..] {
            add(name, code, zone, (lat.parse().unwrap_or(0.), lon.parse().unwrap_or(0.)));
        }
    }
    out.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn broken_coordinates() {
        crate::util::broken(&["+5230+01322", "-335200+1511300"], |s| {
            let _ = place(s);
        });
    }
    #[test]
    fn every_city_has_its_clock() {
        let all = all(1_798_000_000);
        let all = all.as_array().unwrap();
        assert!(all.len() > 500, "{}", all.len());
        let find = |n: &str| all.iter().find(|c| c["name"] == n).unwrap_or_else(|| panic!("{n}"));
        for l in MORE.lines().flat_map(|l| l.split('|')).filter(|l| !l.is_empty()) {
            let name = l.rsplitn(5, ' ').last().unwrap();
            let c = find(name);
            assert!(c["country"] != "" && c["lat"] != 0., "{c}");
        }
        assert_eq!(
            (find("Kyoto")["clock"]["offset"].as_i64(), find("Kyoto")["clock"]["until"].is_null()),
            (Some(32400), true)
        );
        assert_eq!(find("New York")["country"], "United States");
        assert_eq!((find("Tokyo")["lat"].as_f64(), find("Tokyo")["lon"].as_f64()), (Some(35.65), Some(139.74)));
    }
}
