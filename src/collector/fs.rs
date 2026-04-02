use metrics::gauge;
use nix::sys::statvfs::statvfs;
use std::fs;

use super::Collector;

const SKIP_FS_TYPES: &[&str] = &[
    "proc",
    "sysfs",
    "devtmpfs",
    "devpts",
    "tmpfs",
    "cgroup",
    "cgroup2",
    "pstore",
    "debugfs",
    "tracefs",
    "securityfs",
    "configfs",
    "fusectl",
    "hugetlbfs",
    "mqueue",
    "binfmt_misc",
    "overlay",
    "autofs",
    "rpc_pipefs",
    "nfsd",
    "efivarfs",
    "squashfs",
];

pub struct FsCollector;

impl FsCollector {
    pub fn new() -> Self {
        Self
    }

    pub fn collect(&self) {
        self.collect_from_path("/proc/mounts");
    }

    fn collect_from_path(&self, path: &str) {
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(_) => return,
        };
        self.parse_mounts(&content);
    }

    fn parse_mounts(&self, content: &str) {
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            // /proc/mounts fields: device mountpoint fstype options dump pass
            if parts.len() < 3 {
                continue;
            }
            let device = parts[0];
            let mountpoint = parts[1];
            let fstype = parts[2];

            if SKIP_FS_TYPES.contains(&fstype) {
                continue;
            }

            let stat = match statvfs(mountpoint) {
                Ok(s) => s,
                Err(_) => continue,
            };

            // f_frsize is the fundamental block size; all block counts use this unit
            let frsize = stat.fragment_size() as u64;
            let blocks_total = stat.blocks() as u64;
            let blocks_avail = stat.blocks_available() as u64;
            let used_bytes = blocks_total.saturating_sub(blocks_avail) * frsize;
            let free_bytes = blocks_avail * frsize;

            gauge!("disk_usage_bytes", "mountpoint" => mountpoint.to_string(), "device" => device.to_string()).set(used_bytes as f64);
            gauge!("disk_free_bytes", "mountpoint" => mountpoint.to_string(), "device" => device.to_string()).set(free_bytes as f64);

            let files_total = stat.files() as u64;
            if files_total > 0 {
                let files_used = files_total.saturating_sub(stat.files_free() as u64);
                let inode_usage = files_used as f64 / files_total as f64;
                gauge!("disk_inode_usage", "mountpoint" => mountpoint.to_string(), "device" => device.to_string()).set(inode_usage);
            }
        }
    }
}

impl Collector for FsCollector {
    fn collect(&self) {
        FsCollector::collect(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fs_collector_new() {
        let _collector = FsCollector::new();
    }

    #[test]
    fn test_parse_mounts_empty() {
        let collector = FsCollector::new();
        collector.parse_mounts("");
    }

    #[test]
    fn test_parse_mounts_skips_tmpfs() {
        let collector = FsCollector::new();
        let content = "tmpfs /run tmpfs rw,nosuid,nodev 0 0\n";
        collector.parse_mounts(content);
    }

    #[test]
    fn test_parse_mounts_skips_short_lines() {
        let collector = FsCollector::new();
        let content = "device\nmount\n";
        collector.parse_mounts(content);
    }

    #[test]
    fn test_collector_implements_trait() {
        let collector: Box<dyn crate::collector::Collector> = Box::new(FsCollector::new());
        collector.collect();
    }

    #[test]
    fn test_collect_from_nonexistent_path() {
        let collector = FsCollector::new();
        collector.collect_from_path("/nonexistent/path/mounts");
    }
}
