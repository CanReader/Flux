use flux::{
    CorsLayer, IntoResponse, Json, LoggerLayer, Path, Query, Router, Server, State, StatusCode,
    TimeoutLayer,
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;

// ── Application state ────────────────────────────────────────────────

#[derive(Clone)]
struct AppState {
    db: Arc<Mutex<Vec<User>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct User {
    id: u64,
    name: String,
    email: String,
}

#[derive(Deserialize)]
struct CreateUser {
    name: String,
    email: String,
}

#[derive(Deserialize)]
struct Pagination {
    #[serde(default = "default_page")]
    page: u32,
    #[serde(default = "default_per_page")]
    per_page: u32,
}

fn default_page() -> u32 { 1 }
fn default_per_page() -> u32 { 10 }

// ── Handlers ─────────────────────────────────────────────────────────

async fn index() -> &'static str {
    "Flux Framework v0.1.0"
}

async fn health() -> (StatusCode, &'static str) {
    (StatusCode::OK, "OK")
}

async fn list_users(
    State(state): State<AppState>,
    Query(pagination): Query<Pagination>,
) -> impl IntoResponse {
    let db = state.db.lock().unwrap();
    let start = ((pagination.page - 1) * pagination.per_page) as usize;
    let users: Vec<_> = db.iter().skip(start).take(pagination.per_page as usize).cloned().collect();
    Json(serde_json::json!({
        "users": users,
        "page": pagination.page,
        "per_page": pagination.per_page,
        "total": db.len(),
    }))
}

async fn get_user(State(state): State<AppState>, Path(id): Path<u64>) -> impl IntoResponse {
    let db = state.db.lock().unwrap();
    match db.iter().find(|u| u.id == id) {
        Some(user) => (StatusCode::OK, Json(serde_json::json!(user))).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "User not found"})),
        )
            .into_response(),
    }
}

async fn create_user(
    State(state): State<AppState>,
    Json(input): Json<CreateUser>,
) -> impl IntoResponse {
    let mut db = state.db.lock().unwrap();
    let user = User {
        id: db.len() as u64 + 1,
        name: input.name,
        email: input.email,
    };
    db.push(user.clone());
    (StatusCode::CREATED, Json(serde_json::json!(user)))
}

async fn delete_user(State(state): State<AppState>, Path(id): Path<u64>) -> impl IntoResponse {
    let mut db = state.db.lock().unwrap();
    let len_before = db.len();
    db.retain(|u| u.id != id);
    if db.len() < len_before {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::NOT_FOUND
    }
}

// ── Main ─────────────────────────────────────────────────────────────

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter("info")
        .compact()
        .init();

    let state = AppState {
        db: Arc::new(Mutex::new(vec![
            User { id: 1, name: "Alice".into(), email: "alice@flux.dev".into() },
            User { id: 2, name: "Bob".into(),   email: "bob@flux.dev".into() },
        ])),
    };

    let api = Router::new()
        .get("/users", list_users)
        .get("/users/:id", get_user)
        .post("/users", create_user)
        .delete("/users/:id", delete_user);

    let app = Router::new()
        .get("/", index)
        .get("/health", health)
        .nest("/api", api)
        .with_state(state);

    // Tower middleware stack: Logger -> CORS -> Timeout -> FluxService
    let layers = tower::ServiceBuilder::new()
        .layer(LoggerLayer::new())
        .layer(CorsLayer::permissive())
        .layer(TimeoutLayer::new(Duration::from_secs(30)));

    Server::bind("0.0.0.0:3000")
        .serve_with_layer(app, layers)
        .await
}
