use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Expr};

use crate::request::{self, Source};
use crate::validate;

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream> {
    let fields = crate::named_fields(input, "RequestSchema")?;
    if !input.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &input.generics,
            "#[derive(RequestSchema)] does not support generic structs",
        ));
    }
    let ident = &input.ident;
    let name = ident.to_string();

    let mut described = Vec::new();
    for field in &fields {
        let field_ident = field.ident.as_ref().expect("named field");
        let options = request::parse_options(field, field_ident)?;
        let rules = validate::parse_rules(field)?;

        let optional = request::option_inner(&field.ty);
        let required = optional.is_none() && options.default.is_none();
        let key = options.key;
        let description = crate::doc_comment(&field.attrs);
        let default = match &options.default {
            Some(default) => {
                let text = request::literal_text(default)?;
                quote!(::core::option::Option::Some(#text))
            }
            None => quote!(::core::option::Option::None),
        };
        let min = bound(rules.min);
        let max = bound(rules.max);

        // Only the body can contain `null`.
        let (location, ty) = match options.source {
            Source::Query => (quote!(Query), optional.unwrap_or(&field.ty)),
            Source::Header => (quote!(Header), optional.unwrap_or(&field.ty)),
            Source::Body => (quote!(Body), &field.ty),
        };
        let schema = crate::schema_fn(ty);

        described.push(quote! {
            ::vito::openapi::__private::Field {
                location: ::vito::openapi::__private::Location::#location,
                name: #key,
                description: #description,
                required: #required,
                default: #default,
                min: #min,
                max: #max,
                schema: #schema,
            }
        });
    }

    Ok(quote! {
        const _: () = {
            use ::vito::openapi::utoipa;

            impl ::vito::openapi::RequestSchema for #ident {
                fn describe(
                    components: &mut ::vito::openapi::__private::Components,
                ) -> ::vito::openapi::__private::RequestParts {
                    ::vito::openapi::__private::RequestParts::new(
                        #name,
                        &[#(#described),*],
                        components,
                    )
                }
            }
        };
    })
}

fn bound(bound: Option<Expr>) -> TokenStream {
    match bound {
        Some(bound) => quote!(::core::option::Option::Some((#bound) as f64)),
        None => quote!(::core::option::Option::None),
    }
}
