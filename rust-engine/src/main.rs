// main.rs — Entry point for the Rust mining engine.
//
// Sets up the Axum HTTP server with all routes, injects shared chain state,
// and configures CORS so the Go node can call these internal APIs.
// Listens on PORT env var (default: 9090).

mod api;
mod chain;
mod crypto;
mod error;
mod miner;
mod models;

use std::sync::{Arc, RwLock};

use axum::{
    routing::{get, post},
    Router,
};
use tower_http::cors::{Any, CorsLayer};
use tracing::info;

use chain::{Chain, SharedChain};

#[tokio::main]
async fn main() {
    // Initialize structured logging from RUST_LOG env var (default: info)
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    // Read configuration from environment variables
    let port = std::env::var("PORT").unwrap_or_else(|_| "9090".to_string());
    let difficulty: u32 = std::env::var("INITIAL_DIFFICULTY")
        .unwrap_or_else(|_| "4".to_string())
        .parse()
        .unwrap_or(4);

    // Create the shared chain state — all handlers share this via Arc<RwLock>
    let chain: SharedChain = Arc::new(RwLock::new(Chain::new(difficulty)));

    info!(difficulty, "Blockchain initialized with genesis block");

    // CORS: allow any origin since Go node may run on a different host in Docker
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    // Build the router and register all endpoints
    let app = Router::new()
        // Chain endpoints
        .route("/chain", get(api::get_chain))
        .route("/chain/length", get(api::get_chain_length))
        .route("/chain/validate", post(api::validate_chain))
        .route("/chain/replace", post(api::replace_chain))
        // Block endpoints
        .route("/blocks/mine", post(api::mine_block_handler))
        .route("/blocks/validate", post(api::validate_block))
        // Wallet / crypto endpoints
        .route("/wallet/generate", post(api::generate_wallet))
        .route("/wallet/sign", post(api::sign_message))
        .route("/wallet/verify", post(api::verify_signature))
        // Inject shared state and CORS middleware
        .with_state(chain)
        .layer(cors);

    let addr = format!("0.0.0.0:{}", port);
    info!(address = %addr, "Rust mining engine starting");

    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
