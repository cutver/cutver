use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Error, Ident, ItemFn, LitBool, LitStr, Result, Token};

use crate::attrs::require_non_empty;

struct OpArgs {
    id: Option<LitStr>,
    noun: Option<LitStr>,
    verb: Option<LitStr>,
    mutating: Option<LitBool>,
    requires_authorization: Option<LitBool>,
    feature_gate: Option<LitStr>,
}

impl Parse for OpArgs {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let mut args = Self {
            id: None,
            noun: None,
            verb: None,
            mutating: None,
            requires_authorization: None,
            feature_gate: None,
        };
        while !input.is_empty() {
            let key: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            match key.to_string().as_str() {
                "id" => args.id = Some(input.parse()?),
                "noun" => args.noun = Some(input.parse()?),
                "verb" => args.verb = Some(input.parse()?),
                "mutating" => args.mutating = Some(input.parse()?),
                "requires_authorization" => args.requires_authorization = Some(input.parse()?),
                "feature_gate" => args.feature_gate = Some(input.parse()?),
                other => {
                    return Err(Error::new_spanned(
                        key,
                        format!(
                            "unknown `#[cutver_op]` key `{other}`; expected id, noun, verb, mutating, requires_authorization, or feature_gate"
                        ),
                    ));
                }
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(args)
    }
}

pub(crate) fn expand(attr: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let args: OpArgs = syn::parse2(attr)?;
    let func: ItemFn = syn::parse2(item)?;
    let fn_ident = &func.sig.ident;

    let usage =
        "#[cutver_op(id = \"...\", noun = \"...\", verb = \"...\", mutating = bool, requires_authorization = bool)]";
    let id = require_non_empty(args.id, fn_ident, "id", usage)?;
    let noun = require_non_empty(args.noun, fn_ident, "noun", usage)?;
    let verb = require_non_empty(args.verb, fn_ident, "verb", usage)?;
    let mutating = args
        .mutating
        .ok_or_else(|| Error::new_spanned(fn_ident, format!("missing `mutating` in `{usage}`")))?;
    let requires_authorization = args
        .requires_authorization
        .ok_or_else(|| Error::new_spanned(fn_ident, format!("missing `requires_authorization` in `{usage}`")))?;
    let feature_gate_tokens = match args.feature_gate {
        Some(lit) => quote! { Some(#lit) },
        None => quote! { None },
    };

    let const_name = format_ident!("{}_META", fn_ident.to_string().to_ascii_uppercase());
    let vis = &func.vis;
    Ok(quote! {
        #vis const #const_name: (&'static str, &'static str, &'static str, bool, bool, Option<&'static str>) = (
            #id,
            #noun,
            #verb,
            #mutating,
            #requires_authorization,
            #feature_gate_tokens,
        );
        #func
    })
}
