//! Heat and fans: which of the sensors in /sys is the processor's, and whether it says something sensible.

use super::*;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

/// Where the processor's temperature can be read. The best comes first; the next is asked if
/// that gives no sensible value.
pub(super) struct Sensor {
    pub(super) file: File,
    pub(super) name: &'static str,
}
pub(super) fn sensors(class: &Path) -> Vec<Sensor> {
    let mut found: Vec<(u8, PathBuf)> = Vec::new();
    for (chip, folder) in chips(class) {
        for path in inputs(&folder, "temp") {
            let label = word(&PathBuf::from(path.to_string_lossy().replace("_input", "_label")));
            found.extend(sensor(&chip, &label).map(|rank| (rank, path)));
        }
    }
    for folder in entries(&class.join("thermal")) {
        found.extend(zone(&word(&folder.join("type"))).map(|rank| (rank, folder.join("temp"))));
    }
    found.sort();
    let name = |rank| if rank == LAST { "Machine" } else { "Processor" };
    found.iter().filter_map(|(rank, path)| Some(Sensor { file: File::open(path).ok()?, name: name(*rank) })).collect()
}
/// The rank of acpitz, a sensor somewhere on the board and not in the processor.
const LAST: u8 = 30;
/// How well a sensor stands for the processor, 0 best; None if it does not.
fn sensor(chip: &str, label: &str) -> Option<u8> {
    let small = label.to_lowercase();
    match chip {
        // Tctl is set too high on some processors; Tdie, where there is one, is the real value.
        "k10temp" => match label {
            "Tdie" => Some(0),
            "Tctl" => Some(1),
            "" => Some(2),
            _ => None,
        },
        "coretemp" => Some(if label.starts_with("Package") { 3 } else { 9 }),
        "zenpower" => match label {
            "Tdie" => Some(4),
            "Tctl" => Some(5),
            _ => None,
        },
        "cpu_thermal" => Some(6),
        "k8temp" | "via_cputemp" => Some(7),
        _ if chip.starts_with("cpu") || chip.starts_with("soc") => Some(7),
        _ if small.starts_with("cpu") && !small.contains("fan") && !small.contains("vr") => Some(8),
        _ => None,
    }
}
fn zone(kind: &str) -> Option<u8> {
    let small = kind.to_lowercase();
    match small.as_str() {
        "x86_pkg_temp" => Some(20),
        "acpitz" => Some(LAST),
        _ if small.starts_with("cpu") || small.starts_with("soc") => Some(21),
        _ => None,
    }
}
/// From thousandths of a degree; None if it cannot be right.
pub(super) fn warm(thousandths: i64) -> Option<f64> {
    (thousandths > 0 && thousandths <= 130_000).then(|| (thousandths as f64 / 100.0).round() / 10.0)
}
pub(super) fn fans(class: &Path) -> Vec<File> {
    chips(class).iter().flat_map(|(_, folder)| inputs(folder, "fan")).filter_map(|p| File::open(p).ok()).collect()
}
/// Turns a minute. Some fans report 65535 when they do not know.
pub(super) fn fastest(readings: impl Iterator<Item = i64>) -> Option<i64> {
    readings.filter(|n| (0..30_000).contains(n)).max()
}
fn chips(class: &Path) -> Vec<(String, PathBuf)> {
    entries(&class.join("hwmon")).into_iter().map(|p| (word(&p.join("name")), p)).collect()
}
fn inputs(folder: &Path, what: &str) -> Vec<PathBuf> {
    let wanted = |p: &PathBuf| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        name.starts_with(what) && name.ends_with("_input")
    };
    entries(folder).into_iter().filter(wanted).collect()
}
fn entries(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort();
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder like /sys/class with these files in it, removed at the end.
    struct Fake(PathBuf);
    impl Fake {
        fn new(name: &str, files: &[(&str, &str)]) -> Fake {
            let root = std::env::temp_dir().join(format!("watari-monitor-{name}-{}", std::process::id()));
            for (path, text) in files {
                let path = root.join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
            }
            Fake(root)
        }
        fn heat(&self) -> Option<(f64, &'static str)> {
            sensors(&self.0).iter().find_map(|s| Some((warm(number(&s.file)?)?, s.name)))
        }
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_best_heat_there_is() {
        let amd = Fake::new(
            "amd",
            &[
                ("hwmon/hwmon0/name", "nvme\n"),
                ("hwmon/hwmon0/temp1_input", "30000\n"),
                ("hwmon/hwmon1/name", "k10temp\n"),
                ("hwmon/hwmon1/temp1_input", "61250\n"),
                ("hwmon/hwmon1/temp1_label", "Tctl\n"),
                ("hwmon/hwmon1/temp3_input", "70000\n"),
                ("hwmon/hwmon1/temp3_label", "Tccd1\n"),
                ("hwmon/hwmon1/fan1_input", "900\n"),
                ("hwmon/hwmon2/name", "acpitz\n"),
                ("hwmon/hwmon2/temp1_input", "20000\n"),
                ("hwmon/hwmon2/fan1_input", "1400\n"),
                ("hwmon/hwmon2/fan2_input", "65535\n"),
                ("thermal/thermal_zone0/type", "acpitz\n"),
                ("thermal/thermal_zone0/temp", "27800\n"),
            ],
        );
        assert_eq!(amd.heat(), Some((61.3, "Processor")));
        assert_eq!(fastest(fans(&amd.0).iter().filter_map(number)), Some(1400));
        // Its own sensor gives no sensible value: the next one is asked.
        fs::write(amd.0.join("hwmon/hwmon1/temp1_input"), "0\n").unwrap();
        assert_eq!(amd.heat(), Some((27.8, "Machine")));
        fs::write(amd.0.join("thermal/thermal_zone0/temp"), "-274000\n").unwrap();
        assert_eq!(amd.heat(), None);

        let intel = Fake::new(
            "intel",
            &[
                ("hwmon/hwmon3/name", "coretemp\n"),
                ("hwmon/hwmon3/temp2_input", "48000\n"),
                ("hwmon/hwmon3/temp2_label", "Core 0\n"),
                ("hwmon/hwmon3/temp1_input", "50000\n"),
                ("hwmon/hwmon3/temp1_label", "Package id 0\n"),
                ("thermal/thermal_zone1/type", "x86_pkg_temp\n"),
                ("thermal/thermal_zone1/temp", "51000\n"),
            ],
        );
        assert_eq!(intel.heat(), Some((50.0, "Processor")));
        let zones = Fake::new(
            "zones",
            &[
                ("thermal/thermal_zone0/type", "iwlwifi_1\n"),
                ("thermal/thermal_zone0/temp", "41000\n"),
                ("thermal/thermal_zone1/type", "cpu-thermal\n"),
                ("thermal/thermal_zone1/temp", "45000\n"),
            ],
        );
        assert_eq!(zones.heat(), Some((45.0, "Processor")));
        assert_eq!(Fake::new("none", &[]).heat(), None);
        assert_eq!(fastest([].into_iter()), None);
        assert_eq!((warm(131_000), warm(130_000)), (None, Some(130.0)));
    }
}
