use std::env;
use std::fs;

use zed_extension_api::{self as zed};

const SERVER_PACKAGE: &str = "@plylang/language-server";

struct PlyExtension;

impl zed::Extension for PlyExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<zed::Command, String> {
        // Wasm cannot tell whether a path exists. An explicit binary wins.
        // The compiler checkout keeps using its debug build. Any other
        // worktree gets a server the extension installs for itself.
        if let Some(command) = env_bin(worktree).or_else(|| compiler_binary(worktree)) {
            return Ok(command_line(command));
        }
        install_server(language_server_id, worktree)
            .map(command_line)
            .map_err(|error| {
                let root = worktree.root_path();
                format!(
                    "plylang-ls was not found in {root}. {error} Set PLYLANG_LS_BIN, or run `cargo build -p plylang-ls` in the plylang repository."
                )
            })
    }
}

fn env_bin(worktree: &zed::Worktree) -> Option<String> {
    worktree
        .shell_env()
        .into_iter()
        .find_map(|(key, value)| (key == "PLYLANG_LS_BIN" && !value.is_empty()).then_some(value))
}

fn compiler_binary(worktree: &zed::Worktree) -> Option<String> {
    let manifest = worktree.read_text_file("Cargo.toml").ok()?;
    if !manifest.contains("crates/plylang-ls") {
        return None;
    }
    abs(worktree, "target/debug/plylang-ls")
}

/// Install `@plylang/language-server` into the extension directory.
///
/// The version is whatever `plylang --version` prints for the compiler this
/// worktree already runs. With no compiler, Zed's usual choice is the latest
/// server. A matching install is left in place.
fn install_server(
    language_server_id: &zed::LanguageServerId,
    worktree: &zed::Worktree,
) -> Result<String, String> {
    let version = match compiler_version(worktree) {
        Some(version) => version,
        None => zed::npm_package_latest_version(SERVER_PACKAGE)?,
    };
    zed::set_language_server_installation_status(
        language_server_id,
        &zed::LanguageServerInstallationStatus::CheckingForUpdate,
    );
    let installed = zed::npm_package_installed_version(SERVER_PACKAGE)?;
    if installed.as_deref() != Some(version.as_str()) || server_binary().is_none() {
        zed::set_language_server_installation_status(
            language_server_id,
            &zed::LanguageServerInstallationStatus::Downloading,
        );
        zed::npm_install_package(SERVER_PACKAGE, &version)?;
    }
    server_binary()
        .ok_or_else(|| format!("installed {SERVER_PACKAGE}@{version} did not contain plylang-ls"))
}

fn compiler_version(worktree: &zed::Worktree) -> Option<String> {
    for path in compiler_paths(worktree) {
        let Ok(output) = zed::process::Command::new(&path).arg("--version").output() else {
            continue;
        };
        if output.status != Some(0) {
            continue;
        }
        let Ok(text) = String::from_utf8(output.stdout) else {
            continue;
        };
        let Some(version) = text.trim().strip_prefix("plylang ") else {
            continue;
        };
        let version = version.trim();
        if version.is_empty() || version.chars().any(char::is_whitespace) {
            continue;
        }
        return Some(version.to_string());
    }
    None
}

fn compiler_paths(worktree: &zed::Worktree) -> Vec<String> {
    let mut paths = Vec::new();
    if let Some(path) = npm_compiler(worktree) {
        paths.push(path);
    }
    if let Some(path) = worktree.which("plylang") {
        paths.push(path);
    }
    paths
}

/// The native compiler from `@plylang/plylang-<os>-<arch>`.
///
/// `node_modules` is gitignored, so Zed often cannot read it. The package
/// manifest is visible. When it depends on `@plylang/plylang`, return the
/// hoisted platform binary and let the version command report a missing file.
fn npm_compiler(worktree: &zed::Worktree) -> Option<String> {
    platform_binary(worktree, "plylang", "plylang.exe")
}

fn platform_binary(
    worktree: &zed::Worktree,
    unix_name: &str,
    windows_name: &str,
) -> Option<String> {
    let (os, arch) = zed::current_platform();
    let id = platform_id(os, arch)?;
    let exe = match os {
        zed::Os::Windows => windows_name,
        zed::Os::Mac | zed::Os::Linux => unix_name,
    };
    let package = format!("@plylang/plylang-{id}");
    let nested = format!("node_modules/@plylang/plylang/node_modules/{package}/");
    if worktree
        .read_text_file(&format!("{nested}package.json"))
        .is_ok()
    {
        return abs(worktree, &format!("{nested}bin/{exe}"));
    }
    let manifest = worktree.read_text_file("package.json").ok()?;
    if manifest.contains("\"@plylang/plylang\"") {
        return abs(worktree, &format!("node_modules/{package}/bin/{exe}"));
    }
    None
}

/// The native server npm placed next to the extension.
fn server_binary() -> Option<String> {
    let (os, arch) = zed::current_platform();
    let id = platform_id(os, arch)?;
    let exe = match os {
        zed::Os::Windows => "plylang-ls.exe",
        zed::Os::Mac | zed::Os::Linux => "plylang-ls",
    };
    let package = format!("{SERVER_PACKAGE}-{id}");
    let nested = format!("node_modules/{SERVER_PACKAGE}/node_modules/{package}/bin/{exe}");
    let hoisted = format!("node_modules/{package}/bin/{exe}");
    let rel = [nested, hoisted]
        .into_iter()
        .find(|path| fs::metadata(path).is_ok_and(|info| info.is_file()))?;
    Some(
        env::current_dir()
            .ok()?
            .join(rel)
            .to_string_lossy()
            .into_owned(),
    )
}

fn platform_id(os: zed::Os, arch: zed::Architecture) -> Option<&'static str> {
    match (os, arch) {
        (zed::Os::Mac, zed::Architecture::Aarch64) => Some("darwin-arm64"),
        (zed::Os::Mac, zed::Architecture::X8664) => Some("darwin-x64"),
        (zed::Os::Linux, zed::Architecture::Aarch64) => Some("linux-arm64"),
        (zed::Os::Linux, zed::Architecture::X8664) => Some("linux-x64"),
        (zed::Os::Windows, zed::Architecture::Aarch64) => Some("win32-arm64"),
        (zed::Os::Windows, zed::Architecture::X8664) => Some("win32-x64"),
        (zed::Os::Mac | zed::Os::Linux | zed::Os::Windows, zed::Architecture::X86) => None,
    }
}

fn abs(worktree: &zed::Worktree, rel: &str) -> Option<String> {
    let root = worktree.root_path();
    if root.is_empty() {
        return None;
    }
    let sep = if root.ends_with('/') || root.ends_with('\\') {
        ""
    } else {
        "/"
    };
    Some(format!("{root}{sep}{rel}"))
}

fn command_line(command: String) -> zed::Command {
    zed::Command {
        command,
        args: Vec::new(),
        env: Vec::new(),
    }
}

zed::register_extension!(PlyExtension);
