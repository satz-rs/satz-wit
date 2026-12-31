# Interface design

[plugin.wit](plugin.wit) defines the language-neutral contract. Its
`satz:plugin@0.3.0` identifier evolves independently of the Cargo version.
A Rust-only fix can leave the WIT world unchanged.

- The default `bindings` feature exposes the guest interface. The `build`
  feature lets build scripts embed declarations without the guest bindings.
- Hosts and tools can read the packaged interface through
  `satz_wit::PLUGIN_WIT` with `default-features = false`. Cargo tracks
  changes to the included file when rebuilding the crate.
- The generator owns `src/bindings.rs`. Edit the WIT source deliberately,
  follow the [regeneration steps](CONTRIBUTING.md) and review the resulting diff.
- Keep host policy outside the crate. Test a new export with a guest built
  from the packaged crate and compare the packaged WIT with the standalone file.

A change to the meaning of an existing field can break a guest even when
the interface parses. Document compatibility and migration in the review.
