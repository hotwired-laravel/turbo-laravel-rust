//! The procedural macros of `turbo-laravel-rust`. Use them through the `turbo` crate, which
//! re-exports and documents them.

use proc_macro::TokenStream;
use quote::quote;
use syn::{Attribute, ItemStruct, parse_macro_input, parse_quote};

/// Lets templates identify a model: `dom_id(post)`, `dom_class(post)` and
/// `turbo_stream_from(post)`.
///
/// Write it above `#[model]`. It adds `#[serde(tag = "$model")]`, so the model's serialized form
/// names its type, and registers the model's metadata for the template helpers.
#[proc_macro_attribute]
pub fn record_identifier(args: TokenStream, item: TokenStream) -> TokenStream {
    if !args.is_empty() {
        return syn::Error::new(
            proc_macro2::TokenStream::from(args)
                .into_iter()
                .next()
                .map_or_else(proc_macro2::Span::call_site, |t| t.span()),
            "`#[turbo::record_identifier]` takes no arguments",
        )
        .to_compile_error()
        .into();
    }

    let mut item = parse_macro_input!(item as ItemStruct);

    if !item.attrs.iter().any(is_model) {
        return syn::Error::new_spanned(
            &item.ident,
            "`#[turbo::record_identifier]` identifies models: write it above `#[model]`",
        )
        .to_compile_error()
        .into();
    }

    let tag: Attribute = parse_quote!(#[serde(tag = "$model")]);
    item.attrs.push(tag);

    let name = &item.ident;
    let text = name.to_string();

    quote! {
        #item

        ::laravel::__inventory::submit! {
            ::turbo::__private::__Record::new::<#name>(#text)
        }
    }
    .into()
}

/// Whether the attribute is `#[model]`, or the `Serialize` derive that `#[model]` expands to when
/// it runs first.
fn is_model(attr: &Attribute) -> bool {
    let path = attr.path();
    if path.segments.last().is_some_and(|segment| segment.ident == "model") {
        return true;
    }
    attr.path().is_ident("derive") && quote!(#attr).to_string().contains("Serialize")
}
