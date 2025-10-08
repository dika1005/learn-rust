use axum::{Router, routing::{get, post}};
use crate::handlers::user_handler::{get_users, create_user};
use std::sync::Arc;
use crate::AppState; // <-- Impor AppState di sini

// Beri fungsi ini tipe state
pub fn user_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/users", get(get_users))
        .route("/users", post(create_user))
}