//! The part of the gluetun control server API that slskd polls.
//!
//! <https://github.com/qdm12/gluetun-wiki/blob/main/setup/advanced/control-server.md>

use std::net::Ipv4Addr;

use axum::{Json, Router, extract::State, routing::get};
use serde_json::{Value, json};
use tokio::{net::TcpListener, sync::watch};
use tracing::info;

#[derive(Debug, Clone, Copy)]
pub struct Status {
    pub public_address: Ipv4Addr,
    pub port: u16,
}

type StatusReceiver = watch::Receiver<Option<Status>>;

pub async fn serve(listener: TcpListener, status: StatusReceiver) -> eyre::Result<()> {
    let router = Router::new()
        .route("/v1/publicip/ip", get(public_ip))
        .route("/v1/portforward", get(port_forward))
        .with_state(status);

    info!(
        "Serving the gluetun control server API on {}",
        listener.local_addr()?
    );
    axum::serve(listener, router).await?;

    Ok(())
}

/// gluetun reports an empty address while the VPN is down.
async fn public_ip(State(status): State<StatusReceiver>) -> Json<Value> {
    let public_ip = status
        .borrow()
        .map(|status| status.public_address.to_string())
        .unwrap_or_default();

    Json(json!({ "public_ip": public_ip }))
}

/// gluetun reports port 0 while no port is forwarded.
async fn port_forward(State(status): State<StatusReceiver>) -> Json<Value> {
    let port = status.borrow().map_or(0, |status| status.port);

    Json(json!({ "port": port }))
}
