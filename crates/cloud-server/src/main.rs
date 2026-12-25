use std::{env, net::SocketAddr};

use axum::{routing::get, Json, Router};
use cloud_protocol::ServiceStatus;
use tracing_subscriber::EnvFilter;

async fn health() -> &'static str {
    "ok"
}

async fn status() -> Json<ServiceStatus> {
    Json(ServiceStatus {
        name: "cloud-server".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        state: "preview".to_owned(),
    })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let address: SocketAddr = env::var("CLOUD_BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8080".to_owned())
        .parse()?;

    let app = Router::new()
        .route("/healthz", get(health))
        .route("/v1/status", get(status));

    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address, "Cloud preview service listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;

    Ok(())
}
