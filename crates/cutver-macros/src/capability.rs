use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Error, Ident, Item, LitStr, Result, Token, bracketed};

use crate::attrs::require_non_empty;

const DEFAULT_PROTOCOL: &str = "cutver.plugin.v1";

struct CapabilityArgs {
    id: Option<LitStr>,
    protocol: Option<LitStr>,
    operations: Option<Vec<LitStr>>,
}

impl Parse for CapabilityArgs {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let mut args = Self {
            id: None,
            protocol: None,
            operations: None,
        };
        while !input.is_empty() {
            let key: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            match key.to_string().as_str() {
                "id" => args.id = Some(input.parse()?),
                "protocol" => args.protocol = Some(input.parse()?),
                "operations" => args.operations = Some(parse_lit_array(input)?),
                other => {
                    return Err(Error::new_spanned(
                        key,
                        format!("unknown `#[cutver_capability]` key `{other}`; expected id, protocol, or operations"),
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

fn parse_lit_array(input: ParseStream<'_>) -> Result<Vec<LitStr>> {
    let content;
    bracketed!(content in input);
    let mut items = Vec::new();
    while !content.is_empty() {
        let lit: LitStr = content.parse()?;
        if lit.value().trim().is_empty() {
            return Err(Error::new_spanned(lit, "operation name must not be empty"));
        }
        items.push(lit);
        if !content.is_empty() {
            content.parse::<Token![,]>()?;
        }
    }
    Ok(items)
}

pub(crate) fn expand(attr: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let args: CapabilityArgs = syn::parse2(attr)?;
    let parsed_item: Item = syn::parse2(item)?;
    let (ident, vis) = match &parsed_item {
        Item::Struct(s) => (&s.ident, &s.vis),
        Item::Enum(e) => (&e.ident, &e.vis),
        other => {
            return Err(Error::new_spanned(
                other,
                "`#[cutver_capability]` may only annotate a struct or enum",
            ));
        }
    };
    let usage = "#[cutver_capability(id = \"...\", operations = [\"...\"], protocol = \"...\")]";
    let id = require_non_empty(args.id, ident, "id", usage)?;
    let ops = args
        .operations
        .filter(|list| !list.is_empty())
        .ok_or_else(|| Error::new_spanned(ident, format!("missing non-empty `operations` in `{usage}`")))?;
    let protocol = match args.protocol {
        Some(lit) => require_non_empty(Some(lit), ident, "protocol", usage)?,
        None => LitStr::new(DEFAULT_PROTOCOL, ident.span()),
    };

    let const_name = format_ident!("{}_CAPABILITY", ident.to_string().to_ascii_uppercase());
    Ok(quote! {
        #vis const #const_name: (&'static str, &'static str, &'static [&'static str]) = (
            #id,
            #protocol,
            &[#(#ops),*],
        );
        #parsed_item
    })
}
