use axum::{ Router, routing::get, serve };
use std::{ net::SocketAddr, sync::Arc };
use axum::http::Method;
use dotenvy::dotenv;
use std::env;
use sqlx::{ MySql, Pool };
use tower_http::cors::{ CorsLayer, AllowOrigin, AllowMethods, AllowHeaders }; // Import untuk CORS

mod db;
mod routes;
mod handlers;

use routes::{ auth_routes, user_routes };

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

    // --- Konfigurasi CORS ---
    // Ini PENTING agar frontend Next.js (yang berjalan di localhost:3000)
    // bisa mengirim request ke backend Rust (juga di localhost:3000, atau port lain jika di-proxy)
    // dan yang paling penting, mengizinkan pengiriman cookie JWT.
    let cors = CorsLayer::new()
        // Mengizinkan request dari Next.js (misalnya, di http://localhost:3001 jika berbeda)
        // Kita gunakan Any karena proxy Next.js akan memetakan ke /api
        // Namun, jika Next.js berjalan di port lain (misal 3001) kita harus izinkan
        .allow_origin(
            AllowOrigin::list([
                "http://localhost:3000".parse().unwrap(),
                // Tambahkan origin Next.js produksi di sini nanti!
            ])
        )
        // Mengizinkan method yang kita gunakan (POST untuk login/register, GET untuk /me)
        .allow_methods(AllowMethods::list([
            Method::GET,
            Method::POST,
            Method::OPTIONS,
        ]))
        // Mengizinkan header yang diperlukan (tidak menggunakan wildcard ketika credentials=true)
        .allow_headers(AllowHeaders::list([
            "content-type".parse().unwrap(),
            "authorization".parse().unwrap(),
            "x-requested-with".parse().unwrap(),
        ]))
        // INI KRITIS: Mengizinkan pengiriman cookie JWT
        .allow_credentials(true);

    // --- Router Utama ---
    let app = Router::new()
        // Rute publik
        .route(
            "/",
            get(|| async { "Hello from Axum + MySQL! (v2.0)" })
        )
        // Rute auth dan user
        .merge(auth_routes()) // Merged rute auth (public)
        .merge(Router::new().nest("/user", user_routes())) // Merged rute user (protected)
        // Terapkan AppState ke semua rute
        .with_state(state)
        // Terapkan CORS layer ke seluruh aplikasi
        .layer(cors);

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("🚀 Server running at http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.expect("Failed to bind address");

    serve(listener, app).await.unwrap();
}
