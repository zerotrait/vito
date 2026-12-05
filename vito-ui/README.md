# vito-ui

The frontend layer for the [Vito](https://github.com/zerotrait/vito) web framework:
pages written in [Svelte](https://svelte.dev), built with [Vite](https://vite.dev),
and routed by your Rust handlers.

vito-ui speaks the [Inertia](https://inertiajs.com) protocol, so the browser side is
the official [`@inertiajs/svelte`](https://inertiajs.com/client-side-setup) client.
There is no API to write between the two: a handler picks a page and gives it props,
and the client renders it and handles links and forms without full page loads.

**Don't depend on this crate directly.** Turn on the `ui` feature of `vito`:

```toml
[dependencies]
vito = { version = "0.1", features = ["ui"] }
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["full"] }
```

## Pages

`ctx.page(component, props)` shows a Svelte component. `props` is anything that
serializes to a JSON object, and each of its fields becomes a prop:

```rust,ignore
use serde::Serialize;
use vito::{App, Context, Response, Ui};

#[derive(Serialize)]
struct IndexPage {
    todos: Vec<Todo>,
}

async fn index(ctx: Context) -> Response {
    let todos = load_todos().await;
    ctx.page("Todos/Index", IndexPage { todos })
}

App::new()
    .configure()
    .with_ui(Ui::new().title("Todos"))
    .with_router(|router| {
        router.get("/", index);
    });
```

```svelte
<!-- frontend/src/pages/Todos/Index.svelte -->
<script>
  let { todos } = $props()
</script>

{#each todos as todo (todo.id)}
  <p>{todo.title}</p>
{/each}
```

The first visit gets a whole HTML document. After that, the client asks for pages
as JSON and swaps them in.

## Forms

After a form is submitted, redirect with `ui::redirect`, which sends a `303`:

```rust,ignore
use vito::{Context, Request, Response, Result, Validate, ui};

#[derive(Request, Validate)]
struct NewTodo {
    #[request(from = Body)]
    #[validate(min = 3, max = 100)]
    title: String,
}

async fn create(ctx: Context) -> Result<Response> {
    let input: NewTodo = ctx.validate()?;
    save_todo(input.title).await?;
    Ok(ui::redirect("/"))
}
```

When validation fails, the client is sent back to the page it came from, and that
page gets the errors in its `errors` prop, which `useForm` reads:

```svelte
<script>
  import { useForm } from '@inertiajs/svelte'

  const form = useForm({ title: '' })

  function add(event) {
    event.preventDefault()
    form.post('/todos', { onSuccess: () => form.reset() })
  }
</script>

<form onsubmit={add}>
  <input bind:value={form.title} />
  {#if form.errors.title}<p>Title {form.errors.title}.</p>{/if}
  <button disabled={form.processing}>Add</button>
</form>
```

Each field gets its first message. The errors travel in a cookie, `vito_errors`,
that the next page reads and removes. Requests that do not come from the Inertia
client, such as `curl`, still get the usual `422` JSON response.

## The frontend project

Put a Vite project next to your crate, for example in `frontend/`:

```sh
npm create vite@latest frontend -- --template svelte
cd frontend
npm install @inertiajs/svelte
```

Then build with a manifest, starting from your entry script instead of
`index.html`:

```js
// frontend/vite.config.js
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [svelte()],
  server: { port: 5173, strictPort: true, origin: 'http://localhost:5173' },
  build: {
    manifest: true,
    rolldownOptions: { input: 'src/main.js' },
  },
})
```

```js
// frontend/src/main.js
import { createInertiaApp } from '@inertiajs/svelte'

createInertiaApp({
  resolve: (name) => {
    const pages = import.meta.glob('./pages/**/*.svelte', { eager: true })
    return pages[`./pages/${name}.svelte`]
  },
})
```

The Vite template's `index.html` and `App.svelte` are not used; vito renders the
HTML.

## Development

Run the Vite dev server, and point vito at it with `VITE_DEV_SERVER`, in the
environment or in `.env`:

```sh
cd frontend && npm run dev
VITE_DEV_SERVER=http://localhost:5173 cargo run
```

Svelte changes then show up without reloading the page.

## Production

Build the frontend, and put its `dist` folder next to the binary:

```sh
(cd frontend && npm run build)
cargo build --release
cp -r frontend/dist target/release/
```

```
my-app
dist/
  .vite/manifest.json
  assets/main-DD-dbSun.js
  ...
```

vito reads the manifest when it starts, and `run()` returns an error if it is
missing. Files in `dist/assets` are served with a cache lifetime of a year, since
their names change with their contents. Other files in `dist`, such as those from
Vite's `public` folder, are served at their paths.

When a new build is deployed, open pages notice that the version changed and load
the next page in full.

## Settings

| `Ui` method       | Default        | Description                                                         |
| ----------------- | -------------- | ------------------------------------------------------------------- |
| `title(text)`     | empty          | The `<title>` of the default template                               |
| `entry(path)`     | `src/main.js`  | The entry script, as in `build.rolldownOptions.input`               |
| `dist_dir(path)`  | `dist`         | The build output. A relative path is relative to the binary         |
| `template(html)`  | built in       | Your own HTML, with `%vito.head%`, `%vito.body%` and `%vito.title%` |

## What is not supported yet

Of the Inertia protocol, vito-ui supports page visits, partial reloads
(`only` and `except`), asset versioning, redirects and validation errors. These
are not supported yet: lazy, deferred, merged and once props, error bags, history
encryption, and server-side rendering.

## License

[MIT](LICENSE)
