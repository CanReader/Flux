use crate::error::FluxError;
use crate::extract::{FromRequest, PathParams};
use serde::de::DeserializeOwned;

/// Extract a JSON body from the request.
///
/// ```ignore
/// async fn create_user(Json(body): Json<CreateUser>) -> Json<User> { ... }
/// ```
pub struct Json<T>(pub T);

impl<T: DeserializeOwned + Send> FromRequest for Json<T> {
    type Rejection = FluxError;

    async fn from_request(
        parts: &http::request::Parts,
        body: &mut Option<bytes::Bytes>,
        _params: &PathParams,
    ) -> Result<Self, Self::Rejection> {
        let content_type = parts
            .headers
            .get(http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");

        if !content_type.contains("application/json") {
            return Err(FluxError::bad_request(
                "Expected Content-Type: application/json",
            ));
        }

        let bytes = body
            .take()
            .ok_or_else(|| FluxError::bad_request("Request body already consumed"))?;

        serde_json::from_slice(&bytes)
            .map(Json)
            .map_err(|e| FluxError::bad_request(format!("Invalid JSON: {e}")))
    }
}
