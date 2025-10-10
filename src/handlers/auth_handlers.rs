use axum::{
    extract::{ State, FromRequestParts },
    response::{ IntoResponse, Response },
    http::{ StatusCode, request::Parts },
    Json,
};
use serde::{ Deserialize, Serialize };
use std::sync::Arc;
use bcrypt::{ verify, hash, DEFAULT_COST };
use jsonwebtoken::{ encode, decode, Header, EncodingKey, DecodingKey, Validation, Algorithm };
use chrono::{ Utc, Duration as ChronoDuration };
use axum_extra::extract::cookie::{ Cookie, CookieJar };
use time::Duration;
use sqlx::Row;

use crate::AppState;

// --- DTOs (Data Transfer Objects) ---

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

// Struct Claims harus pub agar bisa diakses oleh Extractor
#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    // sub (subject) akan menyimpan email pengguna
    pub sub: String,
    // exp (expiration)
    pub exp: usize,
}

// Struct untuk Custom Axum Extractor (Middleware Otorisasi)
#[derive(Debug)]
pub struct LoggedInUser {
    pub email: String,
}

// =============================================================
// Implementasi Extractor Axum untuk Otorisasi JWT (Middleware)
// =============================================================

impl<S> FromRequestParts<S> for LoggedInUser where S: Send + Sync + 'static {
    type Rejection = Response;

    fn from_request_parts(
        parts: &mut Parts,
        _state: &S
    ) -> impl std::future::Future<Output = Result<Self, Self::Rejection>> + Send {
        // Use an async block so we return an `impl Future` as required by axum's trait
        async move {
            // 1. Dapatkan CookieJar dari request parts
            let jar = CookieJar::from_request_parts(parts, _state).await.map_err(|e|
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to get cookie jar: {}", e),
                ).into_response()
            )?;

            // 2. Cek apakah cookie JWT ada
            let token = jar.get("jwt").map(|cookie| cookie.value().to_string());
            let token = match token {
                Some(t) => t,
                // Jika `token tidak ada, kembalikan 401 Unauthorized
                None => {
                    return Err(
                        (
                            StatusCode::UNAUTHORIZED,
                            "Token tidak ditemukan di cookie.".to_string(),
                        ).into_response()
                    );
                }
            };

            // 3. Ambil JWT Secret dari environment
            let secret = std::env
                ::var("JWT_SECRET")
                .map_err(|_|
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "Konfigurasi JWT_SECRET hilang.".to_string(),
                    ).into_response()
                )?;

            let decoding_key = DecodingKey::from_secret(secret.as_bytes());
            let validation = Validation::new(Algorithm::HS256);

            // 4. Verifikasi dan Decode Token
            let token_data = match decode::<Claims>(&token, &decoding_key, &validation) {
                Ok(data) => data,
                // Jika verifikasi gagal (misal: expired, signature salah), kembalikan 401
                Err(e) => {
                    eprintln!("JWT Decode Error: {:?}", e);
                    return Err(
                        (
                            StatusCode::UNAUTHORIZED,
                            "Token JWT tidak valid atau kadaluarsa.".to_string(),
                        ).into_response()
                    );
                }
            };

            // 5. Sukses: Kembalikan data user
            Ok(LoggedInUser {
                email: token_data.claims.sub,
            })
        }
    }
}

// ======================================
// REGISTER HANDLER
// ======================================
// ======================================
// REGISTER HANDLER (VERSI FINAL DENGAN DEBUG LOG)
// ======================================
pub async fn register_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<RegisterRequest>
) -> Result<(StatusCode, Json<RegisterResponse>), (StatusCode, String)> {
    // 1. Cek apakah email sudah digunakan
    let existing: Option<i64> = sqlx
        ::query_scalar("SELECT COUNT(*) as count FROM users WHERE email = ?")
        .bind(payload.email.clone())
        .fetch_optional(&state.db).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if existing.unwrap_or(0) > 0 {
        return Err((StatusCode::BAD_REQUEST, "Email sudah terdaftar".into()));
    }

    // 2. Hash password
    let hashed = hash(&payload.password, DEFAULT_COST).map_err(|e| (
        StatusCode::INTERNAL_SERVER_ERROR,
        e.to_string(),
    ))?;

    // --- Perbaikan Binding Alamat ---
    // Konversi Option<String> dari frontend menjadi Option<String> yang cocok untuk NULL di SQLx.
    // Jika frontend mengirim Some("") (string kosong), kita jadikan None (NULL)
    let address_binding: Option<String> = payload.alamat.and_then(|addr| {
        if addr.is_empty() {
            None // Konversi string kosong ke SQL NULL
        } else {
            Some(addr)
        }
    });

    // 3. Insert ke database
    let result = sqlx
        ::query("INSERT INTO users (name, email, password, address) VALUES (?, ?, ?, ?)")
        .bind(payload.name)
        .bind(payload.email)
        .bind(hashed)
        .bind(address_binding) // Menggunakan binding yang sudah dimodifikasi
        .execute(&state.db).await;

    // Menangani error DB secara eksplisit dan logging
    if let Err(e) = result {
        eprintln!("DATABASE INSERT ERROR: {:?}", e); // <-- LOG ERROR SPESIFIK DI TERMINAL RUST
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Gagal menyimpan ke database: {}", e),
        ));
    }

    // Mengembalikan 201 Created
    Ok((
        StatusCode::CREATED,
        Json(RegisterResponse {
            message: "Registrasi berhasil! (201 Created)".into(),
        }),
    ))
}
// ======================================
// LOGIN HANDLER
// ======================================
pub async fn login_handler(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Json(payload): Json<LoginRequest>
) -> Result<impl IntoResponse, (StatusCode, String)> {
    // 1. Cek user
    let user_option = sqlx
        ::query("SELECT id, email, password FROM users WHERE email = ?")
        .bind(payload.email.clone())
        .fetch_optional(&state.db).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    // 2. Cek apakah user ditemukan
    let user = match user_option {
        Some(u) => u,
        // Pesan error konsisten untuk keamanan
        None => {
            return Err((StatusCode::UNAUTHORIZED, "Email atau password salah".into()));
        }
    };

    // 3. Verifikasi password dengan penanganan error yang robust
    let stored_password_hash: String = user.get("password");

    match verify(&payload.password, &stored_password_hash) {
        Ok(is_valid) => {
            if !is_valid {
                // Pesan error konsisten untuk keamanan
                return Err((StatusCode::UNAUTHORIZED, "Email atau password salah".into()));
            }
        }
        Err(e) => {
            eprintln!("Password verification error: {:?}", e);
            return Err((StatusCode::INTERNAL_SERVER_ERROR, "Authentication internal error".into()));
        }
    }

    // 4. Buat JWT
    let secret = std::env
        ::var("JWT_SECRET")
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "JWT_SECRET not set".into()))?;

    let expiration = Utc::now()
        .checked_add_signed(ChronoDuration::hours(1))
        .unwrap()
        .timestamp() as usize;

    let user_email: String = user.get("email");

    let claims = Claims {
        sub: user_email,
        exp: expiration,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes())
    ).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    // 5. Simpan JWT ke cookie
    let cookie = Cookie::build(("jwt", token))
        .http_only(true)
        .secure(true)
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
