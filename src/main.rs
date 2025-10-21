// File: src/main.rs (Gunakan kode ini sebagai yang terakhir)

use axum::{ Router, routing::get, serve };
use std::{ net::SocketAddr, sync::Arc };
use axum::http::Method;
use dotenvy::dotenv;
use std::env;
use sqlx::{ MySql, Pool };
use tower_http::cors::{ CorsLayer, AllowOrigin, AllowMethods, AllowHeaders };

mod db;
mod routes;
mod handlers;
// `lib.rs` is the library root of this crate and should not be declared with `mod lib;` here.
// Refer to its items via the crate name (e.g. `learn_rust::...`) or `crate::` from library code.

use routes::{ auth_routes, user_routes };
use routes::scrape_routes::scrape_routes; 

// AppState tetap didefinisikan di sini
#[derive(Clone, Debug)]
pub struct AppState {
    pub db: Pool<MySql>,
}

#[tokio::main]
async fn main() {
    dotenv().ok();
    println!("DATABASE_URL = {:?}", env::var("DATABASE_URL").ok());

    let pool = db::init_db().await;
    let state = Arc::new(AppState { db: pool });

    // Initialize browser pool if compiled with the `browser` feature
    #[cfg(feature = "browser")]
    {
        let size: usize = env::var("BROWSER_POOL_SIZE").ok().and_then(|s| s.parse().ok()).unwrap_or(2);
        println!("Initializing BrowserPool with {} workers", size);
        // Call via crate root (library) so the module is found when lib.rs exposes it.
        let _ = learn_rust::browser_pool::init_global_pool(size);
    }

    // --- Konfigurasi CORS ---
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(["http://localhost:3000".parse().unwrap()]))
        .allow_methods(AllowMethods::list([Method::GET, Method::POST, Method::OPTIONS]))
        .allow_headers(AllowHeaders::list(["content-type".parse().unwrap(), "authorization".parse().unwrap(), "x-requested-with".parse().unwrap()]))
        .allow_credentials(true);

    // --- Router Tanpa State (Anime & Umum) ---
    // Router ini bertipe Router<()>. Ini harus dipisah dari yang ber-state.
    let public_and_scrape_routes = Router::new()
        .route("/", get(|| async { "Hello from Axum + MySQL! (v2.0)" }))
        .nest("/api/v1/anime", scrape_routes()); 

    // --- Router Ber-State (Auth & User) ---
    // Router ini bertipe Router<Arc<AppState>>.
    let auth_and_user_routes = Router::new()
        .merge(auth_routes()) 
        .merge(Router::new().nest("/user", user_routes()))
        .with_state(state.clone()); // Terapkan state di sini.

    // --- Router Utama: Gabungkan keduanya dan jalankan server ---
    let app = Router::new()
        // 1. Gabungkan router yang tidak ber-state (tidak memerlukan .with_state)
        .merge(public_and_scrape_routes)
        
        // 2. Gabungkan router yang sudah ber-state (Merge Aman karena keduanya adalah Router)
        .merge(auth_and_user_routes) 
        
        // 3. Terapkan CORS di akhir
        .layer(cors); 
        
    // Catatan: TIDAK PERLU .with_state(state) di router app karena auth_and_user_routes sudah memilikinya.

    // Read bind host and port from environment with sensible defaults
    let host = env::var("BIND_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port: u16 = env::var("BIND_PORT").ok().and_then(|s| s.parse().ok()).unwrap_or(3000);

    let addr = SocketAddr::from((host.parse::<std::net::IpAddr>().unwrap_or([127, 0, 0, 1].into()), port));
    println!("🚀 Server running at http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.expect("Failed to bind address");

    // Graceful shutdown on Ctrl+C
    let server = serve(listener, app.into_make_service()); // TIDAK perlu app.with_state(state) lagi.
    let shutdown = async {
        tokio::signal::ctrl_c().await.expect("failed to install Ctrl+C handler");
        println!("Shutting down");
    };

    tokio::select! {
        _ = server => {},
        _ = shutdown => {},
    }
}