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

    // A pending `#[turbo::broadcasts]` implements `Broadcasting` with its own options.
    let broadcasting = if has_attribute(&item, "broadcasts") {
        proc_macro2::TokenStream::new()
    } else {
        let name = &item.ident;
        quote! {
            impl ::turbo::Broadcasting for #name {
                fn __turbo_options() -> ::turbo::__private::__Options {
                    ::turbo::__private::__Options::DEFAULT
                }

                fn __turbo_channel(&self) -> ::turbo::broadcast::Channel {
                    ::turbo::broadcast::IntoChannel::into_channel(self)
                }
            }
        }
    };
    let record = identify(&mut item);

    quote! {
        #item
        #record
        #broadcasting
    }
    .into()
}

/// Whether the struct still has an attribute macro of this name to expand, such as
/// `#[turbo::broadcasts]`.
fn has_attribute(item: &ItemStruct, name: &str) -> bool {
    item.attrs
        .iter()
        .any(|attr| attr.path().segments.last().is_some_and(|segment| segment.ident == name))
}

/// Adds the serde tag to a model and returns the code that registers it for the template helpers.
fn identify(item: &mut ItemStruct) -> proc_macro2::TokenStream {
    let tag: Attribute = parse_quote!(#[serde(tag = "$model")]);
    item.attrs.push(tag);

    let name = &item.ident;
    let text = name.to_string();

    quote! {
        ::laravel::__inventory::submit! {
            ::turbo::__private::__Record::new::<#name>(#text)
        }
    }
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

/// Broadcasts a model's changes to the pages subscribed to its channel, and identifies it like
/// `#[turbo::record_identifier]`. See `turbo::broadcasts` for the options.
#[proc_macro_attribute]
pub fn broadcasts(args: TokenStream, item: TokenStream) -> TokenStream {
    let mut item = parse_macro_input!(item as ItemStruct);
    let mut options = BroadcastOptions::default();
    let parser = syn::meta::parser(|meta| options.parse(&meta));
    parse_macro_input!(args with parser);

    let listeners = options
        .validate()
        .and_then(|()| broadcast_listeners(&item, &options))
        .unwrap_or_else(syn::Error::into_compile_error);

    // `#[turbo::record_identifier]` may be there too. Still pending, it's removed, so this
    // attribute identifies the model and implements `Broadcasting` once. Already expanded, it
    // identified the model and left `Broadcasting` to this attribute.
    let pending = has_attribute(&item, "record_identifier");
    item.attrs.retain(|attr| {
        attr.path()
            .segments
            .last()
            .is_none_or(|segment| segment.ident != "record_identifier")
    });
    let record = if !pending && has_record_identifier(&item) {
        proc_macro2::TokenStream::new()
    } else {
        identify(&mut item)
    };

    quote! {
        #item
        #record
        #listeners
    }
    .into()
}

#[derive(Default)]
struct BroadcastOptions {
    to: Option<syn::Path>,
    foreign_key: Option<syn::LitStr>,
    partial: Option<syn::LitStr>,
    target: Option<syn::LitStr>,
    prepend: bool,
    refresh: bool,
    manual: Option<proc_macro2::Span>,
    refresh_span: Option<proc_macro2::Span>,
    action: Option<proc_macro2::Span>,
    kind: Option<(&'static str, proc_macro2::Span)>,
}

impl BroadcastOptions {
    fn parse(&mut self, meta: &syn::meta::ParseNestedMeta<'_>) -> syn::Result<()> {
        let span = meta
            .path
            .get_ident()
            .map_or_else(proc_macro2::Span::call_site, syn::Ident::span);
        if meta.path.is_ident("to") {
            self.to = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("foreign_key") {
            self.foreign_key = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("partial") {
            self.partial = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("target") {
            self.target = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("action") {
            self.action = Some(span);
            let action: syn::Ident = meta.value()?.parse()?;
            self.prepend = match action.to_string().as_str() {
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
            self.refresh = true;
            self.refresh_span = Some(span);
        } else if meta.path.is_ident("manual") {
            self.manual = Some(span);
        } else if meta.path.is_ident("public") || meta.path.is_ident("presence") || meta.path.is_ident("private") {
            if self.kind.is_some() {
                return Err(meta.error("choose one of `private`, `public` or `presence`"));
            }
            let kind = if meta.path.is_ident("public") {
                "Public"
            } else if meta.path.is_ident("presence") {
                "Presence"
            } else {
                "Private"
            };
            self.kind = Some((kind, span));
        } else {
            return Err(meta.error(
                "expected `to`, `foreign_key`, `partial`, `target`, `action`, `refresh`, `manual`, `public` or `presence`",
            ));
        }
        Ok(())
    }

    fn validate(&self) -> syn::Result<()> {
        if self.manual.is_some() {
            for (span, option) in [(self.action, "action"), (self.refresh_span, "refresh")] {
                if let Some(span) = span {
                    return Err(syn::Error::new(
                        span,
                        format!("`{option}` changes the automatic broadcasts, which `manual` turns off"),
                    ));
                }
            }
        }
        if self.foreign_key.is_some() && self.to.is_none() {
            return Err(syn::Error::new_spanned(
                self.foreign_key.as_ref(),
                "`foreign_key` names the column that points at the `to` model: add `to = Parent`",
            ));
        }
        Ok(())
    }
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

/// Whether the model has `#[turbo::record_identifier]`: still to expand, when it's written below
/// `#[turbo::broadcasts]`, or already expanded into its serde tag.
fn has_record_identifier(item: &ItemStruct) -> bool {
    item.attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "record_identifier")
            || (attr.path().is_ident("serde") && quote!(#attr).to_string().replace(' ', "").contains("tag=\"$model\""))
    })
}

fn broadcast_listeners(item: &ItemStruct, options: &BroadcastOptions) -> syn::Result<proc_macro2::TokenStream> {
    let name = &item.ident;

    if !item.attrs.iter().any(is_model) {
        return Err(syn::Error::new_spanned(
            name,
            "`#[turbo::broadcasts]` broadcasts a model's changes: write it above `#[model]`",
        ));
    }

    let listeners = if options.manual.is_some() {
        proc_macro2::TokenStream::new()
    } else {
        listeners(name)
    };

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

            impl ::turbo::Broadcasting for #name {
                fn __turbo_options() -> ::turbo::__private::__Options {
                    OPTIONS
                }

                fn __turbo_channel(&self) -> ::turbo::broadcast::Channel {
                    let model = self;
                    OPTIONS.kind.channel(#channel)
                }
            }

            #listeners
        };
    })
}

/// The model-event listeners that broadcast a model's changes on their own.
fn listeners(name: &syn::Ident) -> proc_macro2::TokenStream {
    let snake = snake_case(&name.to_string());
    let created = quote::format_ident!("__turbo_broadcasts_{}_created", snake);
    let updated = quote::format_ident!("__turbo_broadcasts_{}_updated", snake);
    let deleted = quote::format_ident!("__turbo_broadcasts_{}_deleted", snake);
    let created_name = format!("turbo.broadcasts.{name}.created");
    let updated_name = format!("turbo.broadcasts.{name}.updated");

    quote! {
            #[::laravel::event::listener(queued, name = #created_name)]
            async fn #created(
                event: ::laravel::event::Event<::laravel::model::Created<#name>>,
            ) -> ::laravel::Result<()> {
                ::turbo::__private::__created(&event.model).await
            }

            #[::laravel::event::listener(queued, name = #updated_name)]
            async fn #updated(
                event: ::laravel::event::Event<::laravel::model::Updated<#name>>,
            ) -> ::laravel::Result<()> {
                ::turbo::__private::__updated(&event.model).await
            }

            #[::laravel::event::listener]
            async fn #deleted(
                event: ::laravel::event::Event<::laravel::model::Deleted<#name>>,
            ) -> ::laravel::Result<()> {
                ::turbo::__private::__deleted(&event.model).await
            }
    }
}
