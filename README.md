# nlint for Zed

A [Zed](https://zed.dev) extension that runs [nlint](https://github.com/NoksLabs/nlint), a
lightweight linter for Rust, as a language server next to rust-analyzer.

- Diagnostics from `nlint lsp` that update as you type.
- Quick fixes for rules that have one.
- Type-aware rules when the project's `nlint.json` sets `"types": "rust-analyzer"`.

Rules and severities come from the project's `nlint.json`, as on the command line. Without
one, nlint's defaults apply.

## Installation

Open the Extensions page in Zed (`zed: extensions`), search for **nlint**, and click
Install. Nothing else is needed: Zed starts nlint for Rust files alongside rust-analyzer.

### Development build

1. Install Rust with [rustup](https://rustup.rs) and add the WebAssembly target:

   ```sh
   rustup target add wasm32-wasip2
   ```

   Zed must find rustup's `cargo` before any other Rust installation on `PATH`.

2. Clone this repository.
3. In Zed, open the Extensions page and click **Install Dev Extension** (or run
   `zed: install dev extension`), then select the cloned directory.

To update later, pull the repository and click **Rebuild** on the extension.

## Configuration

All of these are optional.

If your settings already list the Rust language servers, keep rust-analyzer and add nlint:

```jsonc
{
  "languages": {
    "Rust": { "language_servers": ["rust-analyzer", "nlint", "..."] }
  }
}
```

To turn nlint off for one project, put this in its `.zed/settings.json`:

```jsonc
{
  "languages": {
    "Rust": { "language_servers": ["!nlint", "..."] }
  }
}
```

Type-aware rules start their own rust-analyzer. nlint finds it through
`NLINT_RUST_ANALYZER`, then `rustup which rust-analyzer`, then `PATH`. To use a specific
one:

```jsonc
{
  "lsp": {
    "nlint": {
      "binary": { "env": { "NLINT_RUST_ANALYZER": "/absolute/path/to/rust-analyzer" } }
    }
  }
}
```

### Custom binary

To run a specific nlint, set its path. Zed then starts that binary directly with
`arguments`, so the arguments must be set too:

```jsonc
{
  "lsp": {
    "nlint": {
      "binary": {
        "path": "/absolute/path/to/nlint",
        "arguments": ["lsp"]
      }
    }
  }
}
```

Without `"arguments": ["lsp"]`, Zed runs bare `nlint`, which prints its usage and exits,
and the server shows as failed.

`initialization_options` and `settings` under `lsp.nlint` are not used: nlint reads its
configuration from `nlint.json`.

## How the binary is found

Without `binary.path`, the extension tries, in order:

1. `nlint` on the project's `PATH`. It must be 0.4.2 or later, the first release with
   `nlint lsp`. An older one is refused with a message that says to run `nlint upgrade`;
   the extension does not download a second copy behind your back, so the editor and the
   command line run the same nlint.
2. The latest [nlint release](https://github.com/NoksLabs/nlint/releases), downloaded once
   into the extension's work directory (on macOS,
   `~/Library/Application Support/Zed/extensions/work/nlint-lsp/nlint-<tag>/`). Older
   downloads are removed. A new nlint release is picked up the next time Zed starts. If
   GitHub cannot be reached, an earlier download is used.

Type-aware rules in the language server need nlint 0.4.3 or later.

The download is checked against the release's `SHA256SUMS` before it is used, as
`install.sh` does. This catches a damaged or truncated download. It does not prove who
built the release; for that, verify the build attestation as nlint's README describes.

To print the version on `PATH`, the extension runs `nlint --version` once per server start.
This is the only command it runs, and it is declared in `extension.toml`.

## Troubleshooting

- Run `dev: open language server logs` and pick `nlint` to see the server's messages.
- `zed: open log` shows the command Zed tried to start and any error.
- "nlint X at /path is too old": run `nlint upgrade`, then `editor: restart language
  server`. Or remove that nlint from `PATH` to let the extension download one.
- Type-aware rules report that rust-analyzer was not found: install it with
  `rustup component add rust-analyzer`, or set `NLINT_RUST_ANALYZER` as shown above.
- Type-aware rules run a second rust-analyzer, next to Zed's, which needs about as much
  memory again. Leave `"types"` out of `nlint.json` if that is too much.

## Releasing

1. Set the same `version` in `extension.toml` and `Cargo.toml`.
2. Run `cargo update -p nlint-zed --offline` to refresh `Cargo.lock`.
3. Commit `release: vX.Y.Z`, tag `vX.Y.Z`, and push. Then update the version in the Zed
   extension registry.

A new nlint release needs no extension release: the extension always downloads the latest.

## License

[Apache-2.0](LICENSE), copyright NoksLabs LTD. The extension follows
[effect-tsrs-lsp](https://github.com/NoksLabs/effect-tsrs-lsp) and the GLSL extension in
the Zed repository; see [NOTICE](NOTICE).
