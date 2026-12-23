//! Newtypes for a registry's IDs.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields};

use crate::names::renamed;

pub(crate) fn derive(input: &DeriveInput) -> syn::Result<TokenStream> {
    let is_newtype = matches!(
        &input.data,
        Data::Struct(data) if matches!(&data.fields, Fields::Unnamed(fields) if fields.unnamed.len() == 1)
    );
    if !is_newtype {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "expected a struct around one `String`, such as `struct ItemId(String);`",
        ));
    }
    let Some(registry) = renamed(&input.attrs)? else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "name the registry its IDs are in: `#[recite(name = \"item\")]`",
        ));
    };
    let name = &input.ident;
    Ok(quote! {
        impl ::recite_bevy::ReciteType for #name {
            fn schema_type() -> ::recite_bevy::SchemaTypeRef {
                ::recite_bevy::SchemaTypeRef::Registry(#registry.to_owned())
            }
        }

        impl ::recite_bevy::ReciteArgument for #name {
            fn from_argument(argument: &::recite_bevy::DialogueArgument) -> ::std::option::Option<Self> {
                <::std::string::String as ::recite_bevy::ReciteArgument>::from_argument(argument)
                    .map(Self)
            }
        }
    })
}
