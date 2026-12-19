use mymusic_server::config::AppConfig;
use mymusic_server::db::{init_pool, seed_database};
use mymusic_server::storage::LocalStorage;
use mymusic_server::{build_app, AppState};
use std::net::SocketAddr;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let config = AppConfig::from_env();
    let storage = LocalStorage::new(config.storage_local_path.clone())?;
    let pool = init_pool(&config.database_url).await?;

    if let Err(err) = seed_database(&pool, &storage).await {
        tracing::warn!("Seed notice: {}", err);
    }

    let addr: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;
    let state = AppState::new(pool, storage, config);
    let app = build_app(state);

    tracing::info!("MyMusic Rust Server listening on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
