use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, LitInt, LitStr, Result, Variant};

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
        let ident = &variant.ident;
        let pat = match &variant.fields {
            Fields::Unit => quote! { Self::#ident },
            Fields::Unnamed(_) => quote! { Self::#ident(..) },
            Fields::Named(_) => quote! { Self::#ident { .. } },
        };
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
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("code") {
                code = Some(meta.value()?.parse::<LitStr>()?);
                return Ok(());
            }
            if meta.path.is_ident("exit") {
                let lit = meta.value()?.parse::<LitInt>()?;
                exit = Some(lit.base10_parse::<u8>()?);
                return Ok(());
            }
            if meta.path.is_ident("fix") {
                fix = Some(meta.value()?.parse::<LitStr>()?);
                return Ok(());
            }
            Err(meta.error("expected one of `code`, `exit`, or `fix` inside #[cutver(...)]"))
        })?;
    }

    let Some(code) = code else {
        return Err(Error::new_spanned(
            &variant.ident,
            "CutverError variant must declare `#[cutver(code = \"...\", exit = <u8>, fix = \"...\")]` (missing `code`)",
        ));
    };
    let Some(exit) = exit else {
        return Err(Error::new_spanned(
            &variant.ident,
            "CutverError variant must declare `#[cutver(code = \"...\", exit = <u8>, fix = \"...\")]` (missing `exit`)",
        ));
    };
    let Some(fix) = fix else {
        return Err(Error::new_spanned(
            &variant.ident,
            "CutverError variant must declare `#[cutver(code = \"...\", exit = <u8>, fix = \"...\")]` (missing `fix`)",
        ));
    };

    if code.value().trim().is_empty() {
        return Err(Error::new_spanned(code, "`code` must not be empty"));
    }
    if fix.value().trim().is_empty() {
        return Err(Error::new_spanned(fix, "`fix` must not be empty"));
    }

    Ok(ErrorMeta { code, exit, fix })
}
