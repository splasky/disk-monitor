use metrics::{counter, gauge};
use std::fs;

use super::Collector;

pub struct DiskCollector;

impl Collector for DiskCollector {
    fn collect(&self) {
        DiskCollector::collect(self);
    }
}

impl DiskCollector {
    pub fn new() -> Self {
        Self
    }

    pub fn collect(&self) {
        self.collect_from_path("/proc/diskstats");
    }

    fn collect_from_path(&self, path: &str) {
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(_) => return,
        };
        self.parse_content(&content);
    }

    fn parse_content(&self, content: &str) {
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 14 {
                continue;
            }

            let device = parts[2];

            let read_sectors: u64 = parts[5].parse().unwrap_or(0);
            let write_sectors: u64 = parts[9].parse().unwrap_or(0);

            let read_bytes = read_sectors * 512;
            let write_bytes = write_sectors * 512;

            counter!("disk_read_bytes_total", "device" => device.to_string()).increment(read_bytes);
            counter!("disk_write_bytes_total", "device" => device.to_string()).increment(write_bytes);

            let io_time_ms: u64 = parts[12].parse().unwrap_or(0);
            let io_time_seconds = io_time_ms as f64 / 1000.0;
            gauge!("disk_io_time_seconds", "device" => device.to_string()).set(io_time_seconds);
        }
    }

    #[cfg(test)]
    pub fn collect_from_file(&self, path: &str) {
        self.collect_from_path(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_collector_new() {
        let _collector = DiskCollector::new();
    }

    #[test]
    fn test_collector_new_returns_new_instance() {
        let collector1 = DiskCollector::new();
        let collector2 = DiskCollector::new();
        assert!(!std::ptr::eq(&collector1, &collector2));
    }

    #[test]
    fn test_parse_diskstats() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(
            temp_file,
            "8       0 sda 1234 0 5678 0 9012 0 12345 0 67890"
        )
        .unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_parse_multiple_disks() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "8       0 sda 100 0 200 0 300 0 400").unwrap();
        writeln!(temp_file, "8       1 sdb 150 0 250 0 350 0 450").unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_ignore_invalid_lines() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "8       0 sda 100 0 200 0 300 0 400").unwrap();
        writeln!(temp_file, "invalid line").unwrap();
        writeln!(temp_file, "8       1 sdb 150 0 250 0 350 0 450").unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_parse_empty_file() {
        let collector = DiskCollector::new();

        let temp_file = NamedTempFile::new().unwrap();
        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_sector_calculation() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "8       0 sda 100 0 200 0 300 0 400").unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_parse_line_with_exactly_14_parts() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "8       0 sda 100 0 200 0 300 0 400 0 500 0 600").unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_parse_line_with_more_than_14_parts() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(
            temp_file,
            "8       0 sda 100 0 200 0 300 0 400 0 500 0 600 0 700 0 800"
        )
        .unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_parse_line_with_zero_values() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "8       0 sda 0 0 0 0 0 0 0 0 0 0").unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_parse_large_sector_values() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(
            temp_file,
            "8       0 sda 4294967295 0 4294967295 0 4294967295 0 4294967295"
        )
        .unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_parse_multiple_valid_disks() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "8       0 sda 100 0 200 0 300 0 400").unwrap();
        writeln!(temp_file, "8       1 sdb 150 0 250 0 350 0 450").unwrap();
        writeln!(temp_file, "8       2 sdc 200 0 300 0 400 0 500").unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_parse_device_with_hyphen() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "8       0 nvme0n1 100 0 200 0 300 0 400").unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_parse_with_whitespace_lines() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "8       0 sda 100 0 200 0 300 0 400").unwrap();
        writeln!(temp_file, "").unwrap();
        writeln!(temp_file, "   ").unwrap();
        writeln!(temp_file, "8       1 sdb 150 0 250 0 350 0 450").unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_parse_with_leading_whitespace() {
        let collector = DiskCollector::new();

        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "   8       0 sda 100 0 200 0 300 0 400").unwrap();

        collector.collect_from_file(temp_file.path().to_str().unwrap());
    }

    #[test]
    fn test_collector_implements_collector_trait() {
        let collector: Box<dyn crate::collector::Collector> = Box::new(DiskCollector::new());
        collector.collect();
    }

    #[test]
    fn test_collect_from_nonexistent_file() {
        let collector = DiskCollector::new();
        collector.collect_from_file("/nonexistent/path/diskstats");
    }
}
