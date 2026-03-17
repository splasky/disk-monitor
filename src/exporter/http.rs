use axum::{routing::get, Router};
use metrics_exporter_prometheus::PrometheusBuilder;

pub async fn run_http() {
    let recorder = PrometheusBuilder::new().install_recorder().unwrap();

    let app = Router::new().route(
        "/metrics",
        get(move || async move { recorder.render() }),
    );

    let listener = tokio::net::TcpListener::bind("0.0.0.0:9101")
        .await
        .unwrap();

    axum::serve(listener, app).await.unwrap();
}