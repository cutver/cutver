use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, LitStr, Result, Variant};

use crate::attrs::{require_non_empty, variant_pattern};

const USAGE: &str = "#[cutver(tier = \"lifecycle\" | \"stream\", phase = \"...\")]";

pub(crate) fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(name, "CutverEvent can only be derived for enums"));
    };

    let mut tier_arms = Vec::with_capacity(data.variants.len());
    let mut phase_arms = Vec::with_capacity(data.variants.len());

    for variant in &data.variants {
        let meta = parse_variant_meta(variant)?;
        let pat = variant_pattern(variant);
        let tier = meta.tier;
        let phase = meta.phase;
        tier_arms.push(quote! { #pat => #tier });
        phase_arms.push(quote! { #pat => #phase });
    }

    Ok(quote! {
        impl #name {
            /// Event backpressure tier (`"lifecycle"` or `"stream"`).
            pub const fn tier_str(&self) -> &'static str {
                match self {
                    #(#tier_arms,)*
                }
            }

            /// Default run phase identifier declared via `#[cutver(phase = "...")]`.
            pub const fn phase_str(&self) -> &'static str {
                match self {
                    #(#phase_arms,)*
                }
            }
        }
    })
}

struct EventMeta {
    tier: LitStr,
    phase: LitStr,
}

fn parse_variant_meta(variant: &Variant) -> Result<EventMeta> {
    let mut tier: Option<LitStr> = None;
    let mut phase: Option<LitStr> = None;

    for attr in &variant.attrs {
        if !attr.path().is_ident("cutver") {
            continue;
        }
        attr.parse_nested_meta(|meta| apply_event_meta(&meta, &mut tier, &mut phase))?;
    }

    let tier = require_non_empty(tier, &variant.ident, "tier", USAGE)?;
    validate_tier(&tier)?;
    let phase = require_non_empty(phase, &variant.ident, "phase", USAGE)?;
    Ok(EventMeta { tier, phase })
}

fn apply_event_meta(
    meta: &syn::meta::ParseNestedMeta<'_>,
    tier: &mut Option<LitStr>,
    phase: &mut Option<LitStr>,
) -> Result<()> {
    if meta.path.is_ident("tier") {
        *tier = Some(meta.value()?.parse::<LitStr>()?);
        return Ok(());
    }
    if meta.path.is_ident("phase") {
        *phase = Some(meta.value()?.parse::<LitStr>()?);
        return Ok(());
    }
    Err(meta.error("expected `tier` or `phase` inside #[cutver(...)]"))
}

fn validate_tier(tier: &LitStr) -> Result<()> {
    match tier.value().as_str() {
        "lifecycle" | "stream" => Ok(()),
        other => Err(Error::new_spanned(
            tier,
            format!("unsupported event tier `{other}`; expected `\"lifecycle\"` or `\"stream\"`"),
        )),
    }
}
