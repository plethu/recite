//! Schema names for Rust ones.

use syn::ext::IdentExt;
use syn::{Attribute, Ident, LitStr};

/// `GrantItem` as `grant_item`; a run of capitals counts as one word.
pub(crate) fn snake_case(name: &Ident) -> String {
    let name = name.unraw().to_string();
    let letters = name.chars().collect::<Vec<_>>();
    let mut snake = String::with_capacity(name.len() + 4);
    for (index, letter) in letters.iter().enumerate() {
        let after_word =
            index > 0 && !letters[index - 1].is_uppercase() && letters[index - 1] != '_';
        let before_word = index > 0
            && letters[index - 1].is_uppercase()
            && letters
                .get(index + 1)
                .is_some_and(|next| next.is_lowercase());
        if letter.is_uppercase() && (after_word || before_word) {
            snake.push('_');
        }
        snake.extend(letter.to_lowercase());
    }
    snake
}

/// The name in `#[recite(name = "…")]`, for something that takes no other option.
pub(crate) fn renamed(attributes: &[Attribute]) -> syn::Result<Option<String>> {
    let mut name = None;
    for attribute in attributes
        .iter()
        .filter(|found| found.path().is_ident("recite"))
    {
        attribute.parse_nested_meta(|meta| {
            if !meta.path.is_ident("name") {
                return Err(meta.error("expected `name = \"…\"`"));
            }
            name = Some(meta.value()?.parse::<LitStr>()?.value());
            Ok(())
        })?;
    }
    Ok(name)
}
