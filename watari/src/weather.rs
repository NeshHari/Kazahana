//! The weather of a place that the user typed in, from Open-Meteo: no account and no
//! location by IP address. The coordinates are sent rounded to 0.01 degrees, about a
//! kilometre.
use serde_json::{Map, Value, json};
use std::process::Command;

fn get(url: &str, params: &[String]) -> Result<Value, String> {
    let mut curl = Command::new("curl");
    curl.args([
        "-q",
        "--fail",
        "--silent",
        "--get",
        "--max-time",
        "10",
        "--connect-timeout",
        "4",
        "--max-filesize",
        "262144",
        url,
    ]);
    for p in params {
        curl.args(["--data-urlencode", p]);
    }
    let res = curl.output().map_err(|_| format!("curl is not installed. {}", crate::util::setup("packages")))?;
    // curl's own number for an answer of 400 or above.
    if res.status.code() == Some(22) {
        return Err("Open-Meteo answers with an error. Try again later.".into());
    }
    if !res.status.success() {
        return Err("Cannot reach Open-Meteo. Check your internet connection.".into());
    }
    serde_json::from_slice(&res.stdout).map_err(|_| "Could not read the forecast from Open-Meteo".into())
}

fn coordinate(s: &str, limit: f64) -> Result<f64, String> {
    s.parse::<f64>()
        .ok()
        .filter(|n| n.abs() <= limit)
        .ok_or(format!("\"{s}\" is not a coordinate: it must be a number from -{limit} to {limit}"))
}

/// A table's columns under our names, from row `from` on. A column that does not
/// exist is left out, and a missing reading stays null.
fn columns(table: &Value, names: &[(&str, &str)], from: usize) -> Map<String, Value> {
    names
        .iter()
        .filter_map(|(ours, theirs)| {
            let all = table[*theirs].as_array()?;
            Some((ours.to_string(), Value::from(all.get(from..)?.to_vec())))
        })
        .collect()
}

/// The JSON for the widget, from Open-Meteo's forecast (which begins yesterday) and
/// its air quality, if there was an answer.
fn forecast(data: &Value, air: &Value) -> Option<Value> {
    let now = &data["current"];
    let daily = &data["daily"];
    let time = now["time"].as_str()?;
    let today = time.get(..10)?;
    let dates = daily["time"].as_array()?;
    let first = dates.iter().position(|d| d.as_str() == Some(today))?;
    let days = (first..dates.len())
        .map_while(|i| {
            Some(json!({
                "date": daily["time"][i].as_str()?,
                "code": daily["weather_code"][i].as_i64()?,
                "high": daily["temperature_2m_max"][i].as_f64()?,
                "low": daily["temperature_2m_min"][i].as_f64()?,
                "rain": daily["precipitation_probability_max"][i].as_f64(),
                "amount": daily["precipitation_sum"][i].as_f64(),
                "uv": daily["uv_index_max"][i].as_f64(),
                "sunrise": daily["sunrise"][i].as_str(),
                "sunset": daily["sunset"][i].as_str()
            }))
        })
        .collect::<Vec<_>>();
    if days.is_empty() {
        return None;
    }
    let hourly = &data["hourly"];
    let start = format!("{today}T00:00");
    let at = |t: &Value| t["time"].as_array()?.iter().position(|h| h.as_str() == Some(&start));
    let mut hours = columns(
        hourly,
        &[
            ("temperature", "temperature_2m"),
            ("feels", "apparent_temperature"),
            ("humidity", "relative_humidity_2m"),
            ("rain", "precipitation_probability"),
            ("amount", "precipitation"),
            ("code", "weather_code"),
            ("cloud", "cloud_cover"),
            ("wind", "wind_speed_10m"),
            ("direction", "wind_direction_10m"),
            ("gusts", "wind_gusts_10m"),
            ("uv", "uv_index"),
            ("day", "is_day"),
        ],
        at(hourly)?,
    );
    if let Some(from) = at(&air["hourly"]) {
        hours.extend(columns(&air["hourly"], &[("air", "european_aqi")], from));
    }
    hours.insert("start".into(), start.into());
    let yesterday = first.checked_sub(1).and_then(|i| {
        Some(json!({"high": daily["temperature_2m_max"][i].as_f64()?, "low": daily["temperature_2m_min"][i].as_f64()?}))
    });
    Some(json!({
        "time": time,
        "zone": data["timezone"].as_str()?,
        "offset": data["utc_offset_seconds"].as_i64()?,
        "temperature": now["temperature_2m"].as_f64()?,
        "feels": now["apparent_temperature"].as_f64()?,
        "wind": now["wind_speed_10m"].as_f64()?,
        "direction": now["wind_direction_10m"].as_f64(),
        "gusts": now["wind_gusts_10m"].as_f64(),
        "humidity": now["relative_humidity_2m"].as_f64(),
        "cloud": now["cloud_cover"].as_f64(),
        "code": now["weather_code"].as_i64()?,
        "night": now["is_day"].as_i64()? == 0,
        "yesterday": yesterday,
        "days": days,
        "hours": hours
    }))
}

pub fn run(args: &[&str]) -> Result<(), String> {
    let result = match args {
        ["find", name] if (2..=100).contains(&name.trim().chars().count()) => {
            let data = get(
                "https://geocoding-api.open-meteo.com/v1/search",
                &[format!("name={}", name.trim()), "count=5".into()],
            )?;
            let places = data["results"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| {
                    let name = p["name"].as_str()?;
                    let mut parts = vec![name];
                    for field in ["admin1", "country"] {
                        if let Some(s) = p[field].as_str().filter(|s| !parts.contains(s)) {
                            parts.push(s);
                        }
                    }
                    Some(json!({"label": parts.join(", "), "lat": p["latitude"].as_f64()?,
                            "lon": p["longitude"].as_f64()?}))
                })
                .collect::<Vec<_>>();
            json!({"places":places})
        }
        [lat, lon] => {
            let place = [
                format!("latitude={:.2}", coordinate(lat, 90.)?),
                format!("longitude={:.2}", coordinate(lon, 180.)?),
                "timezone=auto".into(),
            ];
            let asked = |more: &[&str]| [&place[..], &more.iter().map(|s| s.to_string()).collect::<Vec<_>>()].concat();
            // Both at once, so that the air quality costs no extra time.
            let (data, air) = std::thread::scope(|s| {
                let air = s.spawn(|| {
                    get(
                        "https://air-quality-api.open-meteo.com/v1/air-quality",
                        &asked(&["hourly=european_aqi", "forecast_days=5"]),
                    )
                });
                let data = get(
                    "https://api.open-meteo.com/v1/forecast",
                    &asked(&[
                        "current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,cloud_cover,wind_speed_10m,wind_direction_10m,wind_gusts_10m,is_day",
                        "hourly=temperature_2m,apparent_temperature,relative_humidity_2m,precipitation_probability,precipitation,weather_code,cloud_cover,wind_speed_10m,wind_direction_10m,wind_gusts_10m,uv_index,is_day",
                        "daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,precipitation_sum,uv_index_max,sunrise,sunset",
                        "forecast_days=9",
                        "past_days=1",
                    ]),
                );
                (data, air.join().ok().and_then(Result::ok).unwrap_or(Value::Null))
            });
            forecast(&data?, &air).ok_or("The forecast from Open-Meteo was incomplete")?
        }
        [name] if name.parse::<f64>().is_err() => {
            return Err(format!(
                "the weather needs coordinates. To find them: watari weather find {}",
                crate::util::for_shell(name)
            ));
        }
        _ => return Err(crate::commands::misused()),
    };
    println!("{result}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_fields() {
        crate::util::broken(&["-23.52", "2026-12-22T09:15"], |s| {
            if let Ok(n) = coordinate(s, 90.) {
                assert!(n.is_finite() && n.abs() <= 90.);
            }
            let mut v = answer();
            v["current"]["time"] = Value::from(s);
            let _ = forecast(&v, &Value::Null);
        });
    }
    #[test]
    fn rejects_bad_coordinates_before_request() {
        for s in ["NaN", "-inf", "91", "0&latitude=42"] {
            assert!(coordinate(s, 90.).is_err());
        }
        assert_eq!(coordinate("-180", 180.).unwrap(), -180.);
    }
    #[test]
    fn missing_readings_are_not_zero() {
        assert!(forecast(&Value::Null, &Value::Null).is_none());
        assert!(forecast(&json!({"current":{"temperature_2m":null}}), &Value::Null).is_none());
    }
    fn answer() -> Value {
        let hours = |day: &str| (0..24).map(|h| format!("2026-12-{day}T{h:02}:00")).collect::<Vec<_>>();
        let times = [hours("21"), hours("22")].concat();
        let warm = (0..48).collect::<Vec<_>>();
        json!({
            "timezone": "Asia/Tokyo", "utc_offset_seconds": 32400,
            "current": {"time": "2026-12-22T09:15", "temperature_2m": 8.2, "apparent_temperature": 5.0, "wind_speed_10m": 11.0, "weather_code": 3, "is_day": 1},
            "daily": {"time": ["2026-12-21", "2026-12-22", "2026-12-23"], "weather_code": [0, 61, null],
                "temperature_2m_max": [9.0, 12.0, 11.0], "temperature_2m_min": [1.0, 2.0, 3.0]},
            "hourly": {"time": times, "temperature_2m": warm}
        })
    }
    #[test]
    fn begins_today_and_knows_yesterday() {
        let f = forecast(&answer(), &Value::Null).unwrap();
        assert_eq!(f["yesterday"]["high"], 9.0);
        // The next day has no weather code, so it is left out.
        assert_eq!(f["days"].as_array().unwrap().len(), 1);
        assert_eq!(f["days"][0]["date"], "2026-12-22");
        assert!(f["days"][0]["rain"].is_null() && f["humidity"].is_null());
        assert_eq!(f["hours"]["start"], "2026-12-22T00:00");
        assert_eq!(f["hours"]["temperature"][0], 24);
        assert_eq!(f["hours"]["temperature"].as_array().unwrap().len(), 24);
        assert!(f["hours"].get("air").is_none() && f["hours"].get("uv").is_none());
    }
    #[test]
    fn the_air_joins_at_the_same_hour() {
        let air = json!({"hourly": {"time": ["2026-12-21T23:00", "2026-12-22T00:00", "2026-12-22T01:00"], "european_aqi": [90, 20, null]}});
        let f = forecast(&answer(), &air).unwrap();
        assert_eq!(f["hours"]["air"], json!([20, null]));
    }
}
