//! Effects and conditions: a struct whose fields are the call's arguments, in order.

use proc_macro2::TokenStream;
use quote::quote;
use syn::ext::IdentExt;
use syn::{Data, DeriveInput, Fields, FieldsNamed, Ident, LitStr, Type, parse_quote};

use crate::names::{renamed, snake_case};

const MODES: [(&str, &str); 3] = [
    ("immediate", "Immediate"),
    ("blocking", "Blocking"),
    ("deferred", "Deferred"),
];

#[derive(Default)]
struct Options {
    name: Option<String>,
    modes: Vec<Ident>,
    returns: Option<Type>,
}

pub(crate) fn effect(input: &DeriveInput) -> syn::Result<TokenStream> {
    let options = options(input, true)?;
    if options.modes.is_empty() {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "say how the effect runs: `#[recite(immediate)]`, `#[recite(blocking)]` or `#[recite(deferred)]`",
        ));
    }
    let call = call(input, &options)?;
    let name = &input.ident;
    let modes = &options.modes;
    Ok(quote! {
        #call
        impl ::recite_bevy::ReciteEffect for #name {
            const MODES: &'static [::recite_bevy::EffectMode] =
                &[#(::recite_bevy::EffectMode::#modes),*];
        }
    })
}

pub(crate) fn condition(input: &DeriveInput) -> syn::Result<TokenStream> {
    let options = options(input, false)?;
    let call = call(input, &options)?;
    let name = &input.ident;
    let returns = options.returns.unwrap_or_else(|| parse_quote!(bool));
    Ok(quote! {
        #call
        impl ::recite_bevy::ReciteCondition for #name {
            type Answer = #returns;
        }
    })
}

fn options(input: &DeriveInput, is_effect: bool) -> syn::Result<Options> {
    let mut options = Options::default();
    for attribute in input
        .attrs
        .iter()
        .filter(|found| found.path().is_ident("recite"))
    {
        attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("name") {
                options.name = Some(meta.value()?.parse::<LitStr>()?.value());
                return Ok(());
            }
            if !is_effect && meta.path.is_ident("returns") {
                options.returns = Some(meta.value()?.parse()?);
                return Ok(());
            }
            let mode = MODES.iter().find(|(word, _)| meta.path.is_ident(word));
            match mode {
                Some((_, variant)) if is_effect => {
                    options
                        .modes
                        .push(Ident::new(variant, proc_macro2::Span::call_site()));
                    Ok(())
                }
                _ if is_effect => {
                    Err(meta.error("expected `name`, `immediate`, `blocking` or `deferred`"))
                }
                _ => Err(meta.error("expected `name` or `returns`")),
            }
        })?;
    }
    Ok(options)
}

fn call(input: &DeriveInput, options: &Options) -> syn::Result<TokenStream> {
    if !input.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &input.generics,
            "effects and conditions can't be generic: each is one schema entry",
        ));
    }
    let name = &input.ident;
    let schema_name = options.name.clone().unwrap_or_else(|| snake_case(name));
    let Arguments {
        names,
        types,
        schema_names,
        positions,
        built,
    } = arguments(input)?;
    let count = names.len();
    Ok(quote! {
        impl ::recite_bevy::ReciteCall for #name {
            const NAME: &'static str = #schema_name;

            fn parameters() -> ::std::vec::Vec<::recite_bevy::ReciteParameter> {
                ::std::vec![#(::recite_bevy::ReciteParameter::of::<#types>(#schema_names)),*]
            }

            fn decode(
                arguments: &[::recite_bevy::DialogueArgument],
            ) -> ::std::result::Result<Self, ::recite_bevy::ReciteArgumentError> {
                ::recite_bevy::ReciteArgumentError::check_count(arguments, #count)?;
                #(let #names = ::recite_bevy::ReciteArgumentError::check_type::<#types>(
                    #schema_names,
                    &arguments[#positions],
                )?;)*
                ::std::result::Result::Ok(#built)
            }
        }
    })
}

struct Arguments<'a> {
    names: Vec<&'a Ident>,
    types: Vec<&'a Type>,
    schema_names: Vec<String>,
    positions: Vec<usize>,
    built: TokenStream,
}

fn arguments(input: &DeriveInput) -> syn::Result<Arguments<'_>> {
    let wrong_shape = || {
        syn::Error::new_spanned(
            &input.ident,
            "expected a struct with named fields, one for each argument, or a unit struct",
        )
    };
    let Data::Struct(data) = &input.data else {
        return Err(wrong_shape());
    };
    let fields = match &data.fields {
        Fields::Named(FieldsNamed { named, .. }) => named.iter().collect::<Vec<_>>(),
        Fields::Unit => Vec::new(),
        Fields::Unnamed(_) => return Err(wrong_shape()),
    };
    let names = fields
        .iter()
        .filter_map(|field| field.ident.as_ref())
        .collect::<Vec<_>>();
    let schema_names = fields
        .iter()
        .zip(&names)
        .map(|(field, name)| Ok(renamed(&field.attrs)?.unwrap_or_else(|| name.unraw().to_string())))
        .collect::<syn::Result<Vec<_>>>()?;
    let built = if matches!(data.fields, Fields::Unit) {
        quote!(Self)
    } else {
        quote!(Self { #(#names),* })
    };
    Ok(Arguments {
        types: fields.iter().map(|field| &field.ty).collect(),
        positions: (0..names.len()).collect(),
        names,
        schema_names,
        built,
    })
}
