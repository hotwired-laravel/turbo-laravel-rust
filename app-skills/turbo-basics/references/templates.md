# Templates and record identifiers

## DOM IDs in Rust

Every model has `DomId`:

```rust,no_run
use turbo::DomId;
# use laravel::model::model;
# #[model] pub struct Comment { pub id: i64 }
# fn example(comment: Comment) {

comment.dom_id();                // "comment_7"
comment.dom_id_with("edit");     // "edit_comment_7"
Comment::new_dom_id();           // "new_comment"
Comment::dom_class();            // "comment"
Comment::dom_class_with("card"); // "card_comment"
# }
```

The name is the model's morph name: the struct name in `snake_case`, or `#[model(morph = "…")]`.

## DOM IDs in templates

Templates only recognize models marked with `#[turbo::record_identifier]`, written **above** `#[model]`. Models with `#[turbo::broadcasts]` are already marked:

```rust,no_run
use laravel::model::model;

#[turbo::record_identifier]
#[model]
pub struct Comment {
    pub id: i64,
    pub post_id: i64,
    pub body: String,
}
```

```jinja
<div id="{{ dom_id(comment) }}" class="{{ dom_class(comment, 'card') }}">{{ comment.body }}</div>
{{ dom_id(post, "comments") }}  {# comments_post_42 #}
{{ dom_id("post", 42) }}        {# post_42, for values that aren't marked models #}
```

The attribute adds `#[serde(tag = "$model")]`, so the model's JSON has a `"$model": "Comment"` key. If a template fails with "expected a model marked with `#[turbo::record_identifier]`", the model is missing the attribute, or it's written below `#[model]`.

## Partials

A model's partial lives at `resources/views/{table}/partials/{morph}.html` and gets the model under its morph name. Pages include it, and streams render it:

```jinja
{# resources/views/comments/partials/comment.html #}
<div id="{{ dom_id(comment) }}">
    <p>{{ comment.body }}</p>
</div>

{# resources/views/posts/show.html #}
<div id="comments">
    {% for comment in comments %}
        {% include "comments.partials.comment" %}
    {% endfor %}
</div>
```

## Template functions

| Function | Renders |
| --- | --- |
| `turbo_refreshes_with(method="morph", scroll="preserve")` | Refresh meta tags. `method` is `replace` or `morph`, `scroll` is `reset` or `preserve`. |
| `turbo_exempts_page_from_cache()` | `turbo-cache-control: no-cache` |
| `turbo_exempts_page_from_preview()` | `turbo-cache-control: no-preview` |
| `turbo_page_requires_reload()` | `turbo-visit-control: reload` |
| `turbo_page_view_transition()` | `view-transition: same-origin` |
| `turbo_stream_from(post)` | Subscribes to `private-posts.42`. `type="public"` or `"presence"`, or a string channel. |
| `is_native()` | Whether a Hotwire Native app requested the page. |

## The frame macro

```jinja
{% from "turbo::components" import frame %}

{% call frame(post, "comments", attrs={"src": route("comments::index", post), "loading": "lazy"}) %}
    <p>Loading…</p>
{% endcall %}

{{ frame("sidebar") }}
```

The first argument is a marked model (its `dom_id`, with the optional prefix) or a string ID. `attrs` adds any other attribute.

## Forms

```jinja
<form action="{{ route("comments::store", post) }}" method="post">
    {{ csrf_field() }}
    <textarea name="body">{{ old("body") }}</textarea>
    {% if error("body") %}<p>{{ error("body") }}</p>{% endif %}
    <button>Comment</button>
</form>

<form action="{{ route("comments::destroy", post, comment) }}" method="post">
    {{ csrf_field() }}
    <input type="hidden" name="_method" value="DELETE">
    <button>Delete</button>
</form>
```

The layout needs `<meta name="csrf-token" content="{{ csrf_token() }}">`, which Turbo sends with every form submission.
