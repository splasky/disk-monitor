use crate::collector::disk::DiskCollector;
use crate::collector::fs::FsCollector;
use crate::collector::health::HealthCollector;
use crate::exporter::http::run_http;
use metrics_exporter_prometheus::PrometheusBuilder;
use metrics_exporter_prometheus::PrometheusHandle;

use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::time::{sleep, Duration};

pub async fn run() {
    let handle = PrometheusBuilder::new()
        .install_recorder()
        .expect("failed to install Prometheus recorder");
    let listener = TcpListener::bind("0.0.0.0:9101")
        .await
        .expect("failed to bind to 0.0.0.0:9101");
    run_inner(handle, listener, Duration::from_secs(15)).await;
}

pub(crate) async fn run_inner(
    handle: PrometheusHandle,
    listener: TcpListener,
    interval: Duration,
) {
    let disk_collector = Arc::new(DiskCollector::new());
    let fs_collector = Arc::new(FsCollector::new());
    let health_collector = Arc::new(HealthCollector::new());

    disk_collector.collect();
    fs_collector.collect();
    health_collector.collect();

    let dc = disk_collector.clone();
    let fc = fs_collector.clone();
    let hc = health_collector.clone();
    tokio::spawn(async move {
        loop {
            sleep(interval).await;
            dc.collect();
            fc.collect();
            hc.collect();
        }
    });

    run_http(handle, listener).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use metrics_exporter_prometheus::PrometheusBuilder;

    #[tokio::test]
    async fn test_run_inner_starts_server_and_runs_collect_loop() {
        let recorder = PrometheusBuilder::new().build_recorder();
        let handle = recorder.handle();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let task = tokio::spawn(run_inner(handle, listener, Duration::from_millis(1)));

        // Allow the server to start and the collect loop to run at least once.
        tokio::time::sleep(Duration::from_millis(100)).await;

        // Verify the HTTP server is accepting connections.
        let conn = tokio::net::TcpStream::connect(addr).await;
        assert!(conn.is_ok(), "server should be reachable");

        task.abort();
    }
}
