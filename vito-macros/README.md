# vito-macros

Macros for [Vito](https://github.com/zerotrait/vito), a small, friendly web
framework for Rust.

**Don't depend on this crate directly.** The macros are re-exported by `vito`,
and the code they generate needs it:

```rust,ignore
use vito::{Request, Validate};

#[derive(Request, Validate)]
struct GreetingRequest {
    #[request(from = Query, default = "World")]
    #[validate(min = 3, max = 50)]
    name: String,
}
```

| Macro      | Description                                                 |
| ---------- | ----------------------------------------------------------- |
| `Request`  | Reads a struct's fields from the query, headers or body.    |
| `Validate` | Checks a struct's fields against `min` and `max` rules.     |
| `RequestSchema` | Describes a request struct in the API docs.            |
| `#[openapi]` | Adds a handler to the API docs.                           |

The derives work on structs with named fields. See the
[Vito README](https://github.com/zerotrait/vito#validation) for all options.
`RequestSchema` and `#[openapi]` need the `openapi` feature of `vito`. See the
[vito-openapi README](https://github.com/zerotrait/vito/tree/main/vito-openapi).

## License

MIT
