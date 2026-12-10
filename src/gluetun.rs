//! The part of the gluetun control server API that slskd polls.
//!
//! <https://github.com/qdm12/gluetun-wiki/blob/main/setup/advanced/control-server.md>

use axum::{Json, Router, extract::State, routing::get};
use serde_json::{Value, json};
use tokio::{net::TcpListener, sync::watch};
use tracing::info;

use crate::port_manager::Mapping;

type Mappings = watch::Receiver<Option<Mapping>>;

pub async fn serve(listener: TcpListener, mappings: Mappings) -> eyre::Result<()> {
    let router = Router::new()
        .route("/v1/publicip/ip", get(public_ip))
        .route("/v1/portforward", get(port_forward))
        .with_state(mappings);

    info!(
        "Serving the gluetun control server API on {}",
        listener.local_addr()?
    );
    axum::serve(listener, router).await?;

    Ok(())
}

/// gluetun reports an empty address while the VPN is down.
async fn public_ip(State(mappings): State<Mappings>) -> Json<Value> {
    let public_ip = mappings
        .borrow()
        .map(|mapping| mapping.public_address.to_string())
        .unwrap_or_default();

    Json(json!({ "public_ip": public_ip }))
}

/// gluetun reports port 0 while no port is forwarded.
async fn port_forward(State(mappings): State<Mappings>) -> Json<Value> {
    let port = mappings.borrow().map_or(0, |mapping| mapping.ports.tcp);

    Json(json!({ "port": port }))
}
