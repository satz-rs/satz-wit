//! Declare a plugin's named WIT exports and the files it ships.
//!
//! Enable `build` for the native build script. Start with [`Plugin::builder`],
//! select a capability such as [`Plugin::parse_document`], then call
//! [`Plugin::build`] to generate the declaration and Rust export wrappers.
//! For an existing Wasm adapter, [`Plugin::encode_snapshots`] produces just
//! the declaration from in-memory inputs.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A package file's inventory entry in the `satz.plugin` declaration.
///
/// Ship the file alongside the module. Its bytes supply the size and digest.
#[derive(Serialize)]
pub struct Resource<'a> {
    /// Path within the plugin's resources, using forward slashes.
    pub path: &'a str,
    /// MIME type inferred from the package extension, defaulting to `application/octet-stream`.
    pub media_type: &'a str,
    /// Length of the file in bytes.
    pub size: usize,
    /// SHA-256 digest of the bytes as lowercase hexadecimal.
    pub sha256: String,
}

#[derive(Serialize)]
struct Declaration<'a> {
    identity: Identity<'a>,
    host_range: &'a str,
    bindings: std::collections::BTreeMap<&'static str, Binding>,
    resources: &'a [Resource<'a>],
    #[serde(skip_serializing_if = "Option::is_none")]
    meta: Option<&'a serde_json::Value>,
}

#[derive(Serialize)]
struct Identity<'a> {
    name: &'a str,
    version: String,
    interface: Interface,
}

#[derive(Serialize)]
struct Interface {
    major: u32,
    minor: u32,
    requires: &'static [&'static str],
}

/// The declaration for one named WIT export.
///
/// The declaration maps each export name to a binding. Omitting `claims`,
/// `settings` or `resources` during deserialization uses their defaults.
/// Unknown fields are rejected.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    /// Unique label for diagnostics. See [`Plugin::named`].
    pub operation: String,
    /// Claimed code block languages. Defaults to an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<String>,
    /// Whether this operation requests the site's plugin settings. Defaults to false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub settings: bool,
    /// Whether this operation requests packaged files. Defaults to false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resources: bool,
}

/// Names and default diagnostic labels for the WIT entry points.
macro_rules! capabilities {
    ($($method:ident => ($export:literal, $label:literal, $summary:literal)),* $(,)?) => {
        $(
        #[doc = concat!($summary, "\n\nRegisters `", $export, "` with the default operation label `", $label, "`.")]
        pub fn $method(self) -> Self {
            self.bind($export, $label, Vec::new())
        })*

        /// Selects a capability by its exact WIT export name.
        ///
        /// Pass claimed languages for `compose-code-block` and `describe-diagram`,
        /// and an empty vector for all other capabilities.
        ///
        /// # Errors
        ///
        /// Returns an error for an unknown export or languages on a capability
        /// that takes none. Finalizing the declaration checks for missing or
        /// duplicate language claims.
        pub fn for_export(self, export: &str, languages: Vec<String>) -> Result<Self, String> {
            if export == "compose-code-block" {
                return Ok(self.code_block(languages));
            }
            if export == "describe-diagram" {return Ok(self.diagram(languages));}
            if !languages.is_empty() {
                return Err("only a code block binding accepts languages".into());
            }
            match export {
                $($export => Ok(self.$method()),)*
                _ => Err(format!("unknown WIT export {export}")),
            }
        }
    };
}

/// Builds the declaration and matching WIT exports for one plugin.
///
/// Each capability starts a new [`Binding`]. [`Self::named`], [`Self::settings`]
/// and [`Self::resources`] modify only the most recent binding. Each export
/// and operation label must be unique. Select at most one search provider
/// from [`Self::index_pages`] and [`Self::index_site`].
///
/// # Examples
///
/// This document hook receives settings. The asset operation receives
/// neither settings nor resource bytes.
///
/// ```
/// use satz_wit::build::Plugin;
///
/// let plugin = Plugin::builder("editor")
///     .parse_document().settings()
///     .asset();
/// let section = plugin.encode_snapshots("1.0.0".into(), &Default::default())?;
/// let manifest: serde_json::Value = serde_json::from_slice(&section)?;
/// assert_eq!(manifest["bindings"]["parse-document"]["settings"], true);
/// assert!(manifest["bindings"]["transform-asset"].get("settings").is_none());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub struct Plugin {
    name: String,
    host_range: String,
    routes: Vec<(&'static str, Binding)>,
    files: Vec<(String, String)>,
    meta: Option<serde_json::Value>,
    invalid: bool,
}

impl Plugin {
    /// Starts a declaration with the supplied package name and no capabilities or files.
    ///
    /// The default host range is `[0.1.0,1.0.0)`. Supply the plugin version
    /// through Cargo or [`Self::encode_snapshots`].
    pub fn builder(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            host_range: "[0.1.0,1.0.0)".into(),
            routes: vec![],
            files: vec![],
            meta: None,
            invalid: false,
        }
    }
    /// Sets the supported Satz versions as a half-open interval `[min,max)`.
    ///
    /// The builder records the string verbatim. The host checks compatibility.
    pub fn host_range(mut self, range: impl Into<String>) -> Self {
        self.host_range = range.into();
        self
    }
    fn bind(mut self, export: &'static str, operation: &str, claims: Vec<String>) -> Self {
        self.routes.push((
            export,
            Binding {
                operation: operation.into(),
                claims,
                settings: false,
                resources: false,
            },
        ));
        self
    }
    capabilities! {
        layout => ("supply-layout", "supply_layout", "Supplies page templates and structural assets."),
        components => ("supply-components", "supply_components", "Supplies reusable templates and their assets."),
        styles => ("supply-styles", "supply_styles", "Supplies stylesheets, fonts and images."),
        theme => ("supply-theme", "supply_theme", "Supplies a combined theme of templates and assets."),
        source_document => ("source-document", "source_document", "Rewrites document source before parse hooks run."),
        parse_document => ("parse-document", "transform_document", "Transforms document text before the built-in parser runs."),
        asset => ("transform-asset", "transform_asset", "Transforms an asset's bytes and media type."),
        index_pages => ("index-pages", "build_search", "Builds a search index from rendered pages."),
        index_site => ("index-site", "index_site", "Configures online search for the site."),
        check_site => ("check-site", "check_site", "Inspects rendered pages and assets and reports diagnostics."),
    }

    /// Registers `compose-code-block` for the given language names.
    ///
    /// A binding needs at least one nonblank language. Each claim must be
    /// unique across both code and diagram bindings, ignoring ASCII case.
    pub fn code_block(self, languages: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.bind(
            "compose-code-block",
            "compose_code_block",
            languages.into_iter().map(Into::into).collect(),
        )
    }
    /// Registers `describe-diagram` for the given diagram languages.
    ///
    /// The guest implements the dedicated diagram world. The same language
    /// claim rules apply as for [`Self::code_block`].
    pub fn diagram(self, languages: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.bind(
            "describe-diagram",
            "describe_diagram",
            languages.into_iter().map(Into::into).collect(),
        )
    }
    fn modify(mut self, change: impl FnOnce(&mut Binding)) -> Self {
        if let Some((_, route)) = self.routes.last_mut() {
            change(route);
        } else {
            self.invalid = true;
        }
        self
    }
    /// Changes the last binding's diagnostic label while keeping its WIT export name.
    ///
    /// Use a unique, nonblank label without NUL characters.
    pub fn named(self, operation: impl Into<String>) -> Self {
        self.modify(|r| r.operation = operation.into())
    }
    /// Requests plugin settings for the last binding. New bindings start without this grant.
    pub fn settings(self) -> Self {
        self.modify(|r| r.settings = true)
    }
    /// Requests packaged resources for the last binding.
    ///
    /// Register the actual files with [`Self::resource`] or pass snapshots
    /// to [`Self::encode_snapshots`].
    pub fn resources(self) -> Self {
        self.modify(|r| r.resources = true)
    }
    /// Copies `meta` into the package's optional `meta` field, replacing any previous value.
    pub fn metadata(mut self, meta: &serde_json::Value) -> Self {
        self.meta = Some(meta.clone());
        self
    }
    /// Registers a file at the same relative `path` in the crate and package.
    ///
    /// Equivalent to calling [`Self::resource_from`] with `path` for both arguments.
    pub fn resource(self, path: &str) -> Self {
        self.resource_from(path, path)
    }
    /// Inventories the file at `source` under the package path `path`.
    ///
    /// [`Self::build`] reads `source` relative to `CARGO_MANIFEST_DIR`. Use
    /// slash-separated relative paths without empty, `.` or `..` components,
    /// backslashes, colons or line breaks. Package paths must be unique.
    /// The caller ships the files and requests access with [`Self::resources`].
    pub fn resource_from(mut self, path: &str, source: &str) -> Self {
        self.files.push((path.to_owned(), source.to_owned()));
        self
    }
    fn bindings(&mut self) -> Result<BTreeMap<&'static str, Binding>, String> {
        if self.invalid || self.routes.is_empty() {
            return Err("select a capability before modifying it".into());
        }
        let mut bindings = BTreeMap::new();
        let mut labels = BTreeSet::new();
        let mut seen = BTreeSet::new();
        for (export, binding) in self.routes.drain(..) {
            if binding.operation.trim().is_empty()
                || binding.operation.contains('\0')
                || !labels.insert(binding.operation.clone())
            {
                return Err("empty or duplicate operation".into());
            }
            if matches!(export, "compose-code-block" | "describe-diagram")
                && (binding.claims.is_empty()
                    || binding.claims.iter().any(|name| {
                        name.trim().is_empty() || !seen.insert(name.to_ascii_lowercase())
                    }))
            {
                return Err("empty or duplicate code block language".into());
            }
            if bindings.insert(export, binding).is_some() {
                return Err(format!("duplicate export {export}"));
            }
        }
        if bindings.contains_key("index-site") && bindings.contains_key("index-pages") {
            return Err("only one index route can supply the site search page".into());
        }
        Ok(bindings)
    }
    /// Writes the declaration and export wrappers from a Cargo build script.
    ///
    /// Uses `CARGO_PKG_VERSION` as the plugin version. Reads registered files
    /// under `CARGO_MANIFEST_DIR` and tells Cargo to rerun when they change.
    /// The guest macros read `satz.plugin` and `satz-exports.rs` from `OUT_DIR`.
    ///
    /// # Errors
    ///
    /// Returns an error for missing capabilities, misplaced modifiers, invalid
    /// or duplicate bindings, conflicting search providers or invalid language
    /// claims. Also reports missing Cargo environment variables, invalid or
    /// duplicate resource paths, file I/O errors and serialization failures.
    pub fn build(mut self) -> Result<(), Box<dyn std::error::Error>> {
        let bindings = self.bindings()?;
        let root = std::env::var("CARGO_MANIFEST_DIR")?;
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR")?);
        let mut resources = Vec::new();
        for (path, source) in &self.files {
            if resources.iter().any(|file: &Resource| file.path == path) {
                return Err(format!("duplicate resource {path}").into());
            }
            for name in [path, source] {
                if name.contains(['\\', ':', '\r', '\n'])
                    || name.split('/').any(|p| matches!(p, "" | "." | ".."))
                {
                    return Err(format!("invalid resource path {name}").into());
                }
            }
            let bytes = std::fs::read(Path::new(&root).join(source))?;
            println!("cargo:rerun-if-changed={source}");
            resources.push(Resource::from_bytes(path, &bytes));
        }
        let wrappers: String = bindings
            .keys()
            .map(|&name| format!("satz_wit::export_raw!(SatzGuest, {name:?});\n"))
            .collect();
        let bytes = self.encode(std::env::var("CARGO_PKG_VERSION")?, bindings, &resources)?;
        std::fs::write(out.join("satz.plugin"), bytes)?;
        std::fs::write(out.join("satz-exports.rs"), wrappers)?;
        Ok(())
    }

    /// Encodes the JSON payload of the `satz.plugin` section for a precompiled adapter.
    ///
    /// Supply the plugin `version` and a map from package paths to file bytes.
    /// Validate paths before calling. The builder records each file's inventory
    /// in key order without reading the filesystem or embedding the file contents.
    ///
    /// # Errors
    ///
    /// Returns an error if file paths were registered on this builder, if the
    /// bindings violate the rules of [`Self::build`], or if encoding fails.
    ///
    /// # Examples
    ///
    /// ```
    /// use satz_wit::build::Plugin;
    /// use std::collections::BTreeMap;
    ///
    /// let css = b"body { color: teal }";
    /// let files = BTreeMap::from([("theme.css".into(), css.to_vec())]);
    /// let bytes = Plugin::builder("ocean")
    ///     .styles().resources()
    ///     .encode_snapshots("1.0.0".into(), &files)?;
    /// let manifest: serde_json::Value = serde_json::from_slice(&bytes)?;
    /// let file = &manifest["resources"][0];
    /// assert_eq!(file["media_type"], "text/css");
    /// assert_eq!(file["size"], css.len());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn encode_snapshots(
        mut self,
        version: String,
        files: &BTreeMap<String, Vec<u8>>,
    ) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        if !self.files.is_empty() {
            return Err("cannot mix file declarations with resource snapshots".into());
        }
        let resources: Vec<_> = files
            .iter()
            .map(|(path, bytes)| Resource::from_bytes(path, bytes))
            .collect();
        let bindings = self.bindings()?;
        Ok(self.encode(version, bindings, &resources)?)
    }

    fn encode(
        &self,
        version: String,
        bindings: BTreeMap<&'static str, Binding>,
        resources: &[Resource<'_>],
    ) -> serde_json::Result<Vec<u8>> {
        let declaration = Declaration {
            identity: Identity {
                name: &self.name,
                version,
                interface: Interface {
                    major: 1,
                    minor: 0,
                    requires: &[],
                },
            },
            host_range: &self.host_range,
            bindings,
            resources,
            meta: self.meta.as_ref(),
        };
        serde_json::to_vec(&declaration)
    }
}

impl<'a> Resource<'a> {
    fn from_bytes(path: &'a str, bytes: &[u8]) -> Self {
        let media_type = match path.rsplit('.').next().unwrap_or("") {
            "css" => "text/css",
            "html" => "text/html",
            "ttf" => "font/ttf",
            "woff2" => "font/woff2",
            "txt" => "text/plain",
            "js" | "mjs" => "text/javascript",
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "json" => "application/json",
            _ => "application/octet-stream",
        };
        Self {
            path,
            media_type,
            size: bytes.len(),
            sha256: format!("{:x}", Sha256::digest(bytes)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn declarations_preserve_grants_and_resource_digests() -> Result<(), Box<dyn std::error::Error>>
    {
        let plugin = Plugin::builder("example")
            .host_range("[0.1.0,1.0.0)")
            .for_export("compose-code-block", vec!["rs".into()])?
            .settings()
            .named("highlight")
            .for_export("describe-diagram", vec!["graph".into()])?
            .for_export("supply-styles", vec![])?
            .resources()
            .metadata(&json!({"description": "test"}));
        let files = BTreeMap::from([("theme.css".into(), b"body {}".to_vec())]);
        let section = plugin.encode_snapshots("1.2.3".into(), &files)?;
        let value: serde_json::Value = serde_json::from_slice(&section)?;
        assert_eq!(value["identity"]["version"], "1.2.3");
        assert_eq!(
            value["bindings"]["compose-code-block"]["operation"],
            "highlight"
        );
        assert_eq!(value["bindings"]["compose-code-block"]["settings"], true);
        assert_eq!(value["bindings"]["supply-styles"]["resources"], true);
        assert_eq!(value["resources"][0]["media_type"], "text/css");
        assert_eq!(
            value["resources"][0]["sha256"],
            format!("{:x}", Sha256::digest(b"body {}"))
        );
        Ok(())
    }

    #[test]
    fn ambiguous_bindings_are_rejected() {
        let new = || Plugin::builder("example");
        assert!(new().for_export("other", vec![]).is_err());
        assert!(new().for_export("index-pages", vec!["en".into()]).is_err());
        for plugin in [
            new().settings(),
            new().layout().layout(),
            new().styles().styles().named("second"),
            new().code_block(["rs", "RS"]),
            new().index_site().index_pages(),
            new().asset().resource("x"),
        ] {
            assert!(
                plugin
                    .encode_snapshots("1.0.0".into(), &BTreeMap::new())
                    .is_err()
            );
        }
    }
}
