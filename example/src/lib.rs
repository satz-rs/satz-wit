//! Example document operation using the generated Satz WIT bindings.
//! The host supplies the document and settings. The guest imports no services.
use satz_wit::{PluginError, bindings::*};

satz_wit::embed_manifest!();

#[derive(serde::Deserialize)]
struct Settings {
    find: Option<String>,
    #[serde(default)]
    replace: String,
}

struct Replace;

impl Replace {
    fn execute(call: Operation) -> Result<Reply, PluginError> {
        let settings: Settings = satz_wit::settings(call.settings)?;
        let Input::Transform(document) = call.input else {
            return Err("document required".into());
        };
        let find = settings
            .find
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                PluginError::Coded(
                    "invalid_settings",
                    "setting `find` must be a non-empty string".into(),
                )
            })?;
        let replace = &settings.replace;
        Ok(Reply::new(Output::Document(Transformed {
            text: document.text.replace(find, replace),
            diagnostics: vec![],
        })))
    }
}
satz_wit::exports!(Replace);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replaces_text_through_the_generated_trait() {
        let call = Operation {
            request_id: "ab".repeat(32),
            input: Input::Transform(Document {
                path: "page.md".into(),
                text: "TODO: write".into(),
            }),
            settings: Some(
                satz_wit::metadata::encode(serde_json::json!({"find":"TODO","replace":"DONE"}))
                    .expect("encode should succeed"),
            ),
            resources: Some(vec![]),
        };
        let Output::Document(doc) = Replace::run(call).expect("run should succeed").output else {
            panic!()
        };
        assert_eq!(doc.text, "DONE: write");
    }
}
