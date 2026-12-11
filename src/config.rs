//! The per-machine config file (`~/.config/mund/config.yaml`).
//!
//! The config only says *where* things live. The data itself sits in the root
//! folder, which the user can put inside a synced folder (OneDrive, Syncthing).

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::fsutil;

/// What's stored in `config.yaml`. Paths are kept as typed (`~/mund`) so the
/// file stays readable; they're expanded when used.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// The data root. Projects live in `<root>/projects`.
    pub root: String,

    /// Optional inbox override. Defaults to `<root>/inbox`.
    // `skip_serializing_if` leaves the key out of the file when it's unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inbox: Option<String>,

    /// Which agents get the mund skill installed (`claude`, `codex`).
    #[serde(default)]
    pub agents: Vec<String>,
}

impl Config {
    pub fn root_path(&self) -> Result<PathBuf> {
        expand(&self.root)
    }

    pub fn inbox_path(&self) -> Result<PathBuf> {
        match &self.inbox {
            Some(inbox) => expand(inbox),
            None => Ok(self.root_path()?.join("inbox")),
        }
    }
}

/// The user's home folder (mund supports macOS and Linux, where `$HOME` is reliable).
pub fn home() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("$HOME is not set")
}

/// Where the config lives: `$MUND_CONFIG`, else `$XDG_CONFIG_HOME/mund/config.yaml`,
/// else `~/.config/mund/config.yaml` (on macOS too, as most CLI tools do).
pub fn config_path() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("MUND_CONFIG") {
        return Ok(PathBuf::from(path));
    }

    let base = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(xdg) if !xdg.is_empty() => PathBuf::from(xdg),
        _ => home()?.join(".config"),
    };

    Ok(base.join("mund").join("config.yaml"))
}

/// Expands a leading `~` to the home folder.
pub fn expand(path: &str) -> Result<PathBuf> {
    if path == "~" {
        return home();
    }

    if let Some(rest) = path.strip_prefix("~/") {
        return Ok(home()?.join(rest));
    }

    Ok(PathBuf::from(path))
}

/// Loads the config, or `None` if mund hasn't been set up on this machine yet.
pub fn load_optional() -> Result<Option<Config>> {
    let path = config_path()?;
    if !path.exists() {
        return Ok(None);
    }

    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let config: Config =
        serde_yaml_ng::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;

    Ok(Some(config))
}

/// Loads the config, with a helpful error if `mund init` hasn't been run.
pub fn load() -> Result<Config> {
    match load_optional()? {
        Some(config) => Ok(config),
        None => bail!(
            "mund isn't set up on this machine yet. Run `mund init` (or `mund init --root <folder>`)."
        ),
    }
}

pub fn save(config: &Config) -> Result<()> {
    let path = config_path()?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }

    let yaml = serde_yaml_ng::to_string(config)?;
    let text = format!("# mund config: see `mund --help`. Paths may start with ~.\n{yaml}");

    fsutil::write_atomic(&path, &text)
}
