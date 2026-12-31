//! Compile-time procedural macros for the Cutver release platform (ADR-0024).
//!
//! This crate executes strictly at compile time and contributes zero runtime
//! dependencies or bytes to Cutver's lean `default = []` build. Macros here
//! govern declarative boundaries only (domain newtypes, error catalogs, and
//! event metadata); domain algorithms remain plain Rust.

mod attrs;
mod capability;
mod domain_type;
mod error;
mod event;
mod op;

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

/// Derives `Display`, `AsRef<str>`, `Deref<Target = str>`, `Serialize`, and
/// validated `Deserialize` (routed through `Self::parse(&str)`) for a
/// single-field tuple struct wrapping `String`.
#[proc_macro_derive(CutverDomainType)]
pub fn derive_cutver_domain_type(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    domain_type::expand(&input)
        .unwrap_or_else(|err| err.to_compile_error())
        .into()
}

/// Derives `code(&self) -> &'static str`, `exit_code(&self) -> u8`, and
/// `fix(&self) -> &'static str` for an error enum. Every variant must declare
/// `#[cutver(code = "...", exit = <u8>, fix = "...")]`.
#[proc_macro_derive(CutverError, attributes(cutver))]
pub fn derive_cutver_error(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    error::expand(&input)
        .unwrap_or_else(|err| err.to_compile_error())
        .into()
}

/// Derives `tier(&self) -> &'static str` and `phase(&self) -> &'static str` for
/// an event enum. Every variant must declare
/// `#[cutver(tier = "lifecycle" | "stream", phase = "...")]`.
#[proc_macro_derive(CutverEvent, attributes(cutver))]
pub fn derive_cutver_event(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    event::expand(&input)
        .unwrap_or_else(|err| err.to_compile_error())
        .into()
}

/// Annotates a platform operation function and emits a sibling `<FN>_META` tuple constant
/// consumed by `OperationSpec::from_meta` without coupling `cutver-macros` to `cutver-core`.
#[proc_macro_attribute]
pub fn cutver_op(attr: TokenStream, item: TokenStream) -> TokenStream {
    op::expand(attr.into(), item.into())
        .unwrap_or_else(|err| err.to_compile_error())
        .into()
}

/// Annotates a plugin capability type and emits a sibling `<TYPE>_CAPABILITY` tuple constant
/// (`(id, protocol, &[operations...])`) for single-source capability registration (ADR-0024).
#[proc_macro_attribute]
pub fn cutver_capability(attr: TokenStream, item: TokenStream) -> TokenStream {
    capability::expand(attr.into(), item.into())
        .unwrap_or_else(|err| err.to_compile_error())
        .into()
}
