use tokio::{process::Command, sync::watch};
use tracing::info;

use crate::{TransmissionArgs, port_manager::Mapping};

/// Sets the peer port of Transmission to the mapped TCP port.
pub async fn maintain(
    args: TransmissionArgs,
    mut mappings: watch::Receiver<Option<Mapping>>,
) -> eyre::Result<()> {
    if let Some(address) = &args.address {
        info!("Using {} for transmission", address);
    }

    let mut current = None;

    while mappings.changed().await.is_ok() {
        let Some(port) = mappings
            .borrow_and_update()
            .map(|mapping| mapping.ports.tcp)
        else {
            continue;
        };
        if current == Some(port) {
            continue;
        }

        let mut command = Command::new("transmission-remote");
        if let Some(address) = &args.address {
            command.arg(address);
        }
        // TODO: leaked in `ps`, pass through STDIN
        if let (Some(user), Some(pass)) = (&args.rpc_user, &args.rpc_pass) {
            command.args(["--auth", &format!("{user}:{pass}")]);
        }
        command.args(["--port", &port.to_string()]).status().await?;

        current = Some(port);
    }

    Ok(())
}
