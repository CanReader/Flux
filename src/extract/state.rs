use crate::error::FluxError;
use crate::extract::{FromRequest, PathParams};

/// Extract shared application state.
///
/// ```ignore
/// #[derive(Clone)]
/// struct AppState { db: DbPool }
///
/// async fn handler(State(state): State<AppState>) -> String {
///     format!("Connected to DB")
/// }
/// ```
pub struct State<T>(pub T);

impl<T> FromRequest for State<T>
where
    T: Clone + Send + Sync + 'static,
{
    type Rejection = FluxError;

    async fn from_request(
        parts: &http::request::Parts,
        _body: &mut Option<bytes::Bytes>,
        _params: &PathParams,
    ) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<T>()
            .cloned()
            .map(State)
            .ok_or_else(|| {
                FluxError::internal(format!(
                    "Missing state of type `{}`. Did you call Router::with_state()?",
                    std::any::type_name::<T>()
                ))
            })
    }
}
