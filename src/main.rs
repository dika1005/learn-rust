use axum::{Router, routing::get, serve};
use std::{net::SocketAddr, sync::Arc};
use dotenvy::dotenv;
use std::env;
use sqlx::{MySql, Pool};

mod db;
mod routes;
mod handlers;

use routes::{auth_routes, user_routes};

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

    let app = Router::new()
        .route("/", get(|| async { "Hello from Axum + MySQL!" }))
        .merge(auth_routes().with_state(state.clone()))
        .merge(user_routes().with_state(state.clone()));

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("🚀 Server running at http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind address");

    serve(listener, app).await.unwrap();
}
