//! Optional native support for producing a self-describing Wasm file.
//! These helpers do not participate in guest execution or host admission.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A file shipped alongside the plugin. Only its inventory goes in the module.
#[derive(Serialize)]
pub struct Resource<'a> {
    pub path: &'a str,
    pub media_type: &'a str,
    pub size: usize,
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

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub operation: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub settings: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resources: bool,
}

/// Names and default diagnostic labels for the WIT entry points.
macro_rules! capabilities {
    ($($method:ident => ($export:literal, $label:literal)),* $(,)?) => {
        $(pub fn $method(self) -> Self {
            self.bind($export, $label, Vec::new())
        })*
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

/// Build one declaration and its matching WIT exports. Route modifiers
/// apply to the immediately preceding capability.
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
        layout => ("supply-layout", "supply_layout"),
        components => ("supply-components", "supply_components"),
        styles => ("supply-styles", "supply_styles"),
        theme => ("supply-theme", "supply_theme"),
        source_document => ("source-document", "source_document"),
        parse_document => ("parse-document", "transform_document"),
        asset => ("transform-asset", "transform_asset"),
        index_pages => ("index-pages", "build_search"),
        index_site => ("index-site", "index_site"),
        check_site => ("check-site", "check_site"),
    }
    pub fn code_block(self, languages: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.bind(
            "compose-code-block",
            "compose_code_block",
            languages.into_iter().map(Into::into).collect(),
        )
    }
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
    pub fn named(self, operation: impl Into<String>) -> Self {
        self.modify(|r| r.operation = operation.into())
    }
    pub fn settings(self) -> Self {
        self.modify(|r| r.settings = true)
    }
    pub fn resources(self) -> Self {
        self.modify(|r| r.resources = true)
    }
    pub fn metadata(mut self, meta: &serde_json::Value) -> Self {
        self.meta = Some(meta.clone());
        self
    }
    pub fn resource(self, path: &str) -> Self {
        self.resource_from(path, path)
    }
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

    /// Encode the same custom section for a precompiled adapter. Callers supply
    /// snapshots of declared files, independent of Cargo and the filesystem.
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
