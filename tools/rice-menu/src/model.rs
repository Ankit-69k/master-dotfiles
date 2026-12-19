//! What the backends hand to the UI.

use std::process::{Command, Stdio};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Wifi,
    Bluetooth,
    Sound,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Wifi, Page::Bluetooth, Page::Sound];
}

#[derive(Clone, Debug, PartialEq)]
pub enum Meter {
    None,
    Signal(u8),
    Battery(u8),
    Volume(u32, bool),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Network { ssid: String, uuid: Option<String>, secured: bool, enterprise: bool, auto: bool, in_range: bool },
    Device { mac: String, paired: bool },
    Sink(String),
    Source(String),
    App(u64),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub section: &'static str,
    pub icon: &'static str,
    pub title: String,
    pub tag: String,
    pub meter: Meter,
    /// Connected network/device or default sound device.
    pub active: bool,
    pub dim: bool,
    pub kind: Kind,
}

impl Row {
    /// Identity across refreshes, so the selection stays on the same thing.
    pub fn same(&self, other: &Row) -> bool {
        match (&self.kind, &other.kind) {
            (Kind::Network { ssid: a, .. }, Kind::Network { ssid: b, .. }) => a == b,
            (Kind::Device { mac: a, .. }, Kind::Device { mac: b, .. }) => a == b,
            (a, b) => a == b,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub powered: bool,
    pub headline: String,
    pub detail: String,
    pub rows: Vec<Row>,
}

/// Run a command and return stdout, or a short readable error.
pub fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let all = format!("{stderr}\n{stdout}");
    let line = all
        .lines()
        .map(str::trim)
        .find(|l| l.contains("Error") || l.contains("Failed") || l.contains("not available"))
        .or_else(|| all.lines().map(str::trim).rfind(|l| !l.is_empty()))
        .unwrap_or("command failed");
    Err(line.trim_start_matches("Error: ").to_string())
}
