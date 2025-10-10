use axum::{ response::IntoResponse, Json };
use serde_json::json;

use crate::handlers::auth_handlers::LoggedInUser;

pub async fn get_me_handler(
    // Ganti LoggedInUser(user) menjadi pola struct:
    LoggedInUser { email }: LoggedInUser
) -> impl IntoResponse {
    // Sekarang, variabel 'email' sudah tersedia langsung dari field struct
    Json(
        json!({
        "status": "success",
        "message": "Data pengguna terautentikasi berhasil diambil.",
        "user_email": email, // Gunakan 'email'
    })
    )
}
