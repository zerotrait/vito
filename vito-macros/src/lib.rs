//! Macros for vito. Use them through the `vito` crate, not directly.

mod openapi;
mod request;
mod request_schema;
mod validate;

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

/// Implements `vito::Request`. See its documentation for the field options.
#[proc_macro_derive(Request, attributes(request))]
pub fn derive_request(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    request::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Implements `vito::Validate`. See its documentation for the rules.
#[proc_macro_derive(Validate, attributes(validate))]
pub fn derive_validate(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    validate::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Implements `vito::RequestSchema`. See its documentation.
#[proc_macro_derive(RequestSchema, attributes(request, validate))]
pub fn derive_request_schema(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    request_schema::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Adds a handler to the API docs. Needs the `openapi` feature of `vito`.
///
/// ```ignore
/// /// Creates a todo.
/// #[openapi(status = 201)]
/// async fn create(ctx: Context) -> Result<(StatusCode, Json<Todo>)> {
///     let data: CreateTodo = ctx.validate()?;
///     // ...
/// }
/// ```
///
/// The method and path come from the router, and the rest from the function:
/// - the doc comment: the first paragraph is the summary, the rest the description
/// - `let data: T = ctx.validate()?`: the request, where `T` derives `RequestSchema`
/// - `let id: T = ctx.param("id")?`: the type of a path parameter
/// - the return type: `Json<T>`, where `T` derives `utoipa::ToSchema`, or text
///
/// Options, for what the function does not show:
/// - `status = 201`: the status on success. Defaults to `200`, and is required if the
///   return type contains a `StatusCode`.
/// - `errors(409)`: more error statuses. `400`, `404` and `422` are added if they can
///   follow from the request.
/// - `tag = "Todos"`: the group the endpoint is listed in.
/// - `request = T`, `params(id = T)`, `response = T`: replace what was found. `response`
///   is the type of the JSON body.
#[proc_macro_attribute]
pub fn openapi(args: TokenStream, item: TokenStream) -> TokenStream {
    let mut options = openapi::Options::default();
    let parser = syn::meta::parser(|meta| options.parse(meta));
    parse_macro_input!(args with parser);

    let function = parse_macro_input!(item as syn::ItemFn);
    let endpoint =
        openapi::expand(options, &function).unwrap_or_else(syn::Error::into_compile_error);
    quote::quote!(#function #endpoint).into()
}

/// The doc comment, with the space after each `///` removed.
fn doc_comment(attrs: &[syn::Attribute]) -> String {
    let mut lines = Vec::new();
    for attr in attrs.iter().filter(|a| a.path().is_ident("doc")) {
        if let syn::Meta::NameValue(meta) = &attr.meta
            && let syn::Expr::Lit(expr) = &meta.value
            && let syn::Lit::Str(text) = &expr.lit
        {
            let text = text.value();
            lines.extend(
                text.lines()
                    .map(|line| line.strip_prefix(' ').unwrap_or(line).trim_end().to_owned()),
            );
            if text.is_empty() {
                lines.push(String::new());
            }
        }
    }
    lines.join("\n").trim().to_owned()
}

/// An expression for the function that writes the schema of a type.
///
/// utoipa's derive decides whether to refer to a type by name or to write it out, so
/// this lets it do so for a wrapper. Needs `utoipa` in scope.
fn schema_fn(ty: &syn::Type) -> proc_macro2::TokenStream {
    quote::quote!({
        #[derive(utoipa::ToSchema)]
        #[allow(dead_code)]
        struct __VitoSchema(#ty);
        ::vito::openapi::__private::schema::<__VitoSchema>
    })
}

/// The named fields of a struct, or an error pointing at what was given instead.
fn named_fields(input: &DeriveInput, derive: &str) -> syn::Result<Vec<syn::Field>> {
    match &input.data {
        syn::Data::Struct(syn::DataStruct {
            fields: syn::Fields::Named(fields),
            ..
        }) => Ok(fields.named.iter().cloned().collect()),
        _ => Err(syn::Error::new_spanned(
            &input.ident,
            format!("#[derive({derive})] only supports structs with named fields"),
        )),
    }
}
