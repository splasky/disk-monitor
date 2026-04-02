use metrics::gauge;
use std::fs;
use std::path::{Path, PathBuf};

use super::Collector;

const DISK_HWMON_NAMES: &[&str] = &["nvme", "drivetemp"];

pub struct HealthCollector;

impl HealthCollector {
    pub fn new() -> Self {
        Self
    }

    pub fn collect(&self) {
        self.collect_temperatures_from(Path::new("/sys/class/hwmon"));
    }

    fn collect_temperatures_from(&self, hwmon_base: &Path) {
        let entries = match fs::read_dir(hwmon_base) {
            Ok(e) => e,
            Err(_) => return,
        };

        for entry in entries.flatten() {
            let hwmon_path = entry.path();

            let name = match fs::read_to_string(hwmon_path.join("name")) {
                Ok(n) => n.trim().to_string(),
                Err(_) => continue,
            };

            if !DISK_HWMON_NAMES.contains(&name.as_str()) {
                continue;
            }

            let device = match resolve_block_device(&hwmon_path) {
                Some(d) => d,
                None => name.clone(),
            };

            let sensor_entries = match fs::read_dir(&hwmon_path) {
                Ok(e) => e,
                Err(_) => continue,
            };

            for sensor in sensor_entries.flatten() {
                let fname = sensor.file_name().to_string_lossy().to_string();
                if !fname.starts_with("temp") || !fname.ends_with("_input") {
                    continue;
                }

                let raw = match fs::read_to_string(sensor.path()) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                let millidegrees: f64 = match raw.trim().parse() {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                let celsius = millidegrees / 1000.0;

                let label_file = hwmon_path.join(fname.replace("_input", "_label"));
                let sensor_label = fs::read_to_string(&label_file)
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|_| fname.replace("_input", ""));

                gauge!(
                    "disk_temperature_celsius",
                    "device" => device.clone(),
                    "sensor" => sensor_label
                )
                .set(celsius);
            }
        }
    }
}

impl Collector for HealthCollector {
    fn collect(&self) {
        HealthCollector::collect(self);
    }
}

/// Resolve the hwmon sysfs path to a block device name (e.g. "nvme0n1", "sda").
fn resolve_block_device(hwmon_path: &Path) -> Option<String> {
    let real = fs::canonicalize(hwmon_path).ok()?;
    let path_str = real.to_string_lossy();

    // NVMe: realpath contains /nvme/nvme{N}/
    if let Some(controller) = extract_nvme_controller(&path_str) {
        return find_nvme_namespace(&controller);
    }

    // HDD (drivetemp): walk up the sysfs ancestor tree until we find a
    // sibling "block/" directory whose first entry is the device name.
    let mut ancestor: &Path = &real;
    loop {
        let block_dir = ancestor.join("block");
        if block_dir.is_dir() {
            if let Some(dev) = first_entry(&block_dir) {
                return Some(dev);
            }
        }
        ancestor = match ancestor.parent() {
            Some(p) => p,
            None => break,
        };
    }

    None
}

/// Extract "nvme0" from a sysfs realpath containing "/nvme/nvme0/".
fn extract_nvme_controller(path: &str) -> Option<String> {
    let marker = "/nvme/";
    let pos = path.find(marker)?;
    let rest = &path[pos + marker.len()..];
    let end = rest.find('/')?;
    Some(rest[..end].to_string())
}

/// Given controller name "nvme0", find the primary namespace block device
/// (e.g. "nvme0n1") by scanning /sys/class/block/.
fn find_nvme_namespace(controller: &str) -> Option<String> {
    let block_dir = Path::new("/sys/class/block");
    let entries = fs::read_dir(block_dir).ok()?;
    let prefix = format!("{}n", controller);
    let mut namespaces: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|name| name.starts_with(&prefix) && !name.contains('p'))
        .collect();
    namespaces.sort();
    namespaces.into_iter().next()
}

/// Return the name of the first entry in a directory.
fn first_entry(dir: &PathBuf) -> Option<String> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .next()
        .map(|e| e.file_name().to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_health_collector_new() {
        let _c = HealthCollector::new();
    }

    #[test]
    fn test_collect_does_not_panic() {
        let c = HealthCollector::new();
        c.collect();
    }

    #[test]
    fn test_collector_implements_trait() {
        let c: Box<dyn crate::collector::Collector> = Box::new(HealthCollector::new());
        c.collect();
    }

    // --- collect_temperatures_from error paths ---

    #[test]
    fn test_nonexistent_hwmon_base() {
        // Covers: Err(_) => return  (read_dir fails)
        let c = HealthCollector::new();
        c.collect_temperatures_from(Path::new("/nonexistent/hwmon"));
    }

    #[test]
    fn test_hwmon_entry_missing_name_file() {
        // Covers: Err(_) => continue  (name file missing)
        let base = tempdir().unwrap();
        fs::create_dir(base.path().join("hwmon0")).unwrap();
        let c = HealthCollector::new();
        c.collect_temperatures_from(base.path());
    }

    #[test]
    fn test_hwmon_name_not_disk_type_is_skipped() {
        // An hwmon named "coretemp" should be silently skipped.
        let base = tempdir().unwrap();
        let hwmon0 = base.path().join("hwmon0");
        fs::create_dir(&hwmon0).unwrap();
        fs::write(hwmon0.join("name"), "coretemp\n").unwrap();
        let c = HealthCollector::new();
        c.collect_temperatures_from(base.path());
    }

    #[test]
    fn test_resolve_block_device_returns_none_uses_name_as_device() {
        // Covers: None => name.clone()  (resolve_block_device returns None)
        // No /nvme/ in path, no block/ sibling anywhere up the tmp tree.
        let base = tempdir().unwrap();
        let hwmon0 = base.path().join("hwmon0");
        fs::create_dir(&hwmon0).unwrap();
        fs::write(hwmon0.join("name"), "drivetemp\n").unwrap();
        // No temp files → sensor loop is empty, but device-name fallback is still reached.
        let c = HealthCollector::new();
        c.collect_temperatures_from(base.path());
    }

    #[test]
    fn test_temp_input_parse_error_is_skipped() {
        // Covers: Err(_) => continue  (millidegrees parse fails)
        let base = tempdir().unwrap();
        let hwmon0 = base.path().join("hwmon0");
        fs::create_dir(&hwmon0).unwrap();
        fs::write(hwmon0.join("name"), "drivetemp\n").unwrap();
        fs::write(hwmon0.join("temp1_input"), "not_a_number\n").unwrap();
        let c = HealthCollector::new();
        c.collect_temperatures_from(base.path());
    }

    #[test]
    fn test_sensor_without_label_uses_filename() {
        // temp_input exists + is valid, but no label file → fallback label used.
        let base = tempdir().unwrap();
        let hwmon0 = base.path().join("hwmon0");
        fs::create_dir(&hwmon0).unwrap();
        fs::write(hwmon0.join("name"), "drivetemp\n").unwrap();
        fs::write(hwmon0.join("temp1_input"), "42000\n").unwrap();
        // deliberately no temp1_label
        let c = HealthCollector::new();
        c.collect_temperatures_from(base.path());
    }

    #[test]
    fn test_sensor_with_label() {
        // temp_input + temp_label both present.
        let base = tempdir().unwrap();
        let hwmon0 = base.path().join("hwmon0");
        fs::create_dir(&hwmon0).unwrap();
        fs::write(hwmon0.join("name"), "drivetemp\n").unwrap();
        fs::write(hwmon0.join("temp1_input"), "35000\n").unwrap();
        fs::write(hwmon0.join("temp1_label"), "Drive Temp\n").unwrap();
        let c = HealthCollector::new();
        c.collect_temperatures_from(base.path());
    }

    // --- resolve_block_device / first_entry ---

    #[test]
    fn test_resolve_block_device_hdd_path() {
        // Covers: HDD ancestor walk (lines 98-114) + first_entry (lines 141-147)
        //
        // Structure:
        //   base/
        //     hwmon0/          ← hwmon_path
        //       name           "drivetemp"
        //       temp1_input    "42000"
        //     block/
        //       sda/           ← sibling block device
        let base = tempdir().unwrap();
        let hwmon0 = base.path().join("hwmon0");
        fs::create_dir(&hwmon0).unwrap();
        fs::write(hwmon0.join("name"), "drivetemp\n").unwrap();
        fs::write(hwmon0.join("temp1_input"), "42000\n").unwrap();
        fs::create_dir_all(base.path().join("block").join("sda")).unwrap();

        let c = HealthCollector::new();
        c.collect_temperatures_from(base.path());
    }

    #[test]
    fn test_resolve_block_device_returns_none() {
        // Walk terminates at root without finding a block/ sibling → None.
        let result = resolve_block_device(Path::new("/nonexistent_path_xyz"));
        assert!(result.is_none());
    }

    #[test]
    fn test_extract_nvme_controller() {
        let path = "/sys/devices/pci0000:00/0000:00:02.4/0000:02:00.0/nvme/nvme0/hwmon3";
        assert_eq!(extract_nvme_controller(path), Some("nvme0".to_string()));
    }

    #[test]
    fn test_extract_nvme_controller_no_match() {
        assert_eq!(extract_nvme_controller("/sys/devices/pci/something"), None);
    }

    #[test]
    fn test_first_entry_with_entries() {
        let dir = tempdir().unwrap();
        let sub = dir.path().join("sda");
        fs::create_dir(&sub).unwrap();
        let result = first_entry(&dir.path().to_path_buf());
        assert_eq!(result, Some("sda".to_string()));
    }

    #[test]
    fn test_first_entry_empty_dir() {
        let dir = tempdir().unwrap();
        let result = first_entry(&dir.path().to_path_buf());
        assert!(result.is_none());
    }

    #[test]
    fn test_first_entry_nonexistent_dir() {
        let result = first_entry(&PathBuf::from("/nonexistent/dir"));
        assert!(result.is_none());
    }
}
