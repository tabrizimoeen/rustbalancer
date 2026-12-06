use std::{future::Future, io, path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};
use lb_config::{Config, HttpConfig};
use lb_proxy::HttpServer;
use lb_transport::TcpServer;
use thiserror::Error;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[arg(short, long, global = true)]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Parse and validate the configuration.
    Check,
    /// Start the TCP load balancer.
    Run,
    /// Validate an HTTP proxy configuration.
    CheckHttp,
    /// Start the HTTP reverse proxy.
    RunHttp,
}

#[derive(Debug, Error)]
enum AppError {
    #[error("cannot initialize logging: {0}")]
    Logging(#[from] Box<dyn std::error::Error + Send + Sync>),
    #[error(transparent)]
    Config(#[from] lb_config::ConfigError),
    #[error("cannot register shutdown signals: {0}")]
    Signal(#[source] io::Error),
    #[error("cannot read bound listener address: {0}")]
    ListenerAddress(#[source] io::Error),
    #[error("cannot resolve the HTTP configuration path: {0}")]
    ReloadPath(#[source] io::Error),
    #[error(transparent)]
    Server(#[from] lb_transport::ServerError),
    #[error(transparent)]
    HttpConfig(#[from] lb_config::HttpConfigError),
    #[error(transparent)]
    HttpServer(#[from] lb_proxy::HttpServerError),
}

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), AppError> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .json()
        .try_init()?;
    let config_path = cli.config.unwrap_or_else(|| {
        let example = if matches!(cli.command, Command::RunHttp | Command::CheckHttp) {
            "config/http-example.toml"
        } else {
            "config/example.toml"
        };
        PathBuf::from(example)
    });
    match cli.command {
        Command::Check => {
            let (tcp, backends) = Config::load(&config_path)?.into_parts();
            tracing::info!(listen = %tcp.listen, backends = backends.entries().len(), "configuration valid");
        }
        Command::Run => {
            let shutdown = shutdown_signal().map_err(AppError::Signal)?;
            let server = TcpServer::bind(Config::load(&config_path)?).await?;
            let address = server.local_addr().map_err(AppError::ListenerAddress)?;
            tracing::info!(listen = %address, "TCP listener ready");
            server.serve(shutdown).await?;
        }
        Command::CheckHttp => {
            let config = HttpConfig::load(&config_path)?;
            HttpServer::validate_security(&config)?;
            tracing::info!(listen = %config.listen, routes = config.router.route_count(), "HTTP configuration valid");
        }
        Command::RunHttp => {
            let shutdown = shutdown_signal().map_err(AppError::Signal)?;
            let reload_path = std::path::absolute(config_path).map_err(AppError::ReloadPath)?;
            let config = HttpConfig::load(&reload_path)?;
            let tls = config.tls.is_some();
            let server = HttpServer::bind_with_reload(config, Some(reload_path)).await?;
            let address = server.local_addr().map_err(AppError::ListenerAddress)?;
            if let Some(address) = server.admin_addr().map_err(AppError::ListenerAddress)? {
                tracing::info!(listen = %address, "management listener ready");
            }
            tracing::info!(listen = %address, tls, "HTTP listener ready");
            server.serve(shutdown).await?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn shutdown_signal() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
    })
}

#[cfg(windows)]
fn shutdown_signal() -> io::Result<impl Future<Output = ()>> {
    let mut interrupt = tokio::signal::windows::ctrl_c()?;
    Ok(async move {
        interrupt.recv().await;
    })
}
