default:
    @just --list

# Check Rust style and lints
check:
    cargo fmt --all --check
    cargo clippy --locked --all-features --all-targets -- -D warnings

# Test the library, build the Wasm guest and verify the bindings
test: check
    cargo test --locked --lib
    cargo test --locked --lib --no-default-features --features build
    cargo test --locked --lib --all-features
    cargo test --locked --manifest-path example/Cargo.toml
    cargo build --locked --release --target wasm32-unknown-unknown --manifest-path example/Cargo.toml
    cargo run --locked --manifest-path generate/Cargo.toml -- --check
