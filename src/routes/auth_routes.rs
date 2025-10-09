use axum::{Router, routing::post};
use std::sync::Arc;
use crate::{handlers::auth_handlers::{register_handler, login_handler, logout_handler}, AppState};

pub fn auth_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/register", post(register_handler))
        .route("/login", post(login_handler))
        .route("/logout", post(logout_handler))
}
