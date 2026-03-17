use std::fs;
use metrics::{counter, gauge};

pub struct DiskCollector;

impl DiskCollector {
    pub fn new() -> Self {
        Self
    }

    pub fn collect(&self) {
        let content = match fs::read_to_string("/proc/diskstats") {
            Ok(c) => c,
            Err(_) => return,
        };

        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 14 {
                continue;
            }

            let device = parts[2];

            // sectors read/written
            let read_sectors: u64 = parts[5].parse().unwrap_or(0);
            let write_sectors: u64 = parts[9].parse().unwrap_or(0);

            let read_bytes = read_sectors * 512;
            let write_bytes = write_sectors * 512;

            counter!("disk_read_bytes_total", read_bytes, "device" => device.to_string());
            counter!("disk_write_bytes_total", write_bytes, "device" => device.to_string());

            // io time
            let io_time_ms: u64 = parts[12].parse().unwrap_or(0);
            gauge!("disk_io_time_ms", io_time_ms as f64, "device" => device.to_string());
        }
    }
}