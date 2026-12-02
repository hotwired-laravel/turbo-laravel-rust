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

/// Broadcasts a model's changes to the pages subscribed to its channel. See
/// `turbo::Broadcasts` for the options.
#[proc_macro_derive(Broadcasts, attributes(broadcasts))]
pub fn derive_broadcasts(item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as syn::DeriveInput);
    broadcasts(&input).unwrap_or_else(syn::Error::into_compile_error).into()
}

#[derive(Default)]
struct BroadcastOptions {
    to: Option<syn::Path>,
    foreign_key: Option<syn::LitStr>,
    partial: Option<syn::LitStr>,
    target: Option<syn::LitStr>,
    prepend: bool,
    refresh: bool,
    kind: Option<(&'static str, proc_macro2::Span)>,
}

fn broadcast_options(input: &syn::DeriveInput) -> syn::Result<BroadcastOptions> {
    let mut options = BroadcastOptions::default();

    for attr in input.attrs.iter().filter(|attr| attr.path().is_ident("broadcasts")) {
        attr.parse_nested_meta(|meta| {
            let span = meta
                .path
                .get_ident()
                .map_or_else(proc_macro2::Span::call_site, syn::Ident::span);
            if meta.path.is_ident("to") {
                options.to = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("foreign_key") {
                options.foreign_key = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("partial") {
                options.partial = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("target") {
                options.target = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("action") {
                let action: syn::Ident = meta.value()?.parse()?;
                options.prepend = match action.to_string().as_str() {
                    "append" => false,
                    "prepend" => true,
                    _ => {
                        return Err(syn::Error::new_spanned(
                            action,
                            "a new model is `append`ed or `prepend`ed",
                        ));
                    }
                };
            } else if meta.path.is_ident("refresh") {
                options.refresh = true;
            } else if meta.path.is_ident("public") || meta.path.is_ident("presence") || meta.path.is_ident("private") {
                if options.kind.is_some() {
                    return Err(meta.error("choose one of `private`, `public` or `presence`"));
                }
                let kind = if meta.path.is_ident("public") {
                    "Public"
                } else if meta.path.is_ident("presence") {
                    "Presence"
                } else {
                    "Private"
                };
                options.kind = Some((kind, span));
            } else {
                return Err(meta.error(
                    "expected `to`, `foreign_key`, `partial`, `target`, `action`, `refresh`, `public` or `presence`",
                ));
            }
            Ok(())
        })?;
    }

    if options.foreign_key.is_some() && options.to.is_none() {
        return Err(syn::Error::new_spanned(
            options.foreign_key.as_ref(),
            "`foreign_key` names the column that points at the `to` model: add `to = Parent`",
        ));
    }

    Ok(options)
}

fn snake_case(name: &str) -> String {
    let mut snake = String::new();
    for (index, character) in name.char_indices() {
        if character.is_uppercase() {
            if index > 0 {
                snake.push('_');
            }
            snake.extend(character.to_lowercase());
        } else {
            snake.push(character);
        }
    }
    snake
}

fn has_record_identifier(input: &syn::DeriveInput) -> bool {
    input.attrs.iter().any(|attr| {
        attr.path().is_ident("serde") && quote!(#attr).to_string().replace(' ', "").contains("tag=\"$model\"")
    })
}

fn broadcasts(input: &syn::DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let options = broadcast_options(input)?;
    let name = &input.ident;

    if !has_record_identifier(input) {
        return Err(syn::Error::new_spanned(
            name,
            "a broadcast model's partial identifies it with `dom_id`: write `#[turbo::record_identifier]` above `#[model]`",
        ));
    }

    let snake = snake_case(&name.to_string());
    let created = quote::format_ident!("__turbo_broadcasts_{}_created", snake);
    let updated = quote::format_ident!("__turbo_broadcasts_{}_updated", snake);
    let deleted = quote::format_ident!("__turbo_broadcasts_{}_deleted", snake);
    let created_name = format!("turbo.broadcasts.{name}.created");
    let updated_name = format!("turbo.broadcasts.{name}.updated");

    let option = |value: &Option<syn::LitStr>| match value {
        Some(value) => quote!(::core::option::Option::Some(#value)),
        None => quote!(::core::option::Option::None),
    };
    let partial = option(&options.partial);
    let target = option(&options.target);
    let prepend = options.prepend;
    let refresh = options.refresh;
    let kind = syn::Ident::new(
        options.kind.map_or("Private", |(kind, _)| kind),
        options.kind.map_or_else(proc_macro2::Span::call_site, |(_, span)| span),
    );

    let channel = match &options.to {
        Some(parent) => {
            let column = match &options.foreign_key {
                Some(column) => syn::Ident::new(&column.value(), column.span()),
                None => {
                    let parent_name = parent
                        .segments
                        .last()
                        .map(|segment| segment.ident.to_string())
                        .unwrap_or_default();
                    quote::format_ident!("{}_id", snake_case(&parent_name))
                }
            };
            quote! {
                ::std::format!(
                    "{}.{}",
                    <#parent as ::laravel::model::Model>::META.table,
                    model.#column,
                )
            }
        }
        None => quote! {
            ::turbo::broadcast::IntoChannel::into_channel(model).name().to_owned()
        },
    };

    Ok(quote! {
        const _: () = {
            const OPTIONS: ::turbo::__private::__Options = ::turbo::__private::__Options {
                partial: #partial,
                target: #target,
                prepend: #prepend,
                refresh: #refresh,
                kind: ::turbo::__private::__Kind::#kind,
            };

            fn channel(model: &#name) -> ::turbo::broadcast::Channel {
                OPTIONS.kind.channel(#channel)
            }

            #[::laravel::event::listener(queued, name = #created_name)]
            async fn #created(
                event: ::laravel::event::Event<::laravel::model::Created<#name>>,
            ) -> ::laravel::Result<()> {
                ::turbo::__private::__created(&event.model, channel(&event.model), OPTIONS).await
            }

            #[::laravel::event::listener(queued, name = #updated_name)]
            async fn #updated(
                event: ::laravel::event::Event<::laravel::model::Updated<#name>>,
            ) -> ::laravel::Result<()> {
                ::turbo::__private::__updated(&event.model, channel(&event.model), OPTIONS).await
            }

            #[::laravel::event::listener]
            async fn #deleted(
                event: ::laravel::event::Event<::laravel::model::Deleted<#name>>,
            ) -> ::laravel::Result<()> {
                ::turbo::__private::__deleted(&event.model, channel(&event.model), OPTIONS).await
            }
        };
    })
}
