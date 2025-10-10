use axum::{ Router, routing::get };
use std::sync::Arc;

use crate::{ handlers::user_handlers::get_me_handler, AppState };

/// Mendefinisikan rute-rute yang berhubungan dengan pengguna (termasuk yang terproteksi).
pub fn user_routes() -> Router<Arc<AppState>> {
    Router::new()
        // Rute terproteksi: /me
        // Rute ini otomatis akan melewati middleware LoggedInUser
        .route("/me", get(get_me_handler))
}
