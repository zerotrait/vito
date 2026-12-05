use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{DeriveInput, Ident, Lit, LitStr, Type};

pub enum Source {
    Query,
    Header,
    Body,
}

pub struct FieldOptions {
    pub source: Source,
    /// The name in the request.
    pub key: String,
    pub default: Option<Lit>,
}

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream> {
    let fields = crate::named_fields(input, "Request")?;
    let ident = &input.ident;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();

    let mut reads = Vec::new();
    let mut names = Vec::new();
    for field in &fields {
        let field_ident = field.ident.as_ref().expect("named field");
        let options = parse_options(field, field_ident)?;
        let field_name = field_ident.to_string();

        let key = options.key;
        let lookup = match options.source {
            Source::Query => quote!(::vito::__private::query(ctx, #key)),
            Source::Header => quote!(::vito::__private::header(ctx, #key)),
            Source::Body => quote!(::vito::__private::body(ctx, #key)),
        };
        let raw = match options.default {
            Some(default) => {
                let text = literal_text(&default)?;
                let default = match (&options.source, &default) {
                    (Source::Body, Lit::Str(_)) => quote!(::vito::__private::Value::from(#text)),
                    (Source::Body, _) => quote!(::vito::__private::json_literal(#text)),
                    _ => quote!(#text.to_owned()),
                };
                quote!(#lookup.or_else(|| ::core::option::Option::Some(#default)))
            }
            None => lookup,
        };
        let (required, optional) = match options.source {
            Source::Query | Source::Header => (quote!(required), quote!(optional)),
            Source::Body => (quote!(required_json), quote!(optional_json)),
        };
        let parse = match option_inner(&field.ty) {
            Some(inner) => {
                quote!(::vito::__private::#optional::<#inner>(#raw, #field_name, &mut errors))
            }
            None => {
                let ty = &field.ty;
                quote!(::vito::__private::#required::<#ty>(#raw, #field_name, &mut errors))
            }
        };

        let var = format_ident!("__{}", field_ident);
        reads.push(quote!(let #var = #parse;));
        names.push((field_ident.clone(), var));
    }

    let vars = names.iter().map(|(_, var)| var);
    let somes = names
        .iter()
        .map(|(_, var)| quote!(::core::option::Option::Some(#var)));
    let assigns = names.iter().map(|(field, var)| quote!(#field: #var));

    Ok(quote! {
        impl #impl_generics ::vito::Request for #ident #type_generics #where_clause {
            fn from_context(
                ctx: &::vito::Context,
            ) -> ::core::result::Result<Self, ::vito::ValidationErrors> {
                let mut errors = ::vito::ValidationErrors::new();
                #(#reads)*
                match (#(#vars,)*) {
                    (#(#somes,)*) => ::core::result::Result::Ok(Self { #(#assigns,)* }),
                    _ => ::core::result::Result::Err(errors),
                }
            }
        }
    })
}

pub fn parse_options(field: &syn::Field, field_ident: &Ident) -> syn::Result<FieldOptions> {
    let mut source = None;
    let mut name = None;
    let mut default = None;

    for attr in field.attrs.iter().filter(|a| a.path().is_ident("request")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("from") {
                let ident: Ident = meta.value()?.parse()?;
                source = Some(match ident.to_string().as_str() {
                    "Query" => Source::Query,
                    "Header" => Source::Header,
                    "Body" => Source::Body,
                    _ => {
                        return Err(syn::Error::new_spanned(
                            ident,
                            "expected `Query`, `Header` or `Body`",
                        ));
                    }
                });
            } else if meta.path.is_ident("name") {
                let lit: LitStr = meta.value()?.parse()?;
                name = Some(lit.value());
            } else if meta.path.is_ident("default") {
                default = Some(meta.value()?.parse()?);
            } else {
                return Err(meta.error("expected `from`, `name` or `default`"));
            }
            Ok(())
        })?;
    }

    let source = source.ok_or_else(|| {
        syn::Error::new_spanned(
            field_ident,
            "missing `#[request(from = ...)]`: where should this field come from? (`Query`, `Header` or `Body`)",
        )
    })?;
    let key = name.unwrap_or_else(|| match source {
        Source::Query | Source::Body => field_ident.to_string(),
        Source::Header => field_ident.to_string().replace('_', "-"),
    });
    Ok(FieldOptions {
        source,
        key,
        default,
    })
}

/// The text a default literal stands for, parsed at runtime like a request value.
pub fn literal_text(lit: &Lit) -> syn::Result<String> {
    match lit {
        Lit::Str(s) => Ok(s.value()),
        Lit::Int(i) => Ok(i.base10_digits().to_owned()),
        Lit::Float(f) => Ok(f.base10_digits().to_owned()),
        Lit::Bool(b) => Ok(b.value.to_string()),
        _ => Err(syn::Error::new_spanned(
            lit,
            "expected a string, number or bool",
        )),
    }
}

/// `T` if the type is written as `Option<T>`.
pub fn option_inner(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else { return None };
    let segment = path.path.segments.last()?;
    if segment.ident != "Option" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    match args.args.first()? {
        syn::GenericArgument::Type(inner) => Some(inner),
        _ => None,
    }
}
