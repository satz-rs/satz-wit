use satz_wit::build::Plugin;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Plugin::builder(env!("CARGO_PKG_NAME"))
        .parse_document()
        .settings()
        .resources()
        .build()
}
