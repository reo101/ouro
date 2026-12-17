//! The part of the gluetun control server API that slskd polls.
//!
//! <https://github.com/qdm12/gluetun-wiki/blob/main/setup/advanced/control-server.md>

use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;
use tokio::net::TcpListener;
use tracing::info;

use crate::port_manager::Mappings;

/// Response to `GET /v1/publicip/ip`. The address is empty while there is
/// no mapping, as gluetun reports it while the VPN is down.
#[derive(Serialize)]
struct PublicIp {
    public_ip: String,
}

/// Response to `GET /v1/portforward`. The port is 0 and the list is empty
/// while there is no mapping. gluetun deprecates `port` in favor of
/// `ports`, and slskd reads `port`.
#[derive(Serialize)]
struct PortForward {
    port: u16,
    ports: Vec<u16>,
}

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

async fn public_ip(State(mappings): State<Mappings>) -> Json<PublicIp> {
    let public_ip = mappings
        .borrow()
        .map(|mapping| mapping.public_address.to_string())
        .unwrap_or_default();

    Json(PublicIp { public_ip })
}

async fn port_forward(State(mappings): State<Mappings>) -> Json<PortForward> {
    let port = mappings.borrow().map(|mapping| mapping.ports.tcp);

    Json(PortForward {
        port: port.unwrap_or(0),
        ports: port.into_iter().collect(),
    })
}
