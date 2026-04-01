pub mod json;
pub mod path;
pub mod query;
pub mod state;

pub use json::Json;
pub use path::Path;
pub use query::Query;
pub use state::State;

use crate::error::FluxError;
use std::collections::HashMap;
use std::future::Future;

/// Path parameters extracted from the URL.
#[derive(Debug, Clone, Default)]
pub struct PathParams(pub HashMap<String, String>);

/// Trait for extracting data from an incoming request.
///
/// Implementors can pull typed data from the request parts (headers, path, query)
/// or from the body (JSON).
pub trait FromRequest: Sized + Send {
    type Rejection: Into<FluxError> + Send;

    fn from_request(
        parts: &http::request::Parts,
        body: &mut Option<bytes::Bytes>,
        params: &PathParams,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send;
}
