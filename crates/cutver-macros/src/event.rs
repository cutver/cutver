use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, LitStr, Result, Variant};

pub(crate) fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(name, "CutverEvent can only be derived for enums"));
    };

    let mut tier_arms = Vec::with_capacity(data.variants.len());
    let mut phase_arms = Vec::with_capacity(data.variants.len());

    for variant in &data.variants {
        let meta = parse_variant_meta(variant)?;
        let ident = &variant.ident;
        let pat = match &variant.fields {
            Fields::Unit => quote! { Self::#ident },
            Fields::Unnamed(_) => quote! { Self::#ident(..) },
            Fields::Named(_) => quote! { Self::#ident { .. } },
        };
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
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("tier") {
                tier = Some(meta.value()?.parse::<LitStr>()?);
                return Ok(());
            }
            if meta.path.is_ident("phase") {
                phase = Some(meta.value()?.parse::<LitStr>()?);
                return Ok(());
            }
            Err(meta.error("expected `tier` or `phase` inside #[cutver(...)]"))
        })?;
    }

    let Some(tier) = tier else {
        return Err(Error::new_spanned(
            &variant.ident,
            "CutverEvent variant must declare `#[cutver(tier = \"lifecycle\" | \"stream\", phase = \"...\")]` (missing `tier`)",
        ));
    };
    let Some(phase) = phase else {
        return Err(Error::new_spanned(
            &variant.ident,
            "CutverEvent variant must declare `#[cutver(tier = \"lifecycle\" | \"stream\", phase = \"...\")]` (missing `phase`)",
        ));
    };

    match tier.value().as_str() {
        "lifecycle" | "stream" => {}
        other => {
            return Err(Error::new_spanned(
                tier,
                format!("unsupported event tier `{other}`; expected `\"lifecycle\"` or `\"stream\"`"),
            ));
        }
    }

    if phase.value().trim().is_empty() {
        return Err(Error::new_spanned(phase, "`phase` must not be empty"));
    }

    Ok(EventMeta { tier, phase })
}
