//! The HTTP headers of the Inertia protocol.

use http::HeaderName;

/// Marks a request made by the Inertia client, and a response that is a page object.
pub const X_INERTIA: HeaderName = HeaderName::from_static("x-inertia");
/// The asset version the client was loaded with.
pub const X_INERTIA_VERSION: HeaderName = HeaderName::from_static("x-inertia-version");
/// Where the client should go with a full page load, sent with a `409`.
pub const X_INERTIA_LOCATION: HeaderName = HeaderName::from_static("x-inertia-location");
/// The component a partial reload is for.
pub const X_INERTIA_PARTIAL_COMPONENT: HeaderName =
    HeaderName::from_static("x-inertia-partial-component");
/// The props a partial reload wants, separated by commas.
pub const X_INERTIA_PARTIAL_DATA: HeaderName = HeaderName::from_static("x-inertia-partial-data");
/// The props a partial reload does not want, separated by commas.
pub const X_INERTIA_PARTIAL_EXCEPT: HeaderName =
    HeaderName::from_static("x-inertia-partial-except");
