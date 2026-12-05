use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Expr};

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream> {
    let fields = crate::named_fields(input, "Validate")?;
    let ident = &input.ident;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();

    let mut checks = Vec::new();
    for field in &fields {
        let field_ident = field.ident.as_ref().expect("named field");
        let field_name = field_ident.to_string();

        let rules = parse_rules(field)?;
        for (check, bound) in [
            (quote!(check_min), rules.min),
            (quote!(check_max), rules.max),
        ] {
            if let Some(bound) = bound {
                checks.push(quote! {
                    ::vito::__private::#check(&self.#field_ident, (#bound) as f64, #field_name, &mut errors);
                });
            }
        }
    }

    Ok(quote! {
        impl #impl_generics ::vito::Validate for #ident #type_generics #where_clause {
            fn validate(&self) -> ::core::result::Result<(), ::vito::ValidationErrors> {
                let mut errors = ::vito::ValidationErrors::new();
                #(#checks)*
                errors.into_result()
            }
        }
    })
}

#[derive(Default)]
pub struct Rules {
    pub min: Option<Expr>,
    pub max: Option<Expr>,
}

pub fn parse_rules(field: &syn::Field) -> syn::Result<Rules> {
    let mut rules = Rules::default();
    for attr in field.attrs.iter().filter(|a| a.path().is_ident("validate")) {
        attr.parse_nested_meta(|meta| {
            let rule = if meta.path.is_ident("min") {
                &mut rules.min
            } else if meta.path.is_ident("max") {
                &mut rules.max
            } else {
                return Err(meta.error("expected `min` or `max`"));
            };
            *rule = Some(meta.value()?.parse()?);
            Ok(())
        })?;
    }
    Ok(rules)
}
