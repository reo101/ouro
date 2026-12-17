use std::time::Duration;

use tokio::{process::Command, time::sleep};
use tracing::{info, warn};

use crate::{TransmissionArgs, port_manager::Mappings};

const RETRY_DELAY: Duration = Duration::from_secs(5);

/// Sets the peer port of Transmission to the mapped TCP port.
pub async fn maintain(args: TransmissionArgs, mut mappings: Mappings) -> eyre::Result<()> {
    if let Some(address) = &args.address {
        info!("Using {} for transmission", address);
    }

    let mut current = None;

    loop {
        let port = mappings
            .borrow_and_update()
            .map(|mapping| mapping.ports.tcp);

        if let Some(port) = port.filter(|port| current != Some(*port)) {
            let mut command = Command::new("transmission-remote");
            if let Some(address) = &args.address {
                command.arg(address);
            }
            // TODO: leaked in `ps`, pass through STDIN
            if let (Some(user), Some(pass)) = (&args.rpc_user, &args.rpc_pass) {
                command.args(["--auth", &format!("{user}:{pass}")]);
            }
            command.args(["--port", &port.to_string()]);

            let output = command.output().await?;
            if !output.status.success() {
                warn!(
                    "transmission-remote failed ({}), retrying in {} seconds: {}",
                    output.status,
                    RETRY_DELAY.as_secs(),
                    String::from_utf8_lossy(&output.stderr).trim_end()
                );
                sleep(RETRY_DELAY).await;
                continue;
            }

            current = Some(port);
        }

        if mappings.changed().await.is_err() {
            return Ok(());
        }
    }
}
