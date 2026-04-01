use crate::error::FluxError;
use crate::extract::{FromRequest, PathParams};
use serde::de::DeserializeOwned;

/// Extract typed query parameters from the URL.
///
/// ```ignore
/// #[derive(Deserialize)]
/// struct Pagination { page: u32, per_page: u32 }
///
/// async fn list_users(Query(pagination): Query<Pagination>) -> String {
///     format!("Page {} with {} items", pagination.page, pagination.per_page)
/// }
/// ```
pub struct Query<T>(pub T);

impl<T: DeserializeOwned + Send> FromRequest for Query<T> {
    type Rejection = FluxError;

    async fn from_request(
        parts: &http::request::Parts,
        _body: &mut Option<bytes::Bytes>,
        _params: &PathParams,
    ) -> Result<Self, Self::Rejection> {
        let query_str = parts.uri.query().unwrap_or("");
        serde_urlencoded::from_str(query_str)
            .map(Query)
            .map_err(|e| FluxError::bad_request(format!("Invalid query parameters: {e}")))
    }
}
