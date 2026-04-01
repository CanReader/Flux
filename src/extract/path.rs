use crate::error::FluxError;
use crate::extract::{FromRequest, PathParams};
use std::str::FromStr;

/// Extract a single path parameter.
///
/// ```ignore
/// // Route: "/users/:id"
/// async fn get_user(Path(id): Path<u64>) -> String {
///     format!("User {id}")
/// }
/// ```
pub struct Path<T>(pub T);

impl<T> FromRequest for Path<T>
where
    T: PathExtract + Send,
{
    type Rejection = FluxError;

    async fn from_request(
        _parts: &http::request::Parts,
        _body: &mut Option<bytes::Bytes>,
        params: &PathParams,
    ) -> Result<Self, Self::Rejection> {
        T::extract(params).map(Path)
    }
}

/// Trait for types that can be extracted from path parameters.
pub trait PathExtract: Sized {
    fn extract(params: &PathParams) -> Result<Self, FluxError>;
}

/// Single-value extraction: uses the first path parameter.
impl<T: FromStr> PathExtract for T
where
    T::Err: std::fmt::Display,
{
    fn extract(params: &PathParams) -> Result<Self, FluxError> {
        let (key, value) = params.0.iter().next().ok_or_else(|| {
            FluxError::bad_request("No path parameters found")
        })?;

        value.parse::<T>().map_err(|e| {
            FluxError::bad_request(format!("Invalid path parameter '{key}': {e}"))
        })
    }
}
