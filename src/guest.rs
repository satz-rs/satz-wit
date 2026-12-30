use super::{bindings, metadata};

impl From<String> for PluginError {
    fn from(message: String) -> Self {
        Self::InvalidInput(message)
    }
}
impl From<&str> for PluginError {
    fn from(message: &str) -> Self {
        Self::InvalidInput(message.into())
    }
}
impl From<PluginError> for bindings::Problem {
    fn from(error: PluginError) -> Self {
        let code = match &error {
            PluginError::Coded(code, _) => *code,
            _ => "plugin_error",
        };
        Self {
            code: code.into(),
            message: error.to_string(),
        }
    }
}
impl bindings::Reply {
    /// Returns `output` with an empty list of used resources.
    ///
    /// If the operation read packaged files, add their paths to
    /// [`used_resources`](Self::used_resources) before returning the reply.
    pub fn new(output: bindings::Output) -> Self {
        Self {
            output,
            used_resources: Vec::new(),
        }
    }
}
/// Decodes an operation's settings into an owned Rust type.
///
/// Pass [`Operation::settings`](crate::bindings::Operation::settings) as
/// `grant`. The binding must request settings. Use Serde attributes on
/// `T` to define defaults and decide whether to reject unknown keys.
///
/// # Errors
///
/// An absent grant returns [`PluginError::InvalidInput`]. Malformed metadata
/// and schema mismatches return [`PluginError::Coded`] with code
/// `invalid_settings`. The diagnostic omits the supplied values.
///
/// # Examples
///
/// ```
/// use satz_wit::{PluginError, metadata, settings};
///
/// #[derive(serde::Deserialize)]
/// struct Options {
///     title: String,
///     #[serde(default)]
///     draft: bool,
/// }
///
/// let grant = metadata::encode(serde_json::json!({"title": "Quick start"}))?;
/// let options: Options = settings(Some(grant))?;
/// assert_eq!(options.title, "Quick start");
/// assert!(!options.draft);
///
/// let bad = metadata::encode(serde_json::json!({"title": 42}))?;
/// assert!(matches!(
///     settings::<Options>(Some(bad)),
///     Err(PluginError::Coded("invalid_settings", _))
/// ));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn settings<T: serde::de::DeserializeOwned>(
    grant: Option<bindings::Metadata>,
) -> Result<T, PluginError> {
    metadata::deserialize(grant.ok_or("missing settings")?).map_err(|_| {
        PluginError::Coded(
            "invalid_settings",
            "settings do not match the plugin schema".into(),
        )
    })
}

impl bindings::Operation {
    /// Returns true only for a granted empty object.
    ///
    /// A missing grant, an empty node list and a null value all return false.
    pub fn has_empty_settings(&self) -> bool {
        matches!(self.settings.as_deref(), Some([bindings::Node::Object(keys)]) if keys.is_empty())
    }
}

/// A guest failure that [`crate::exports!`] converts to a [`crate::bindings::Problem`].
///
/// The message reaches the host. Describe the affected field and how to
/// correct it without including private values.
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    /// Reports invalid input with code `plugin_error`. Converting a string
    /// into a plugin error selects this variant.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Preserves the supplied static code and human-readable message.
    #[error("{1}")]
    Coded(&'static str, String),
}

/// Implements [`crate::bindings::Guest`] for a plugin type and exports its operations.
///
/// Pass the name of a type with an `execute` function like the one below.
/// On Wasm the generated wrappers expose the names declared in `build.rs`.
/// Use [`crate::embed_manifest!`] once in the plugin crate to include that
/// declaration. Native tests can call the same handler through the guest trait.
///
/// # Examples
///
/// A `parse-document` hook replaces a marker before Satz parses the page.
///
/// ```
/// use satz_wit::bindings::{Document, Guest, Input, Operation, Output, Reply, Transformed};
/// use satz_wit::PluginError;
///
/// struct Replace;
///
/// impl Replace {
///     fn execute(call: Operation) -> Result<Reply, PluginError> {
///         let Input::Transform(doc) = call.input else {
///             return Err("document required".into());
///         };
///         Ok(Reply::new(Output::Document(Transformed {
///             text: doc.text.replace("TODO", "DONE"),
///             diagnostics: vec![],
///         })))
///     }
/// }
///
/// satz_wit::exports!(Replace);
///
/// let reply = Replace::run(Operation {
///     request_id: "ab".repeat(32),
///     settings: None,
///     resources: None,
///     input: Input::Transform(Document {
///         path: "page.md".into(),
///         text: "TODO: write".into(),
///     }),
/// })?;
/// let Output::Document(doc) = reply.output else {
///     return Err("expected a document".into());
/// };
/// assert_eq!(doc.text, "DONE: write");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[macro_export]
macro_rules! exports {
    ($plugin:ident) => {
        impl $crate::bindings::Guest for $plugin {
            fn run(
                call: $crate::bindings::Operation,
            ) -> Result<$crate::bindings::Reply, $crate::bindings::Problem> {
                Self::execute(call).map_err(Into::into)
            }
        }
        $crate::export_capabilities!($plugin);
    };
}

/// Exports the named operations for a type that already implements [`crate::bindings::Guest`].
///
/// Pass the guest type name. A native build checks its `run` signature.
/// A Wasm build includes `OUT_DIR/satz-exports.rs` generated by the build
/// script. [`crate::exports!`] already invokes this macro for an `execute` handler.
#[macro_export]
macro_rules! export_capabilities {
    // Check the entry point signature when compiling the plugin for native tests.
    (@native $plugin:ident) => {
        #[cfg(not(target_arch = "wasm32"))]
        const _: fn($crate::bindings::Operation) -> Result<$crate::bindings::Reply, $crate::bindings::Problem> = <$plugin as $crate::bindings::Guest>::run;
    };
    ($plugin:ident) => {
        $crate::export_capabilities!(@native $plugin);
        $crate::export_capabilities!(@typed $plugin);
    };
    // Dedicated worlds implement their own generated Guest traits.
    (@typed $plugin:ident) => {
        #[cfg(target_arch = "wasm32")]
        type SatzGuest = $plugin;
        #[cfg(target_arch = "wasm32")]
        include!(concat!(env!("OUT_DIR"), "/satz-exports.rs"));
    };
}

/// Embeds `OUT_DIR/satz.plugin` in the Wasm custom section named `satz.plugin`.
///
/// Call `satz_wit::embed_manifest!()` once at module scope after configuring
/// the builder in `build.rs`. Compilation fails if the declaration is missing.
#[macro_export]
macro_rules! embed_manifest {
    () => {
        #[used]
        #[unsafe(link_section = "satz.plugin")]
        static SATZ_PLUGIN: [u8; include_bytes!(concat!(env!("OUT_DIR"), "/satz.plugin")).len()] =
            *include_bytes!(concat!(env!("OUT_DIR"), "/satz.plugin"));
    };
}

/// Exports one named WIT entry point without a generated wrapper file.
///
/// Pass the guest type and an export string literal, for example
/// `satz_wit::export_raw!(Replace, "parse-document")`. Implement the
/// matching guest trait first. Diagram, layout, component and style
/// exports have dedicated traits in [`crate::bindings`].
/// Use `satz plugins package` to add the declaration to the compiled module.
#[macro_export]
macro_rules! export_raw {
    ($guest:ident, "describe-diagram") => {
        $crate::bindings::diagram::export!($guest with_types_in $crate::bindings::diagram);
    };
    ($guest:ident, "supply-layout") => {
        $crate::bindings::layout::export!($guest with_types_in $crate::bindings::layout);
    };
    ($guest:ident, "supply-components") => {
        $crate::bindings::components::export!($guest with_types_in $crate::bindings::components);
    };
    ($guest:ident, "supply-styles") => {
        $crate::bindings::styles::export!($guest with_types_in $crate::bindings::styles);
    };
    ($guest:ident, $name:tt) => {
        $crate::__satz_capability!($name, $guest);
    };
}

#[test]
fn granted_settings_and_diagnostics() {
    let grant = Some(vec![bindings::Node::Text("private".into())]);
    let problem: bindings::Problem = settings::<bool>(grant).expect_err("wrong type").into();
    assert_eq!(problem.code, "invalid_settings");
    assert!(!problem.message.contains("private"));
    assert!(settings::<String>(None).is_err());
    let grant = Some(vec![bindings::Node::Boolean(true)]);
    assert!(settings::<bool>(grant).expect("valid boolean"));
}
