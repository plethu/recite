//! Derives for `recite-bevy`, which re-exports them and documents their use.

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

mod call;
mod id;
mod names;
mod symbols;
#[cfg(test)]
mod tests;

/// Declares a struct as an effect that dialogue can request.
#[proc_macro_derive(ReciteEffect, attributes(recite))]
pub fn derive_effect(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    call::effect(&input)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Declares a struct as the arguments of a condition that dialogue can ask.
#[proc_macro_derive(ReciteCondition, attributes(recite))]
pub fn derive_condition(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    call::condition(&input)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Declares a struct around a `String` as an ID from the registry `#[recite(name = "…")]` names.
#[proc_macro_derive(ReciteId, attributes(recite))]
pub fn derive_id(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    id::derive(&input)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Declares an enum of unit variants as a schema enum.
#[proc_macro_derive(ReciteSymbols, attributes(recite))]
pub fn derive_symbols(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    symbols::derive(&input)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}
