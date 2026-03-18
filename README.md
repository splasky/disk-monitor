# Rust Disk Exporter

A Prometheus exporter for disk I/O metrics written in Rust.

## Building

```bash
cargo build --release
```

## Running

```bash
cargo run --release
```

The exporter will start on `http://0.0.0.0:9101/metrics`.

## Running with Podman

### Building the Container

```bash
podman build -t rust-disk-exporter .
```

### Running the Container

```bash
podman run -d \
  --name rust-disk-exporter \
  -p 9101:9101 \
  rust-disk-exporter
```

### Running with Privileged Access (for /proc/diskstats)

If you need access to host's disk statistics:

```bash
podman run -d \
  --name rust-disk-exporter \
  -p 9101:9101 \
  --privileged \
  rust-disk-exporter
```

Or use volume mount:

```bash
podman run -d \
  --name rust-disk-exporter \
  -p 9101:9101 \
  -v /proc:/proc:ro \
  rust-disk-exporter
```

## Metrics

The exporter provides the following metrics:

- `disk_read_bytes_total`: Total bytes read per device
- `disk_write_bytes_total`: Total bytes written per device  
- `disk_io_time_ms`: I/O time in milliseconds per device

## Testing

```bash
cargo test
```

## Coverage

Generate code coverage report using [cargo-tarpaulin](https://github.com/xd009642/tarpaulin):

```bash
cargo install cargo-tarpaulin
cargo tarpaulin --out Html
```

The coverage report will be generated at `tarpaulin-report.html`.