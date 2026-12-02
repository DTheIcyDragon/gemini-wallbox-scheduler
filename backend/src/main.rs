use std::net::SocketAddr;

use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::EnvFilter;

use wallbox_backend::config::AppConfig;
use wallbox_backend::db;
use wallbox_backend::goe_client;
use wallbox_backend::scheduler::{self, AppState};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("wallbox_backend=info,tower_http=info")),
        )
        .init();

    let config = AppConfig::from_env()?;
    let pool = db::init_pool(&config.database_url).await?;
    let http_client = goe_client::build_http_client()?;

    let state = AppState::new(config.clone(), pool, http_client);
    scheduler::spawn_scheduler(state.clone());

    let app = wallbox_backend::build_router(state);
    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    info!(
        "Wallbox-Steuerung hört auf http://{} (Static: {})",
        addr,
        config.static_dir.display()
    );

    let listener = TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    info!("Beende Wallbox-Steuerung...");
}
