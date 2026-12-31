# satz-wit

Build WebAssembly plugins for Satz, a static site generator. WebAssembly
Interface Types (WIT) describe the data and operations that Satz and a plugin
share. Use the [Rust bindings](src/lib.rs) or generate bindings for another
language from [plugin.wit](plugin.wit). Each [GitHub release](https://github.com/satz-rs/satz-wit/releases)
provides the standalone interface and its [Cosign signature](CONTRIBUTING.md#verify-a-release).
Rust users can get the bindings from [crates.io](https://crates.io/crates/satz-wit).

## Build your first plugin

The `satz-hook-example` plugin replaces text before Satz parses a document.
Its test turns `TODO: write` into `DONE: write` with two settings, `find` and
`replace`. The source file stays unchanged.

Install rustup. It uses the checkout’s `rust-toolchain.toml` to select
the Rust compiler and Wasm target. From the repository root, run

```sh
cargo test --locked -p satz-hook-example
cargo build --locked --release --target wasm32-unknown-unknown -p satz-hook-example
```

Cargo writes the plugin to
`target/wasm32-unknown-unknown/release/satz_hook_example.wasm`.

## Try it on a site

Use a compatible Satz CLI and a site that already builds with its installed
layout and styles. Set `site` to that project’s path. Copy the module to a
fresh file because Cargo can hard-link build outputs.

```sh
site=../my-site
tmp=$(mktemp -d)
cp target/wasm32-unknown-unknown/release/satz_hook_example.wasm "$tmp/hook.wasm"
satz --project "$site" plugins install --local "$tmp/hook.wasm"
```

Keep the existing layout and style selections. Add this entry to the
`plugins` list in the site’s `satz.toml`. Replace `<installed-version>` with
the exact version after `satz-hook-example@` in the install output.
You can also find it with `satz --project "$site" plugins list`.

```toml
[[plugins]]
tag = "installed_source"
value.key.tag = "local"
value.key.value = { name = "satz-hook-example", version = "<installed-version>" }
value.settings = { find = "TODO", replace = "DONE" }
```

Put `TODO: write` in a page and run `satz --project "$site" build`.
The rendered page should say `DONE: write`.

## How the example works

1. `example/build.rs` declares `parse-document` and requests settings and
   resources for that operation. In `example/src/lib.rs`, `embed_manifest!`
   embeds the declaration. Satz passes the grants to the matching export.
2. `Replace::execute` reads the settings, matches `Input::Transform` and
   returns an `Output::Document` with every match replaced.
3. `satz_wit::exports!(Replace)` connects that handler to the named
   `parse-document` export.

For your own Rust plugin, follow `example/Cargo.toml`. Use the default
`bindings` feature for the Wasm guest. For the native build script, add
`satz-wit` under `[build-dependencies]` with `default-features = false` and
`features = ["build"]`.

The crate version in [Cargo.toml](Cargo.toml) and the WIT contract version
in [plugin.wit](plugin.wit) evolve independently. Choose a contract version
your host supports.

Run `cargo doc --locked --no-deps --all-features --open` to browse the
local API reference. Published versions have [API docs on docs.rs](https://docs.rs/satz-wit/).

## Community and license

See `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and `SECURITY.md` in the
source repository. Nelson Silva and the Satz contributors created the
original interface. Copyright © 2026 Nelson Silva. Choose the
[MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE).
