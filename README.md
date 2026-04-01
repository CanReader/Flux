<p align="center">
  <h1 align="center">Flux</h1>
  <p align="center">
    A fast, type-safe HTTP framework for Rust — built from scratch on
    <a href="https://github.com/hyperium/hyper">hyper</a>,
    <a href="https://github.com/tokio-rs/tokio">tokio</a>, and
    <a href="https://github.com/tower-rs/tower">tower</a>.
  </p>
</p>

<p align="center">
  <a href="#features">Features</a> &bull;
  <a href="#quick-start">Quick Start</a> &bull;
  <a href="#routing">Routing</a> &bull;
  <a href="#extractors">Extractors</a> &bull;
  <a href="#middleware">Middleware</a> &bull;
  <a href="#architecture">Architecture</a>
</p>

---

## Why Flux?

Flux is a **from-scratch** HTTP framework that gives you full control over every layer of the stack — no magic, no hidden abstractions. It composes hyper's raw performance with tower's middleware ecosystem and wraps it in an ergonomic, type-safe API inspired by modern Rust frameworks.

```rust
use flux::{Router, Server, Json, StatusCode};
use serde::Serialize;

#[derive(Serialize)]
struct Message { text: String }

async fn hello() -> Json<Message> {
    Json(Message { text: "Hello from Flux!".into() })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    Server::bind("0.0.0.0:3000")
        .serve(Router::new().get("/", hello))
        .await
}
```

## Features

| Feature | Description |
|---|---|
| **Type-safe extractors** | `Json<T>`, `Path<T>`, `Query<T>`, `State<T>` — pull typed data from requests with zero boilerplate |
| **Flexible responses** | Return `&str`, `String`, `StatusCode`, `Json<T>`, tuples, or `Result<T, E>` — anything that implements `IntoResponse` |
| **Tower middleware** | First-class tower `Layer`/`Service` integration — Logger, CORS, and Timeout included out of the box |
| **Path parameters** | Named params (`:id`) and wildcards (`*path`) with automatic type coercion |
| **Sub-routers** | `nest("/prefix", sub_router)` for modular route organization |
| **Shared state** | Inject application state once, extract it in any handler via `State<T>` |
| **Method routing** | `get`, `post`, `put`, `patch`, `delete` — with automatic `405 Method Not Allowed` |
| **Structured errors** | All errors serialize to consistent JSON: `{ "error": { "status": 404, "message": "..." } }` |
| **Graceful shutdown** | Built-in `Ctrl+C` signal handling with `serve_with_shutdown()` |
| **HTTP/1.1 & HTTP/2** | Automatic protocol negotiation via `hyper-util` |

## Quick Start

Add Flux to your `Cargo.toml`:

```toml
[dependencies]
flux = { path = "." }
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

Run the included example:

```bash
cargo run --example hello
```

```
  2026-04-01T12:00:00.000Z  INFO flux: Flux listening on http://0.0.0.0:3000
```

Test it:

```bash
# Root
curl http://localhost:3000/

# List users with pagination
curl "http://localhost:3000/api/users?page=1&per_page=5"

# Get user by ID
curl http://localhost:3000/api/users/1

# Create user
curl -X POST http://localhost:3000/api/users \
  -H "Content-Type: application/json" \
  -d '{"name": "Charlie", "email": "charlie@flux.dev"}'

# Delete user
curl -X DELETE http://localhost:3000/api/users/1
```

## Routing

### Basic routes

```rust
let app = Router::new()
    .get("/", index)
    .post("/users", create_user)
    .put("/users/:id", update_user)
    .patch("/users/:id", patch_user)
    .delete("/users/:id", delete_user);
```

### Path parameters

Use `:name` to capture dynamic segments:

```rust
// Route: GET /users/:id
async fn get_user(Path(id): Path<u64>) -> String {
    format!("User #{id}")
}
```

### Wildcard routes

Use `*name` to capture the remaining path:

```rust
// Route: GET /files/*path
// /files/docs/readme.md -> path = "docs/readme.md"
```

### Sub-routers

Organize routes into modules with `nest`:

```rust
let api_v1 = Router::new()
    .get("/users", list_users)
    .post("/users", create_user);

let api_v2 = Router::new()
    .get("/users", list_users_v2);

let app = Router::new()
    .get("/health", health)
    .nest("/api/v1", api_v1)
    .nest("/api/v2", api_v2);
```

### Shared state

Inject application-wide state accessible from any handler:

```rust
#[derive(Clone)]
struct AppState {
    db: Arc<Mutex<Vec<User>>>,
}

let app = Router::new()
    .get("/users", list_users)
    .with_state(AppState { db: /* ... */ });

async fn list_users(State(state): State<AppState>) -> impl IntoResponse {
    let db = state.db.lock().unwrap();
    Json(serde_json::json!({ "count": db.len() }))
}
```

## Extractors

Extractors pull typed data from requests. They implement the `FromRequest` trait and are used as handler function parameters.

| Extractor | Source | Example |
|---|---|---|
| `Json<T>` | Request body | `Json(body): Json<CreateUser>` |
| `Path<T>` | URL path segments | `Path(id): Path<u64>` |
| `Query<T>` | URL query string | `Query(params): Query<Pagination>` |
| `State<T>` | Shared app state | `State(state): State<AppState>` |

Handlers support **up to 5 extractors**:

```rust
async fn complex_handler(
    State(state): State<AppState>,
    Path(id): Path<u64>,
    Query(opts): Query<Options>,
    Json(body): Json<UpdateRequest>,
) -> impl IntoResponse {
    // All four extracted and type-checked at compile time
    StatusCode::OK
}
```

### Custom extractors

Implement `FromRequest` to create your own:

```rust
use flux::extract::FromRequest;

struct BearerToken(String);

impl FromRequest for BearerToken {
    type Rejection = FluxError;

    async fn from_request(
        parts: &http::request::Parts,
        _body: &mut Option<bytes::Bytes>,
        _params: &PathParams,
    ) -> Result<Self, Self::Rejection> {
        parts.headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(|t| BearerToken(t.to_string()))
            .ok_or_else(|| FluxError::new(StatusCode::UNAUTHORIZED, "Missing bearer token"))
    }
}
```

## Middleware

Flux uses tower's `Layer`/`Service` traits for middleware. Three are included:

### Logger

Logs every request with method, path, status code, and latency:

```rust
use flux::LoggerLayer;

// Output: INFO GET /api/users -> 200 OK (1.24ms)
```

### CORS

Handles preflight `OPTIONS` requests and injects CORS headers:

```rust
use flux::CorsLayer;
use flux::middleware::Cors;

// Allow everything
CorsLayer::permissive()

// Restrict origin
CorsLayer::new(Cors::permissive().origin("https://myapp.com"))
```

### Timeout

Enforces a maximum request duration. Returns `408 Request Timeout` if exceeded:

```rust
use flux::TimeoutLayer;
use std::time::Duration;

TimeoutLayer::new(Duration::from_secs(30))
```

### Composing middleware

Stack middleware using `tower::ServiceBuilder` — layers execute **top to bottom** on the request path:

```rust
use tower::ServiceBuilder;

let layers = ServiceBuilder::new()
    .layer(LoggerLayer::new())           // 1. Log request
    .layer(CorsLayer::permissive())      // 2. Handle CORS
    .layer(TimeoutLayer::new(            // 3. Enforce timeout
        Duration::from_secs(30),
    ));

Server::bind("0.0.0.0:3000")
    .serve_with_layer(app, layers)
    .await?;
```

## Response types

Any type implementing `IntoResponse` can be returned from a handler:

```rust
// Plain text
async fn text() -> &'static str { "hello" }

// Status code only
async fn no_content() -> StatusCode { StatusCode::NO_CONTENT }

// JSON
async fn json() -> Json<User> { Json(user) }

// Status + body
async fn created() -> (StatusCode, Json<User>) {
    (StatusCode::CREATED, Json(user))
}

// Status + headers + body
async fn with_headers() -> (StatusCode, Vec<(&str, &str)>, String) {
    (StatusCode::OK, vec![("x-request-id", "abc123")], "done".into())
}

// Result (Ok -> success response, Err -> error response)
async fn fallible() -> Result<Json<User>, FluxError> {
    Ok(Json(user))
}
```

## Architecture

```
                    Request
                       |
               +-------v-------+
               |  Tower Stack  |    LoggerLayer -> CorsLayer -> TimeoutLayer
               +-------+-------+
                       |
               +-------v-------+
               |  FluxService  |    tower::Service -> hyper bridge
               +-------+-------+
                       |
               +-------v-------+
               |    Router     |    Pattern matching, param extraction
               +-------+-------+
                       |
               +-------v-------+
               |    Handler    |    Type-erased async fn with extractors
               +-------+-------+
                       |
                    Response
```

### Project structure

```
src/
  lib.rs              Public API re-exports
  error.rs            FluxError -> structured JSON error responses
  response.rs         IntoResponse trait and implementations
  handler.rs          Handler trait with macro-generated impls (0-5 arity)
  router.rs           Pattern-matching router with :param and *wildcard
  server.rs           Server builder, hyper/tower bridge, graceful shutdown
  extract/
    mod.rs            FromRequest trait
    json.rs           Json<T> extractor
    path.rs           Path<T> extractor
    query.rs          Query<T> extractor
    state.rs          State<T> extractor
  middleware/
    mod.rs
    logger.rs         Request logging with tracing
    cors.rs           CORS with preflight handling
    timeout.rs        Request timeout enforcement
```

## Stack

| Crate | Role |
|---|---|
| [hyper 1.x](https://github.com/hyperium/hyper) | HTTP protocol implementation |
| [hyper-util](https://github.com/hyperium/hyper-util) | Server utilities, connection handling |
| [tokio](https://github.com/tokio-rs/tokio) | Async runtime |
| [tower](https://github.com/tower-rs/tower) | Middleware framework (`Layer` / `Service`) |
| [serde](https://github.com/serde-rs/serde) | Serialization for JSON, query strings |
| [tracing](https://github.com/tokio-rs/tracing) | Structured logging |

## License

MIT
