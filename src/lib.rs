pub mod error;
pub mod extract;
pub mod handler;
pub mod middleware;
pub mod response;
pub mod router;
pub mod server;

// ── Re-exports for ergonomic API ─────────────────────────────────────

pub use error::FluxError;
pub use extract::{Json, Path, PathParams, Query, State};
pub use http::StatusCode;
pub use response::IntoResponse;
pub use router::Router;
pub use server::Server;

pub use middleware::{CorsLayer, LoggerLayer, TimeoutLayer};
