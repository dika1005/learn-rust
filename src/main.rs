use axum::{Router, routing::get};
use std::net::SocketAddr;
use dotenvy::dotenv;
use std::env;
use std::sync::Arc; // <-- tambahkan impor ini
use sqlx::MySql;    // <-- tambahkan impor ini
use sqlx::Pool;     // <-- tambahkan impor ini

mod db;
mod routes;
mod handlers;

// Definisikan struct state bersama (shared state) Anda
#[derive(Clone, Debug)]
pub struct AppState {
    pub db: Pool<MySql>,
}

#[tokio::main]
async fn main() {
    dotenv().ok();
    println!("DATABASE_URL = {:?}", env::var("DATABASE_URL").ok());

    let pool = db::init_db().await;

    // Buat instance dari AppState Anda dan bungkus dengan Arc
    let state = Arc::new(AppState { db: pool });

    let app = Router::new()
        .route("/", get(|| async { "Hello from Axum + MySQL!" }))
        .merge(routes::user_routes())
        .with_state(state); // <-- Teruskan instance AppState di sini

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("🚀 Server running at http://{}", addr);

    axum::serve(tokio::net::TcpListener::bind(addr).await.unwrap(), app)
        .await
        .unwrap();
}