// Adapted from zed-effect-tsgo by RATIU5, which is based on the tsgo extension by
// Zed Industries, Inc. Licensed under the Apache License, Version 2.0; see NOTICE.

mod binary;
mod platform;
mod sha256;

use zed_extension_api::{self as zed, LanguageServerId, Result, Worktree, settings::LspSettings};

const DEFAULT_ARGS: [&str; 1] = ["lsp"];

#[derive(Default)]
struct NlintExtension {
    /// The downloaded binary, so later server starts skip the release lookup.
    downloaded: Option<String>,
}

impl zed::Extension for NlintExtension {
    fn new() -> Self {
        Self::default()
    }

    fn language_server_command(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<zed::Command> {
        // Zed applies `lsp.nlint.binary` itself (with `path` set it never calls this method);
        // reading it here as well is a safety net kept from the reference extension.
        let binary = LspSettings::for_worktree(language_server_id.as_ref(), worktree)
            .ok()
            .and_then(|settings| settings.binary);
        let (path, arguments, env) = match binary {
            Some(binary) => (binary.path, binary.arguments, binary.env),
            None => (None, None, None),
        };

        let command = match path.as_deref().map(str::trim) {
            Some(path) if !path.is_empty() => path.to_owned(),
            _ => binary::find(language_server_id, worktree, &mut self.downloaded)?,
        };
        let args = arguments.unwrap_or_else(|| DEFAULT_ARGS.map(String::from).to_vec());
        let env = env.unwrap_or_default().into_iter().collect();

        Ok(zed::Command { command, args, env })
    }
}

zed::register_extension!(NlintExtension);
