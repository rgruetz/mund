//! Command implementations. Each function does one CLI command and prints
//! its result. Output is compact plain text that reads well for people and
//! agents alike; read commands also offer `--json` for scripts.

pub mod inbox;
pub mod projects;
pub mod setup;

use anyhow::{Result, bail};
use std::io::Read;

/// Gets text from an argument or stdin. A `-` argument also means stdin.
///
/// Agents pass long text (meeting notes, pickup notes) through stdin so
/// they don't have to worry about shell quoting.
pub fn input_text(arg: Option<String>, stdin: bool, what: &str) -> Result<String> {
    let from_stdin = stdin || arg.as_deref() == Some("-");

    let text = if from_stdin {
        let mut buffer = String::new();
        std::io::stdin().read_to_string(&mut buffer)?;
        buffer
    } else {
        match arg {
            Some(text) => text,
            None => bail!("give the {what} as an argument or pipe it in with --stdin"),
        }
    };

    if text.trim().is_empty() {
        bail!("the {what} is empty");
    }

    Ok(text.trim().to_string())
}
