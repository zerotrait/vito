use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::meta::ParseNestedMeta;
use syn::punctuated::Punctuated;
use syn::visit::{self, Visit};
use syn::{
    Expr, ExprMethodCall, FnArg, GenericArgument, Ident, ItemFn, Lit, LitInt, LitStr, Local, Pat,
    PathArguments, PathSegment, ReturnType, Token, Type,
};

#[derive(Default)]
pub struct Options {
    status: Option<u16>,
    errors: Vec<u16>,
    tag: Option<LitStr>,
    request: Option<Type>,
    response: Option<Type>,
    params: Vec<(String, Type)>,
}

impl Options {
    pub fn parse(&mut self, meta: ParseNestedMeta) -> syn::Result<()> {
        if meta.path.is_ident("status") {
            self.status = Some(status_code(&meta.value()?.parse()?)?);
        } else if meta.path.is_ident("errors") {
            let content;
            syn::parenthesized!(content in meta.input);
            for status in Punctuated::<LitInt, Token![,]>::parse_terminated(&content)? {
                self.errors.push(status_code(&status)?);
            }
        } else if meta.path.is_ident("tag") {
            self.tag = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("request") {
            self.request = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("response") {
            self.response = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("params") {
            meta.parse_nested_meta(|param| {
                let name = param.path.require_ident()?.to_string();
                self.params.push((name, param.value()?.parse()?));
                Ok(())
            })?;
        } else {
            return Err(
                meta.error("expected `status`, `errors`, `tag`, `request`, `response` or `params`")
            );
        }
        Ok(())
    }
}

fn status_code(lit: &LitInt) -> syn::Result<u16> {
    match lit.base10_parse() {
        Ok(status @ 100..=599) => Ok(status),
        _ => Err(syn::Error::new_spanned(
            lit,
            "expected an HTTP status, such as `201`",
        )),
    }
}

/// The code that registers a handler. The handler itself stays as it is.
pub fn expand(options: Options, function: &ItemFn) -> syn::Result<TokenStream> {
    let signature = &function.sig;
    if signature.generics.type_params().next().is_some() {
        return Err(syn::Error::new_spanned(
            &signature.generics,
            "#[openapi] does not support generic functions",
        ));
    }

    let returns = Returns::read(&signature.output);
    if returns.status && options.status.is_none() {
        return Err(syn::Error::new_spanned(
            &signature.output,
            "which status does this return on success? Add it: `#[openapi(status = 201)]`",
        ));
    }
    let status = options.status.unwrap_or(200);
    let body = match options.response {
        Some(ty) => Body::Json(Box::new(ty)),
        None => returns.body,
    };
    let response = match body {
        Body::None => quote!(None),
        Body::Text => quote!(Text),
        Body::Json(ty) => {
            let schema = crate::schema_fn(&ty);
            quote!(Json(#schema))
        }
    };

    let found = Reads::find(function);
    let request = match options.request.or(found.request) {
        Some(ty) => quote! {
            ::core::option::Option::Some(<#ty as ::vito::openapi::RequestSchema>::describe)
        },
        None => quote!(::core::option::Option::None),
    };
    // The first match is used, so the options go first.
    let params = options
        .params
        .iter()
        .chain(&found.params)
        .map(|(name, ty)| {
            let schema = crate::schema_fn(ty);
            quote!((#name, #schema))
        });

    let tag = match options.tag {
        Some(tag) => quote!(::core::option::Option::Some(#tag)),
        None => quote!(::core::option::Option::None),
    };
    let ident = &signature.ident;
    let name = ident.to_string();
    let description = crate::doc_comment(&function.attrs);
    let deprecated = function
        .attrs
        .iter()
        .any(|attr| attr.path().is_ident("deprecated"));
    let fallible = returns.fallible;
    let errors = options.errors;
    let cfgs = function.attrs.iter().filter(|a| a.path().is_ident("cfg"));

    Ok(quote! {
        #(#cfgs)*
        #[allow(deprecated)]
        const _: () = {
            #[allow(unused_imports)]
            use ::vito::openapi::utoipa;

            ::vito::openapi::__private::inventory::submit! {
                ::vito::openapi::__private::Endpoint {
                    handler: || ::vito::openapi::__private::type_id_of(&#ident),
                    name: #name,
                    description: #description,
                    deprecated: #deprecated,
                    tag: #tag,
                    params: &[#(#params),*],
                    request: #request,
                    status: #status,
                    response: ::vito::openapi::__private::Body::#response,
                    fallible: #fallible,
                    errors: &[#(#errors),*],
                }
            }
        };
    })
}

enum Body {
    None,
    Text,
    Json(Box<Type>),
}

/// What the return type says about the response.
struct Returns {
    /// Whether it can be a `vito::Error`.
    fallible: bool,
    /// Whether it contains a `StatusCode`.
    status: bool,
    body: Body,
}

impl Returns {
    fn read(output: &ReturnType) -> Self {
        let mut returns = Self {
            fallible: false,
            status: false,
            body: Body::None,
        };
        let ReturnType::Type(_, ty) = output else {
            return returns;
        };

        let mut ty = &**ty;
        if let Some(segment) = last_segment(ty)
            && segment.ident == "Result"
        {
            let mut args = type_args(segment);
            let Some(ok) = args.next() else {
                return returns;
            };
            // `vito::Result<T>` leaves out the error type. Other errors than vito's can
            // become any response.
            returns.fallible = args
                .next()
                .is_none_or(|err| last_segment(err).is_some_and(|s| s.ident == "Error"));
            ty = ok;
        }

        // In a tuple, the body comes last.
        if let Type::Tuple(tuple) = ty {
            returns.status = tuple.elems.iter().any(is_status_code);
            match tuple.elems.last() {
                Some(last) => ty = last,
                None => return returns,
            }
        }

        if is_status_code(ty) {
            returns.status = true;
        } else if let Type::Reference(reference) = ty {
            if reference.elem.to_token_stream().to_string() == "str" {
                returns.body = Body::Text;
            }
        } else if let Some(segment) = last_segment(ty) {
            if segment.ident == "String" {
                returns.body = Body::Text;
            } else if segment.ident == "Json"
                && let Some(inner) = type_args(segment).next()
            {
                returns.body = Body::Json(Box::new(inner.clone()));
            }
        }
        returns
    }
}

fn is_status_code(ty: &Type) -> bool {
    last_segment(ty).is_some_and(|segment| segment.ident == "StatusCode")
}

fn last_segment(ty: &Type) -> Option<&PathSegment> {
    match ty {
        Type::Path(path) => path.path.segments.last(),
        _ => None,
    }
}

fn type_args(segment: &PathSegment) -> impl Iterator<Item = &Type> {
    let args = match &segment.arguments {
        PathArguments::AngleBracketed(args) => Some(&args.args),
        _ => None,
    };
    args.into_iter().flatten().filter_map(|arg| match arg {
        GenericArgument::Type(ty) => Some(ty),
        _ => None,
    })
}

/// What a handler reads from its context, as far as the types are written down:
/// `let id: i64 = ctx.param("id")?` or `ctx.param::<i64>("id")`.
struct Reads {
    ctx: Option<Ident>,
    request: Option<Type>,
    params: Vec<(String, Type)>,
}

impl Reads {
    fn find(function: &ItemFn) -> Self {
        let ctx = match function.sig.inputs.first() {
            Some(FnArg::Typed(arg)) => match &*arg.pat {
                Pat::Ident(pat) => Some(pat.ident.clone()),
                _ => None,
            },
            _ => None,
        };
        let mut reads = Self {
            ctx,
            request: None,
            params: Vec::new(),
        };
        reads.visit_block(&function.block);
        reads
    }

    fn add(&mut self, call: &ExprMethodCall, ty: &Type) {
        let on_ctx = matches!(&*call.receiver, Expr::Path(path)
            if self.ctx.as_ref().is_some_and(|ctx| path.path.is_ident(ctx)));
        if !on_ctx || matches!(ty, Type::Infer(_)) {
            return;
        }
        if call.method == "validate" {
            self.request.get_or_insert_with(|| ty.clone());
        } else if call.method == "param"
            && let Some(Expr::Lit(arg)) = call.args.first()
            && let Lit::Str(name) = &arg.lit
        {
            self.params.push((name.value(), ty.clone()));
        }
    }
}

impl<'ast> Visit<'ast> for Reads {
    fn visit_local(&mut self, local: &'ast Local) {
        if let Pat::Type(pat) = &local.pat
            && let Some(init) = &local.init
            && let Expr::Try(value) = &*init.expr
            && let Expr::MethodCall(call) = &*value.expr
        {
            self.add(call, &pat.ty);
        }
        visit::visit_local(self, local);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if let Some(turbofish) = &call.turbofish
            && let Some(GenericArgument::Type(ty)) = turbofish.args.first()
        {
            self.add(call, ty);
        }
        visit::visit_expr_method_call(self, call);
    }

    /// Looks inside macros that take expressions, such as `format!`.
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if let Ok(args) = mac.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            for arg in &args {
                self.visit_expr(arg);
            }
        }
    }
}
