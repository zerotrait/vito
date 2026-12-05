//! Validation errors carried across the redirect after a failed form submission, in
//! a cookie that the next page reads once.

use http::HeaderMap;
use http::header::COOKIE;
use serde_json::{Map, Value};

const NAME: &str = "vito_errors";

/// The field errors of a `422` body such as
/// `{"errors": {"title": ["must be at least 3 characters"]}}`, as Inertia expects
/// them: the first message of each field.
pub fn errors_from_body(body: &[u8]) -> Option<Value> {
    let body: Value = serde_json::from_slice(body).ok()?;
    let errors = body.get("errors")?.as_object()?;
    let first = |messages: &Value| match messages {
        Value::Array(messages) => messages.first().cloned(),
        Value::String(_) => Some(messages.clone()),
        _ => None,
    };
    let errors: Map<String, Value> = errors
        .iter()
        .filter_map(|(field, messages)| Some((field.clone(), first(messages)?)))
        .collect();
    Some(Value::Object(errors))
}

/// A `Set-Cookie` value that stores the errors until the next page.
pub fn flash_cookie(errors: &Value) -> String {
    let value: String = form_urlencoded::byte_serialize(errors.to_string().as_bytes()).collect();
    format!("{NAME}={value}; Path=/; HttpOnly; SameSite=Lax")
}

/// A `Set-Cookie` value that removes the errors once a page has shown them.
pub fn clear_cookie() -> String {
    format!("{NAME}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0")
}

/// The errors stored by [`flash_cookie`], if the request has them.
pub fn read_cookie(headers: &HeaderMap) -> Option<Value> {
    let raw = headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| pair.trim().strip_prefix(NAME)?.strip_prefix('='))?;
    // The value is form-encoded, so it has no `=` or `&` of its own.
    let (json, _) = form_urlencoded::parse(raw.as_bytes()).next()?;
    serde_json::from_str::<Value>(&json)
        .ok()
        .filter(Value::is_object)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn keeps_the_first_message_of_each_field() {
        let body =
            br#"{"message":"The request is invalid.","errors":{"title":["too short","bad"]}}"#;
        assert_eq!(
            errors_from_body(body),
            Some(json!({ "title": "too short" }))
        );
        assert_eq!(errors_from_body(br#"{"message":"Not found."}"#), None);
    }

    #[test]
    fn round_trips_through_a_cookie() {
        let errors = json!({ "title": "must be at least 3 characters; or \"more\"" });
        let set_cookie = flash_cookie(&errors);
        let value = set_cookie.split(';').next().unwrap();

        let mut headers = HeaderMap::new();
        headers.insert(COOKIE, format!("theme=dark; {value}").parse().unwrap());
        assert_eq!(read_cookie(&headers), Some(errors));

        headers.insert(COOKIE, "vito_errors_other=1".parse().unwrap());
        assert_eq!(read_cookie(&headers), None);
    }
}
