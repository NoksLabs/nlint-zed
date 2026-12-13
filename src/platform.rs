use zed_extension_api::{self as zed, Result};

/// The nlint release build for this machine, named as nlint's own `nlint upgrade` names it.
pub struct Platform {
    /// Release asset name: `nlint-<target>` or `nlint-<target>.exe`.
    pub asset: String,
    pub exe_name: &'static str,
}

impl Platform {
    pub fn current() -> Result<Self> {
        let (os, arch) = zed::current_platform();
        let arch = match arch {
            zed::Architecture::Aarch64 => "aarch64",
            zed::Architecture::X8664 => "x86_64",
            zed::Architecture::X86 => return Err("nlint does not ship a 32-bit x86 binary".into()),
        };
        Ok(match os {
            zed::Os::Mac => Self {
                asset: format!("nlint-{arch}-apple-darwin"),
                exe_name: "nlint",
            },
            // The static musl build runs on any Linux distribution.
            zed::Os::Linux => Self {
                asset: format!("nlint-{arch}-unknown-linux-musl"),
                exe_name: "nlint",
            },
            // Windows on Arm runs the x86_64 build under emulation.
            zed::Os::Windows => Self {
                asset: "nlint-x86_64-pc-windows-msvc.exe".into(),
                exe_name: "nlint.exe",
            },
        })
    }
}
