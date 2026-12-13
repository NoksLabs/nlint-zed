use std::fs;

use zed_extension_api::{
    self as zed, DownloadedFileType, GithubReleaseOptions, LanguageServerId,
    LanguageServerInstallationStatus, Result, Worktree,
};

use crate::{platform::Platform, sha256};

const REPO: &str = "NoksLabs/nlint";
/// The first release with `nlint lsp`.
const MIN_VERSION: (u32, u32, u32) = (0, 4, 2);
const SUMS: &str = "SHA256SUMS";
/// The name a download has until its checksum is verified.
const PARTIAL: &str = "download";

/// Returns the nlint binary to start, trying in order:
///
/// 1. `nlint` on the worktree's `PATH`, if it is 0.4.2 or later (or its version is unknown);
/// 2. the binary this session already downloaded;
/// 3. the latest NoksLabs/nlint release, downloaded into `nlint-<tag>/` in the extension's
///    work dir and checked against the release's `SHA256SUMS`.
///
/// `lsp.nlint.binary.path` comes before all of these; Zed handles it without the extension.
pub fn find(
    id: &LanguageServerId,
    worktree: &Worktree,
    downloaded: &mut Option<String>,
) -> Result<String> {
    if let Some(path) = worktree.which("nlint") {
        check_version(id, &path)?;
        return Ok(path);
    }
    if let Some(path) = downloaded.as_deref()
        && is_file(path)
    {
        return Ok(path.to_owned());
    }
    let path = download(id)?;
    *downloaded = Some(path.clone());
    Ok(path)
}

/// Refuses an nlint on PATH that is too old for `nlint lsp`. A binary whose version cannot be
/// read (the capability was denied, or a development build) is used anyway.
fn check_version(id: &LanguageServerId, path: &str) -> Result<()> {
    let Ok(output) = zed::process::Command::new(path).arg("--version").output() else {
        return Ok(());
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let Some(version) = parse_version(&stdout) else {
        return Ok(());
    };
    if version >= MIN_VERSION {
        return Ok(());
    }
    let (major, minor, patch) = version;
    let (min_major, min_minor, min_patch) = MIN_VERSION;
    Err(fail(
        id,
        format!(
            "nlint {major}.{minor}.{patch} at {path} is too old: the language server needs \
             {min_major}.{min_minor}.{min_patch} or later. Run \"nlint upgrade\", or remove it \
             from PATH to let the extension download nlint."
        ),
    ))
}

/// Downloads the latest release unless it is already installed, and returns its path,
/// relative to the work dir.
fn download(id: &LanguageServerId) -> Result<String> {
    let platform = Platform::current().map_err(|err| fail(id, err))?;

    zed::set_language_server_installation_status(
        id,
        &LanguageServerInstallationStatus::CheckingForUpdate,
    );
    let release = match zed::latest_github_release(
        REPO,
        GithubReleaseOptions {
            require_assets: true,
            pre_release: false,
        },
    ) {
        Ok(release) => release,
        Err(err) => {
            // Offline or rate limited: an earlier session's download still works.
            if let Some(path) = installed(platform.exe_name) {
                return Ok(path);
            }
            return Err(fail(
                id,
                format!(
                    "cannot find the latest nlint release: {err}. Install nlint and put it on \
                     PATH, or set lsp.nlint.binary.path."
                ),
            ));
        }
    };

    // The tag becomes a directory name, so only a plain version gets that far.
    let tag = release.version;
    if parse_version(&tag).is_none() || !is_plain(&tag) {
        return Err(fail(
            id,
            format!("the latest nlint release has an unexpected tag {tag:?}"),
        ));
    }
    let dir = format!("nlint-{tag}");
    let binary = format!("{dir}/{}", platform.exe_name);
    if is_file(&binary) {
        return Ok(binary);
    }

    zed::set_language_server_installation_status(
        id,
        &LanguageServerInstallationStatus::Downloading,
    );
    let asset_url = |name: &str| {
        release
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .map(|asset| asset.download_url.clone())
            .ok_or_else(|| format!("the nlint {tag} release has no asset named {name}"))
    };
    let asset = asset_url(&platform.asset).map_err(|err| fail(id, err))?;
    let sums = asset_url(SUMS).map_err(|err| fail(id, err))?;

    if let Err(err) = install(&dir, &binary, &platform.asset, &asset, &sums) {
        fs::remove_dir_all(&dir).ok();
        return Err(fail(id, err));
    }
    remove_others(&dir);
    Ok(binary)
}

/// Downloads the asset and `SHA256SUMS` into `dir`, and moves the asset to `binary` only once
/// its checksum matches, so a cut-short download is never run.
fn install(dir: &str, binary: &str, asset: &str, asset_url: &str, sums_url: &str) -> Result<()> {
    fs::create_dir_all(dir).map_err(|err| format!("cannot create {dir}: {err}"))?;
    let partial = format!("{dir}/{PARTIAL}");
    let sums_path = format!("{dir}/{SUMS}");
    zed::download_file(asset_url, &partial, DownloadedFileType::Uncompressed)
        .map_err(|err| format!("cannot download {asset}: {err}"))?;
    zed::download_file(sums_url, &sums_path, DownloadedFileType::Uncompressed)
        .map_err(|err| format!("cannot download {SUMS}: {err}"))?;

    let sums =
        fs::read_to_string(&sums_path).map_err(|err| format!("cannot read {SUMS}: {err}"))?;
    let expected = sha256::lookup(&sums, asset)?;
    let bytes = fs::read(&partial).map_err(|err| format!("cannot read {asset}: {err}"))?;
    let actual = sha256::hex(&sha256::digest(&bytes));
    if actual != expected {
        return Err(format!(
            "checksum mismatch for {asset}: expected {expected}, got {actual}; nothing was \
             installed"
        ));
    }

    fs::rename(&partial, binary).map_err(|err| format!("cannot install {binary}: {err}"))?;
    zed::make_file_executable(binary).map_err(|err| format!("cannot install {binary}: {err}"))?;
    Ok(())
}

/// Removes every other entry in the work dir: older releases and leftovers.
fn remove_others(keep: &str) {
    let Ok(entries) = fs::read_dir(".") else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_str() == Some(keep) {
            continue;
        }
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            fs::remove_dir_all(path).ok();
        } else {
            fs::remove_file(path).ok();
        }
    }
}

/// The newest `nlint-<tag>/<exe_name>` an earlier session installed.
fn installed(exe_name: &str) -> Option<String> {
    fs::read_dir(".")
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let version = parse_version(name.strip_prefix("nlint-")?)?;
            let binary = format!("{name}/{exe_name}");
            is_file(&binary).then_some((version, binary))
        })
        .max()
        .map(|(_, binary)| binary)
}

/// Sets the server's status to failed and returns the message for the error.
fn fail(id: &LanguageServerId, message: String) -> String {
    zed::set_language_server_installation_status(
        id,
        &LanguageServerInstallationStatus::Failed(message.clone()),
    );
    message
}

fn is_file(path: &str) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file())
}

/// Whether `text` is safe as a path component: ASCII letters, digits, `.`, `-` and `+`.
fn is_plain(text: &str) -> bool {
    !text.starts_with('.')
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
}

/// Reads `nlint 0.4.3`, `v0.4.3`, `0.4.3` or `0.5.0-rc.1` (the suffix is ignored).
fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let text = text.trim();
    let text = text.strip_prefix("nlint ").unwrap_or(text).trim_start();
    let text = text.strip_prefix('v').unwrap_or(text);
    let core = text.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let mut number = || {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    let version = (number()?, number()?, number()?);
    parts.next().is_none().then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse_version("nlint 0.4.3\n"), Some((0, 4, 3)));
        assert_eq!(parse_version("nlint 0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_version("v0.4.2"), Some((0, 4, 2)));
        assert_eq!(parse_version("0.10.1"), Some((0, 10, 1)));
        assert_eq!(parse_version("v0.5.0-rc.1"), Some((0, 5, 0)));
        assert_eq!(parse_version("nlint 1.2"), None);
        assert_eq!(parse_version("nlint 1.2.3.4"), None);
        assert_eq!(parse_version("nlint 1.x.3"), None);
        assert_eq!(parse_version("error: unknown command"), None);
        assert_eq!(parse_version(""), None);
        assert!((0, 2, 0) < MIN_VERSION && (0, 4, 3) > MIN_VERSION);
    }

    #[test]
    fn plain_tags() {
        assert!(is_plain("v0.4.3"));
        assert!(is_plain("v0.5.0-rc.1"));
        assert!(!is_plain("v0.4.3/../x"));
        assert!(!is_plain("..v1.2.3"));
    }
}
