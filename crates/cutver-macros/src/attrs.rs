use proc_macro2::{Ident, TokenStream};
use quote::quote;
use syn::{Error, Fields, LitStr, Result, Variant};

pub(crate) fn variant_pattern(variant: &Variant) -> TokenStream {
    let ident = &variant.ident;
    match &variant.fields {
        Fields::Unit => quote! { Self::#ident },
        Fields::Unnamed(_) => quote! { Self::#ident(..) },
        Fields::Named(_) => quote! { Self::#ident { .. } },
    }
}

pub(crate) fn require_non_empty(lit: Option<LitStr>, ident: &Ident, field: &str, usage: &str) -> Result<LitStr> {
    let Some(value) = lit else {
        return Err(Error::new_spanned(
            ident,
            format!("variant must declare `{usage}` (missing `{field}`)"),
        ));
    };
    if value.value().trim().is_empty() {
        return Err(Error::new_spanned(value, format!("`{field}` must not be empty")));
    }
    Ok(value)
}
