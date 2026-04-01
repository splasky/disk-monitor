use axum::{routing::get, Router};
use axum::response::Html;
use metrics::{counter, gauge};
use metrics_exporter_prometheus::PrometheusBuilder;

pub async fn run_http() {
    let handle = PrometheusBuilder::new()
        .install_recorder()
        .unwrap();

    tokio::spawn(async move {
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
            counter!("test_metric_total", 1, "label" => "value");
            gauge!("test_gauge", 42.0, "device" => "sda");
        }
    });

    let app = Router::new().route(
        "/metrics",
        get(move || {
            async move {
                Html("test_output".to_string())
            }
        }),
    );

    let listener = tokio::net::TcpListener::bind("0.0.0.0:9101").await.unwrap();

    axum::serve(listener, app).await.unwrap();
}
