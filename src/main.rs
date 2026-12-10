use clap::{Args, Parser, Subcommand};
use eyre::WrapErr;
use std::{
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
};
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    sync::watch,
};
use tracing::info;

pub mod firewall;
pub mod gluetun;
pub mod port_manager;
pub mod transmission;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    #[clap(flatten)]
    pub global_args: GlobalArgs,

    /// Service to manage (slskd or transmission)
    #[command(subcommand)]
    pub service: ServiceType,
}

#[derive(Debug, Clone, Args)]
pub struct GlobalArgs {
    /// VPN Gateway IP (typically 10.2.0.1 for many VPNs)
    #[arg(long, default_value = "10.2.0.1")]
    pub gateway: Ipv4Addr,

    /// VPN interface name
    #[arg(long, default_value = "proton0")]
    pub vpn_interface: String,
}

#[derive(Debug, Clone, Subcommand)]
pub enum ServiceType {
    Slskd(SlskdArgs),
    Transmission(TransmissionArgs),
}

#[derive(Debug, Clone, Args)]
pub struct SlskdArgs {
    /// Address of the gluetun control server API that slskd polls
    #[arg(long, default_value = "127.0.0.1:8000")]
    pub listen: SocketAddr,
}

#[derive(Debug, Clone, Args)]
pub struct TransmissionArgs {
    /// Transmission RPC username
    #[arg(long)]
    pub rpc_user: Option<String>,

    /// Transmission RPC password
    #[arg(long)]
    pub rpc_pass: Option<String>,

    /// File that contains the Transmission RPC password
    #[arg(long, conflicts_with = "rpc_pass")]
    pub rpc_pass_file: Option<PathBuf>,

    /// Transmission address
    #[arg(long)]
    pub address: Option<String>,
}

#[tokio::main]
async fn main() -> eyre::Result<()> {
    tracing_subscriber::fmt::init();
    let args = Cli::parse();
    let GlobalArgs {
        gateway,
        vpn_interface,
    } = args.global_args;

    let (mappings, receiver) = watch::channel(None);

    let mut firewall = tokio::spawn(firewall::maintain(vpn_interface, receiver.clone()));
    let service = async move {
        match args.service {
            ServiceType::Slskd(SlskdArgs { listen }) => {
                gluetun::serve(TcpListener::bind(listen).await?, receiver).await
            }
            ServiceType::Transmission(args) => transmission::maintain(args, receiver).await,
        }
    };

    let result = tokio::select! {
        never = port_manager::maintain(gateway, &mappings) => match never {},
        result = service => result,
        result = &mut firewall => return result?,
        result = terminated() => {
            info!("Received shutdown signal");
            result.wrap_err("Failed to listen for shutdown signals")
        }
    };

    // The firewall task removes its rules when the channel closes.
    drop(mappings);
    firewall.await??;

    result
}

/// Completes on SIGINT or SIGTERM. systemd stops a service with SIGTERM.
async fn terminated() -> std::io::Result<()> {
    let mut terminate = signal(SignalKind::terminate())?;

    tokio::select! {
        result = tokio::signal::ctrl_c() => result,
        _ = terminate.recv() => Ok(()),
    }
}
