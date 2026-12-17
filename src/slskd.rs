use tokio::{fs, process::Command};
use tracing::info;

use crate::port_manager::Mappings;

const OVERRIDE_DIRECTORY: &str = "/run/systemd/system/slskd.service.d";

/// Restarts slskd with the mapped TCP port as its listen port.
pub async fn maintain(mut mappings: Mappings) -> eyre::Result<()> {
    let mut current = None;

    while mappings.changed().await.is_ok() {
        let Some(port) = mappings.borrow_and_update().map(|ports| ports.tcp) else {
            continue;
        };
        if current == Some(port) {
            continue;
        }

        info!("Restarting slskd with listen port {port}");
        Command::new("systemctl")
            .args(["stop", "slskd.service"])
            .status()
            .await?;
        fs::create_dir_all(OVERRIDE_DIRECTORY).await?;
        fs::write(
            format!("{OVERRIDE_DIRECTORY}/override.conf"),
            format!("[Service]\nEnvironment=SLSKD_SLSK_LISTEN_PORT={port}\n"),
        )
        .await?;
        Command::new("systemctl")
            .arg("daemon-reload")
            .status()
            .await?;
        Command::new("systemctl")
            .args(["start", "slskd.service"])
            .status()
            .await?;

        current = Some(port);
    }

    Ok(())
}
