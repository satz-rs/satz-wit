# Changelog

## Unreleased

## [0.2.0](https://github.com/satz-rs/satz-wit/compare/v0.1.0...v0.2.0) - 2026-12-31

### Features

- *(wit)* expose the packaged interface as a Rust constant ([#6](https://github.com/satz-rs/satz-wit/pull/6))

- Expose the packaged interface as `satz_wit::PLUGIN_WIT` with any feature set.

## [0.1.0](https://github.com/satz-rs/satz-wit/releases/tag/v0.1.0) - 2026-12-31

### Features

- *(wit)* extract standalone Satz plugin bindings and contract

### Other changes

- *(release)* publish the signed WIT interface and verify the Rust crate
- *(api)* document plugin contracts and test Rust examples
- *(release)* automate signed WIT releases and crates.io publication
- *(release)* preview Git-only Rust releases with Node.js
- *(wit)* explain Git dependencies and optional registry distribution

- Extracted the Rust crate, binding generator and portable guest example from Satz.
- The initial crate version is `0.1.0`. It implements `satz:plugin@0.3.0`.
- Included both license texts and preserved the [original attribution](README.md).
