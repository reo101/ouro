use std::time::Duration;

use eyre::WrapErr;
use tokio::{fs, process::Command, sync::watch, time::sleep};
use tracing::{info, warn};

use crate::{TransmissionArgs, port_manager::Mapping};

const RETRY_DELAY: Duration = Duration::from_secs(5);

/// Sets the peer port of Transmission to the mapped TCP port.
pub async fn maintain(
    args: TransmissionArgs,
    mut mappings: watch::Receiver<Option<Mapping>>,
) -> eyre::Result<()> {
    if let Some(address) = &args.address {
        info!("Using {} for transmission", address);
    }

    let password = match (&args.rpc_pass, &args.rpc_pass_file) {
        (Some(password), _) => Some(password.clone()),
        (None, Some(path)) => Some(
            fs::read_to_string(path)
                .await
                .wrap_err_with(|| format!("Failed to read {}", path.display()))?
                .trim_end_matches('\n')
                .to_owned(),
        ),
        (None, None) => None,
    };
    let auth = args
        .rpc_user
        .as_ref()
        .zip(password)
        .map(|(user, password)| format!("{user}:{password}"));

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
            if let Some(auth) = &auth {
                command.arg("--authenv").env("TR_AUTH", auth);
            }
            command.args(["--port", &port.to_string()]);

            if !command.status().await?.success() {
                warn!(
                    "transmission-remote failed, retrying in {} seconds",
                    RETRY_DELAY.as_secs()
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
