# Hotwire Native

Hotwire Native apps send a `User-Agent` containing `Hotwire Native` (or `Turbo Native`). They stack screens, so after a form submission, tell the app what to do with the current screen instead of redirecting to a page.

## Redirects

Take `turbo::Native` as a handler argument, and pass the redirect browsers should get:

```rust,no_run
use laravel::model::create;
use laravel::prelude::*;
use turbo::Native;
# use laravel::model::model;
# #[model] pub struct Tray { pub id: i64, pub name: String }
# mod trays { pub async fn show() {} pub async fn index() {} }

#[laravel::input]
#[validate(anyone)]
pub struct StoreTray {
    #[validate(required)]
    name: String,
}

pub async fn store(native: Native, Valid(form): Valid<StoreTray>) -> laravel::Result<Redirect> {
    let tray = create!(Tray { name: form.name }).await?;

    Ok(native.recede_or(redirect!(trays::show, tray.id)).with("status", "Tray created."))
}
```

| Method | Native app | Browser |
| --- | --- | --- |
| `native.recede_or(redirect)` | `/recede_historical_location`: back to the previous screen | `redirect` |
| `native.resume_or(redirect)` | `/resume_historical_location`: stays on the screen | `redirect` |
| `native.refresh_or(redirect)` | `/refresh_historical_location`: refreshes the screen | `redirect` |

- Use `recede_or` after creating something from a modal or a pushed form, `refresh_or` when the screen behind shows the change, and `resume_or` when nothing on screen changes.
- The native redirect keeps the given redirect's query string, for the app to read, such as for a toast.
- `with` flashes to the session either way.
- `native.is_native()` and `request.is_native()` check it directly.
- The provider registers the three routes. `TURBO_NATIVE_ROUTES=false` turns them off.

## Templates

```jinja
{% if not is_native() %}
    <nav>…</nav>  {# the app shows its own navigation #}
{% endif %}
```
