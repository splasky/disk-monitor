use crate::collector::disk::DiskCollector;
use crate::exporter::http::run_http;

use std::sync::Arc;
use tokio::time::{sleep, Duration};

pub async fn run() {
    let collector = Arc::new(DiskCollector::new());

    let c = collector.clone();
    tokio::spawn(async move {
        loop {
            c.collect();
            sleep(Duration::from_secs(1)).await;
        }
    });

    run_http().await;
}
