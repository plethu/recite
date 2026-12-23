//! Schema enums.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields};

use crate::names::{renamed, snake_case};

pub(crate) fn derive(input: &DeriveInput) -> syn::Result<TokenStream> {
    let Data::Enum(data) = &input.data else {
        return Err(syn::Error::new_spanned(&input.ident, "expected an enum"));
    };
    let name = &input.ident;
    let schema_name = renamed(&input.attrs)?.unwrap_or_else(|| snake_case(name));
    let mut variants = Vec::new();
    let mut values = Vec::new();
    for variant in &data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return Err(syn::Error::new_spanned(
                variant,
                "a schema enum's variants can't have fields",
            ));
        }
        variants.push(&variant.ident);
        let value = renamed(&variant.attrs)?.unwrap_or_else(|| snake_case(&variant.ident));
        if values.contains(&value) {
            return Err(syn::Error::new_spanned(
                variant,
                format!("another variant is already called `{value}`"),
            ));
        }
        values.push(value);
    }
    Ok(quote! {
        impl ::recite_bevy::ReciteEnum for #name {
            const NAME: &'static str = #schema_name;
        }

        impl ::recite_bevy::ReciteSymbols for #name {
            const VALUES: &'static [&'static str] = &[#(#values),*];

            fn value(&self) -> &'static str {
                match self {
                    #(Self::#variants => #values),*
                }
            }

            fn from_value(value: &str) -> ::std::option::Option<Self> {
                match value {
                    #(#values => ::std::option::Option::Some(Self::#variants),)*
                    _ => ::std::option::Option::None,
                }
            }
        }

        impl ::recite_bevy::ReciteType for #name {
            fn schema_type() -> ::recite_bevy::SchemaTypeRef {
                ::recite_bevy::SchemaTypeRef::Enum(#schema_name.to_owned())
            }
        }

        impl ::recite_bevy::ReciteArgument for #name {
            const ENUM: ::std::option::Option<::recite_bevy::ReciteEnumValues> =
                ::std::option::Option::Some(::recite_bevy::ReciteEnumValues::of::<Self>());

            fn from_argument(argument: &::recite_bevy::DialogueArgument) -> ::std::option::Option<Self> {
                let value = <::std::string::String as ::recite_bevy::ReciteArgument>::from_argument(argument)?;
                <Self as ::recite_bevy::ReciteSymbols>::from_value(&value)
            }
        }

        impl ::recite_bevy::ReciteAnswer for #name {
            const ENUM: ::std::option::Option<::recite_bevy::ReciteEnumValues> =
                ::std::option::Option::Some(::recite_bevy::ReciteEnumValues::of::<Self>());

            fn into_value(self) -> ::recite_bevy::ConditionValue {
                ::recite_bevy::ConditionValue::EnumVariant(
                    ::recite_bevy::ReciteSymbols::value(&self).to_owned(),
                )
            }
        }
    })
}
