//! Produce guest bindings without compiling a procedural macro in each plugin.
use std::{error::Error, fs, path::Path, process::Command};
use wit_bindgen_core::{Files, WorldGenerator, wit_parser::Resolve};

fn main() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve.push_path(root.join("plugin.wit"))?;
    let world = resolve.select_world(&[pkg], Some("plugin"))?;
    let mut files = Files::default();
    wit_bindgen_rust::Opts {
        pub_export_macro: true,
        additional_derive_attributes: vec!["serde::Serialize".into(), "serde::Deserialize".into()],
        ..Default::default()
    }
    .build()
    .generate(&mut resolve, world, &mut files)?;
    let (_, generated) = files
        .iter()
        .find(|(name, _)| *name == "plugin.rs")
        .ok_or("missing generated plugin module")?;
    let expected = root.join("src/bindings.rs");
    let check = std::env::args().nth(1).as_deref() == Some("--check");
    let temporary;
    let path = if check {
        temporary = std::env::current_exe()?.with_extension(format!("{}.rs", std::process::id()));
        &temporary
    } else {
        &expected
    };
    let mut source = checked_bindings(std::str::from_utf8(generated)?, "plugin");
    // One named world per capability. The generated bridge owns the ABI,
    // including post-return cleanup. Only the exported symbol varies.
    source.push_str("\n#[doc(hidden)]\n#[macro_export]\nmacro_rules! __satz_capability {\n");
    for (name, id) in &resolve.packages[pkg].worlds {
        if *id == world
            || matches!(
                name.as_str(),
                "incremental-index" | "layout" | "styles" | "components" | "diagram"
            )
        {
            continue;
        }
        let bytes = wit_component::metadata::encode(
            &resolve,
            *id,
            wit_component::StringEncoding::UTF8,
            None,
        )?;
        let size = bytes.len();
        source.push_str(&format!(
            r#"
            ("{name}", $guest:ty) => {{ const _: () = {{
                #[unsafe(export_name = "{name}")]
                unsafe extern "C" fn invoke(ptr: *mut u8) -> *mut u8 {{
                    unsafe {{ $crate::bindings::_export_run_cabi::<$guest>(ptr) }}
                }}
                #[unsafe(export_name = "cabi_post_{name}")]
                unsafe extern "C" fn cleanup(ptr: *mut u8) {{
                    unsafe {{ $crate::bindings::__post_return_run::<$guest>(ptr) }}
                }}
                #[used]
                #[unsafe(link_section = "component-type:satz:{name}")]
                static WORLD: [u8; {size}] = {bytes:?};
            }}; }};
        "#
        ));
    }
    source.push_str("}\n");
    for (world_name, module) in [
        ("incremental-index", "incremental"),
        ("layout", "layout"),
        ("styles", "styles"),
        ("components", "components"),
        ("diagram", "diagram"),
    ] {
        let id = resolve.select_world(&[pkg], Some(world_name))?;
        let mut extra = Files::default();
        wit_bindgen_rust::Opts {
            pub_export_macro: true,
            ..Default::default()
        }
        .build()
        .generate(&mut resolve, id, &mut extra)?;
        let (_, generated) = extra.iter().next().ok_or("missing guest bindings")?;
        let docs = resolve.worlds[id]
            .docs
            .contents
            .as_deref()
            .ok_or("missing WIT world documentation")?;
        source.push('\n');
        for line in docs.lines() {
            source.push_str(&format!("/// {line}\n"));
        }
        source.push_str(&format!("pub mod {module} {{\n"));
        source.push_str(&checked_bindings(
            std::str::from_utf8(generated)?,
            world_name,
        ));
        source.push_str("\n}\n");
    }
    fs::write(path, source)?;
    if !Command::new("rustfmt")
        .args(["--edition", "2024"])
        .arg(path)
        .status()?
        .success()
    {
        return Err("rustfmt failed".into());
    }
    if check {
        let generated = fs::read(path)?;
        fs::remove_file(path)?;
        if generated != fs::read(expected)? {
            return Err(
                "stale bindings: run cargo run --locked --manifest-path generate/Cargo.toml".into(),
            );
        }
    }
    Ok(())
}

fn checked_bindings(source: &str, world: &str) -> String {
    // wit-bindgen carries WIT item docs through, but creates these Rust-only
    // traits, package namespaces and aliases without a corresponding WIT item.
    let mut documented = String::with_capacity(source.len());
    for line in source.lines() {
        let item = line.trim_start();
        if item.starts_with("pub trait Guest {") {
            documented.push_str(&format!(
                "/// Implement this trait to export the `{world}` world.\n"
            ));
        } else if item.starts_with("pub mod satz {") {
            documented.push_str("/// WIT namespace containing the Satz plugin package.\n");
        } else if item.starts_with("pub mod plugin {") {
            documented.push_str("/// Shared interfaces from the `satz:plugin` package.\n");
        } else if item.starts_with("pub type Context =") {
            documented
                .push_str("/// Settings and package files granted to this appearance export.\n");
        } else if item.starts_with("pub type File =") {
            documented
                .push_str("/// A package resource or output asset with its content digest.\n");
        } else if item.starts_with("pub type Problem =") {
            documented.push_str("/// A failure reported by this appearance export.\n");
        }
        documented.push_str(line);
        documented.push('\n');
    }
    // Preserve the generated ABI checks and give failures useful context.
    documented
        .replace(
            "String::from_utf8(bytes).unwrap()",
            r#"String::from_utf8(bytes).expect("canonical ABI string must be UTF-8")"#,
        )
        .replace(
            ".unwrap();",
            r#".expect("canonical ABI allocation layout must fit");"#,
        )
}
