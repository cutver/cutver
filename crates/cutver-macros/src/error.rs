use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, LitInt, LitStr, Result, Variant};

use crate::attrs::{require_non_empty, variant_pattern};

const USAGE: &str = "#[cutver(code = \"...\", exit = <u8>, fix = \"...\")]";

pub(crate) fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(name, "CutverError can only be derived for enums"));
    };

    let mut code_arms = Vec::with_capacity(data.variants.len());
    let mut exit_arms = Vec::with_capacity(data.variants.len());
    let mut fix_arms = Vec::with_capacity(data.variants.len());

    for variant in &data.variants {
        let meta = parse_variant_meta(variant)?;
        let pat = variant_pattern(variant);
        let code = meta.code;
        let exit = meta.exit;
        let fix = meta.fix;
        code_arms.push(quote! { #pat => #code });
        exit_arms.push(quote! { #pat => #exit });
        fix_arms.push(quote! { #pat => #fix });
    }

    Ok(quote! {
        impl #name {
            /// Stable machine-readable error code declared via `#[cutver(code = "...")]`.
            pub const fn code(&self) -> &'static str {
                match self {
                    #(#code_arms,)*
                }
            }

            /// Process exit code declared via `#[cutver(exit = ...)]`.
            pub const fn exit_code(&self) -> u8 {
                match self {
                    #(#exit_arms,)*
                }
            }

            /// Actionable remediation hint declared via `#[cutver(fix = "...")]`.
            pub const fn fix(&self) -> &'static str {
                match self {
                    #(#fix_arms,)*
                }
            }
        }
    })
}

struct ErrorMeta {
    code: LitStr,
    exit: u8,
    fix: LitStr,
}

fn parse_variant_meta(variant: &Variant) -> Result<ErrorMeta> {
    let mut code: Option<LitStr> = None;
    let mut exit: Option<u8> = None;
    let mut fix: Option<LitStr> = None;

    for attr in &variant.attrs {
        if !attr.path().is_ident("cutver") {
            continue;
        }
        attr.parse_nested_meta(|meta| apply_error_meta(&meta, &mut code, &mut exit, &mut fix))?;
    }

    let code = require_non_empty(code, &variant.ident, "code", USAGE)?;
    let Some(exit) = exit else {
        return Err(Error::new_spanned(
            &variant.ident,
            format!("variant must declare `{USAGE}` (missing `exit`)"),
        ));
    };
    let fix = require_non_empty(fix, &variant.ident, "fix", USAGE)?;
    Ok(ErrorMeta { code, exit, fix })
}

fn apply_error_meta(
    meta: &syn::meta::ParseNestedMeta<'_>,
    code: &mut Option<LitStr>,
    exit: &mut Option<u8>,
    fix: &mut Option<LitStr>,
) -> Result<()> {
    if meta.path.is_ident("code") {
        *code = Some(meta.value()?.parse::<LitStr>()?);
        return Ok(());
    }
    if meta.path.is_ident("exit") {
        *exit = Some(meta.value()?.parse::<LitInt>()?.base10_parse::<u8>()?);
        return Ok(());
    }
    if meta.path.is_ident("fix") {
        *fix = Some(meta.value()?.parse::<LitStr>()?);
        return Ok(());
    }
    Err(meta.error("expected one of `code`, `exit`, or `fix` inside #[cutver(...)]"))
}
