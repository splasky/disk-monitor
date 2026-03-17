mod collector;
mod exporter;
mod runtime;

use runtime::run;

#[tokio::main]
async fn main() {
    run().await;
}
