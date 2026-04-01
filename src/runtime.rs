use crate::collector::disk::DiskCollector;
use crate::exporter::http::run_http;

use std::sync::Arc;
use tokio::time::{sleep, Duration};

pub async fn run() {
    let collector = Arc::new(DiskCollector::new());

    collector.collect();

    let c = collector.clone();
    tokio::spawn(async move {
        loop {
            sleep(Duration::from_secs(1)).await;
            c.collect();
        }
    });

    run_http().await;
}
