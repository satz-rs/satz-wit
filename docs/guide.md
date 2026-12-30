# Using satz-wit

Rust bindings and build helpers for the language-neutral Satz plugin interface.

The crate version starts at 0.1.0. Other languages can generate bindings directly from the [WIT file](../plugin.wit) for `satz:plugin@0.3.0`. Use a Rust toolchain supporting edition 2024.

Run `node --test tests/release.test.mjs` from the repository root with Git, tar and Node.js 24.
Node is only needed for maintainer checks and release previews.
Before publication confirm the destination, owners and release rights, including the original MIT notice missing from the source checkout. No release is uploaded automatically.

## Build a document plugin

Install the `wasm32-unknown-unknown` target and rustfmt. Prepare dependencies
with `cargo fetch --locked` in the root, `generate` and `example`. From the
root run the example in `example/src/lib.rs` and build its Wasm module.

```sh
cargo test --locked --manifest-path example/Cargo.toml
cargo build --release --locked --target wasm32-unknown-unknown --manifest-path example/Cargo.toml
cargo run --locked --manifest-path generate/Cargo.toml -- --check
cargo publish --dry-run --locked
```

Copy `example/target/wasm32-unknown-unknown/release/satz_hook_example.wasm`
to a new regular file, then use `satz plugins install --local FILE` in a project. Select
`satz-hook-example` at 0.1.0 and set its `find` and `replace` strings.
Its `parse-document` export transforms each matching document before parsing.
Use `cargo run --locked --manifest-path generate/Cargo.toml` after intentional
interface changes. Review generated differences before committing. A Rust fix
alone leaves the interface version unchanged.

For installation without a registry, unpack the verified crate and copy the
example directory beside its src directory. The relative dependency resolves
to the unpacked crate. The release includes the crate and an identical
standalone plugin.wit file. Verify their bytes with `cmp`.

## Prepare a local release

Work in a clean checkout with full Git history. Use Conventional Commits and
commit the matching manifest and lock versions before packaging. The first
release is v0.1.0. Since the last reachable release tag, a fix increments
patch, a feature (`feat`) minor, and `!` or a `BREAKING CHANGE:` footer
major. Apply only the largest increase. Documentation alone creates no
release. Check the preview and create files in a new ignored directory.

```sh
node release.mjs
node release.mjs --out target/delivery
```

Record `target/delivery/release.json` independently for review. It names the intended tag,
source commit, release notes, artifact paths and SHA-256 digests. Check the
files with `sha256sum` before using them. A candidate still requires host
compatibility checks before adoption. To update or roll back, reselect the
exact reviewed version, commit and digests, test on today's host in a fresh
project and replace the old selection as a single reviewed revision. Never
move an existing tag. These commands create no tags or remote releases.

## Verification boundaries

The publication dry run reads the registry index and aborts before upload.
Library coverage reports both the full tree and handwritten sources. The
80% line threshold applies to handwritten code. The only excluded file in
that second report is generated `src/bindings.rs`, whose Wasm ABI glue is
checked by regeneration and building the example against the packaged crate.
Require the host to execute the guest and verify the transformed document
and bad settings diagnostics before adopting any new release.

## Distribution

The repository's `release-plz.toml` uses Git history for
release pull requests and drafts a GitHub Release after merge. Registry
publication is disabled. Check the proposed version against `node release.mjs`
before merging, especially for breaking changes before 1.0. The local rule
always requires a major bump for those changes. Hosted jobs are separate.


The intended public channel is GitHub Releases with keyless Cosign signatures.
These local previews are unsigned. The SHA-256 inventory only checks integrity
when compared with independently reviewed expectations. Confirm the repository,
release owners and signing identity before enabling hosted releases.

A crates.io publication is optional. To use a reviewed Git revision now, set
`ORIGIN` to the trusted Git URL (or a local `file://` URL) and `COMMIT` to the
full approved commit ID. From the Rust guest directory run

```sh
cargo add satz-wit --git "$ORIGIN" --rev "$COMMIT"
cargo add satz-wit --build --git "$ORIGIN" --rev "$COMMIT" --no-default-features --features build
```

The second command is for guests that embed declarations from a build script.
Commit the guest's Cargo.lock and run `cargo fetch --locked` before using
`cargo build --locked --offline --target wasm32-unknown-unknown`.
