default:
    @just --list

# Check formatting, lints and the public API for each supported feature set
lint:
    cargo fmt --all --check
    cargo clippy --locked --all-features --all-targets -- -D warnings
    cargo rustdoc --locked --lib --no-default-features -- -D warnings -D missing-docs
    cargo rustdoc --locked --lib -- -D warnings -D missing-docs
    cargo rustdoc --locked --lib --no-default-features --features build -- -D warnings -D missing-docs
    cargo rustdoc --locked --lib --all-features -- -D warnings -D missing-docs

# Test the library, build the Wasm guest and verify the bindings
test:
    cargo test --locked --lib
    cargo test --locked --lib --no-default-features --features build
    cargo test --locked --lib --all-features
    cargo test --locked --doc --all-features
    cargo test --locked --manifest-path example/Cargo.toml
    cargo build --locked --release --target wasm32-unknown-unknown --manifest-path example/Cargo.toml
    cargo run --locked --manifest-path generate/Cargo.toml -- --check
