use std::{convert::Infallible, net::Ipv4Addr, time::Duration};

use eyre::{Context, bail};
use natpmp::{NatpmpAsync, Protocol, Response};
use tokio::{
    net::UdpSocket,
    sync::watch,
    time::{Instant, interval, timeout},
};
use tracing::{error, info, warn};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Ports {
    pub udp: u16,
    pub tcp: u16,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Mapping {
    pub public_address: Ipv4Addr,
    pub ports: Ports,
}

const RENEWAL_INTERVAL: Duration = Duration::from_secs(45);
const RETRY_DELAY: Duration = Duration::from_secs(5);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(5);
const LOCAL_PORT: u16 = 0; // Use port 0 to bind to any available local port
const REQUESTED_PORT: u16 = 1; // Request port 1, NAT-PMP will assign a port
const PORT_MAPPING_LIFETIME: u32 = 60; // 60 second lifetime

/// Requests the port mapping and renews it before it expires.
/// Publishes `None` while there is no valid mapping.
pub async fn maintain(gateway: Ipv4Addr, mappings: &watch::Sender<Option<Mapping>>) -> Infallible {
    let mut renewal = interval(RENEWAL_INTERVAL);
    let mut expiry = Instant::now();

    loop {
        renewal.tick().await;

        match request_mapping(gateway).await {
            Ok(mapping) => {
                expiry = Instant::now() + Duration::from_secs(PORT_MAPPING_LIFETIME.into());

                if mappings.send_if_modified(|current| current.replace(mapping) != Some(mapping)) {
                    info!(
                        public_address = %mapping.public_address,
                        tcp = mapping.ports.tcp,
                        udp = mapping.ports.udp,
                        "Port mapping changed"
                    );
                }
            }
            Err(error) => {
                error!("Port mapping request failed: {error:#}");

                if Instant::now() >= expiry
                    && mappings.send_if_modified(|current| current.take().is_some())
                {
                    warn!("Port mapping expired");
                }

                renewal.reset_after(RETRY_DELAY);
            }
        }
    }
}

async fn request_mapping(gateway: Ipv4Addr) -> eyre::Result<Mapping> {
    timeout(RESPONSE_TIMEOUT, async {
        // A new socket for each attempt, so that a late response to an
        // earlier request cannot be read as the response to this one.
        let mut client = natpmp::new_tokio_natpmp_with(gateway).await?;

        client.send_public_address_request().await?;
        let Response::Gateway(response) = client.read_response_or_retry().await? else {
            bail!("Unexpected response to the public address request");
        };

        Ok(Mapping {
            public_address: *response.public_address(),
            ports: Ports {
                udp: request_port(&client, Protocol::UDP).await?,
                tcp: request_port(&client, Protocol::TCP).await?,
            },
        })
    })
    .await
    .wrap_err("No response from the gateway")?
}

async fn request_port(client: &NatpmpAsync<UdpSocket>, protocol: Protocol) -> eyre::Result<u16> {
    client
        .send_port_mapping_request(protocol, LOCAL_PORT, REQUESTED_PORT, PORT_MAPPING_LIFETIME)
        .await?;

    match (protocol, client.read_response_or_retry().await?) {
        (Protocol::UDP, Response::UDP(mapping)) | (Protocol::TCP, Response::TCP(mapping)) => {
            Ok(mapping.public_port())
        }
        _ => bail!("Unexpected response to the {protocol:?} mapping request"),
    }
}
