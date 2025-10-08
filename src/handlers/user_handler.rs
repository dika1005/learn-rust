use axum::{extract::{State}, Json};
use serde::{Serialize, Deserialize};
use sqlx::FromRow;
use std::sync::Arc;

use crate::AppState;

#[derive(Debug, Serialize, Deserialize, FromRow)]
pub struct User {
    pub id: i32,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateUserPayload {
    pub name: String,
}

pub async fn get_users(State(state): State<Arc<AppState>>) -> Json<Vec<User>> {
    let result = sqlx::query_as::<_, User>("SELECT id, name FROM users")
        .fetch_all(&state.db)
        .await
        .unwrap();

    Json(result)
}

pub async fn create_user(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateUserPayload>,
) -> Json<User> {
    // 1. Lakukan operasi INSERT
    let insert_result = sqlx::query("INSERT INTO users (name) VALUES (?)")
        .bind(&payload.name)
        .execute(&state.db)
        .await
        .unwrap();

    // 2. Ambil ID terakhir yang dimasukkan (last_insert_id)
    let new_user_id = insert_result.last_insert_id() as i32;

    // 3. Lakukan operasi SELECT untuk mengambil user yang baru dibuat
    let new_user = sqlx::query_as::<_, User>("SELECT id, name FROM users WHERE id = ?")
        .bind(new_user_id)
        .fetch_one(&state.db)
        .await
        .unwrap();

    // Kembalikan data user yang sudah lengkap, termasuk ID-nya
    Json(new_user)
}