use axum::{
    extract::State,
    response::IntoResponse,
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use bcrypt::{verify, hash, DEFAULT_COST};
use jsonwebtoken::{encode, Header, EncodingKey};
use chrono::Utc;
use axum_extra::extract::cookie::{Cookie, CookieJar};
use time::Duration;

use crate::AppState;

#[derive(Deserialize)]
pub struct RegisterRequest {
    pub name: String,
    pub email: String,
    pub password: String,
    pub alamat: Option<String>,
}

#[derive(Serialize)]
pub struct RegisterResponse {
    pub message: String,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct LoginResponse {
    pub message: String,
}

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: String,
    exp: usize,
}

// ======================================
// REGISTER HANDLER
// ======================================
pub async fn register_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<RegisterRequest>,
) -> Result<Json<RegisterResponse>, (StatusCode, String)> {
    // Cek apakah email sudah digunakan
    let existing: Option<i64> = sqlx::query_scalar!(
        "SELECT COUNT(*) as count FROM users WHERE email = ?",
        payload.email
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if existing.unwrap_or(0) > 0 {
        return Err((StatusCode::BAD_REQUEST, "Email sudah terdaftar".into()));
    }

    // Hash password
    let hashed = hash(&payload.password, DEFAULT_COST)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    // Insert ke database
    sqlx::query!(
        "INSERT INTO users (name, email, password, address) VALUES (?, ?, ?, ?)",
        payload.name,
        payload.email,
        hashed,
        payload.alamat
    )
    .execute(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(RegisterResponse {
        message: "Registrasi berhasil!".into(),
    }))
}

// ======================================
// LOGIN HANDLER
// ======================================
pub async fn login_handler(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Json(payload): Json<LoginRequest>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    // Cek user
    let user = sqlx::query!(
        "SELECT id, email, password FROM users WHERE email = ?",
        payload.email
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let user = match user {
        Some(u) => u,
        None => return Err((StatusCode::UNAUTHORIZED, "User tidak ditemukan".into())),
    };

    // Verifikasi password
    if !verify(&payload.password, &user.password).unwrap_or(false) {
        return Err((StatusCode::UNAUTHORIZED, "Password salah".into()));
    }

    // Buat JWT
    let secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| "secretkey123".to_string());
    let expiration = Utc::now()
        .checked_add_signed(chrono::Duration::hours(2))
        .unwrap()
        .timestamp() as usize;

    let claims = Claims {
        sub: user.email.clone(),
        exp: expiration,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    // Simpan JWT ke cookie
    let cookie = Cookie::build(("jwt", token))
        .http_only(true)
        .secure(false) // ganti true kalau pakai HTTPS
        .path("/")
        .max_age(Duration::hours(2))
        .build();

    let updated_jar = jar.add(cookie);

    Ok((updated_jar, Json(LoginResponse { message: "Login berhasil!".into() })))
}

// ======================================
// LOGOUT HANDLER
// ======================================
pub async fn logout_handler(jar: CookieJar) -> impl IntoResponse {
    let cookie = Cookie::build(("jwt", ""))
        .http_only(true)
        .path("/")
        .max_age(Duration::seconds(0))
        .build();

    let jar = jar.add(cookie);

    (jar, Json(serde_json::json!({ "message": "Logout berhasil!" })))
}
