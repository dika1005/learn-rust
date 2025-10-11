
pub mod user_routes;
pub mod auth_routes;
pub mod scraper_routes;

// Ekspor fungsi supaya bisa dipakai di main.rs
pub use user_routes::user_routes;
pub use auth_routes::auth_routes;
pub use scraper_routes::scraper_routes;

