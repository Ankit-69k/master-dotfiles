//! Bluetooth: state from BlueZ over D-Bus (busctl), actions through bluetoothctl.

use crate::model::{Kind, Meter, Row, Snapshot, run};
use serde_json::Value;
use std::process::{Child, Command, Stdio};

pub const SCAN_SECONDS: u64 = 60;

pub fn fetch() -> Result<Snapshot, String> {
    let json = run("busctl", &["--json=short", "call", "org.bluez", "/",
        "org.freedesktop.DBus.ObjectManager", "GetManagedObjects"])
        .map_err(|_| "The bluetooth service is not running".to_string())?;
    build(&json)
}

fn build(json: &str) -> Result<Snapshot, String> {
    let json: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let objects = json["data"][0].as_object().ok_or("Unexpected answer from BlueZ")?;
    let adapter = objects.values().find_map(|o| o.get("org.bluez.Adapter1"))
        .ok_or("No Bluetooth adapter found")?;
    if adapter["Powered"]["data"] != true {
        return Ok(Snapshot {
            headline: "Bluetooth is off".into(),
            detail: "Press p to turn it on".into(),
            ..Default::default()
        });
    }

    let mut found = Vec::new();
    for o in objects.values() {
        let Some(d) = o.get("org.bluez.Device1") else { continue };
        let text = |k: &str| d[k]["data"].as_str().unwrap_or("").to_string();
        let flag = |k: &str| d[k]["data"] == true;
        let (paired, connected, named) = (flag("Paired"), flag("Connected"), d.get("Name").is_some());
        // Nearby beacons without a name are just noise.
        if !paired && !connected && !named {
            continue;
        }
        let rssi = d["RSSI"]["data"].as_i64();
        let battery = o.get("org.bluez.Battery1").and_then(|b| b["Percentage"]["data"].as_u64());
        found.push((connected, paired, rssi.unwrap_or(-999), Row {
            section: if paired || connected { "My devices" } else { "Nearby" },
            icon: icon(&text("Icon")),
            title: text("Alias"),
            tag: if connected { "connected".into() } else { String::new() },
            meter: match (battery, rssi) {
                (Some(b), _) => Meter::Battery(b.min(100) as u8),
                (None, Some(r)) if !connected => Meter::Signal(((r + 100) * 2).clamp(0, 100) as u8),
                _ => Meter::None,
            },
            active: connected,
            dim: false,
            kind: Kind::Device { mac: text("Address"), paired },
        }));
    }
    found.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then_with(|| {
        if a.1 { a.3.title.to_lowercase().cmp(&b.3.title.to_lowercase()) } else { b.2.cmp(&a.2) }
    }));
    let rows: Vec<Row> = found.into_iter().map(|f| f.3).collect();

    let names: Vec<_> = rows.iter().filter(|r| r.active).map(|r| r.title.clone()).collect();
    let none = names.is_empty();
    Ok(Snapshot {
        powered: true,
        headline: if none { "Nothing connected".into() } else { names.join(", ") },
        detail: match names.len() {
            0 => "Pick a device below, or press r to look for new ones".into(),
            1 => "1 device connected".into(),
            n => format!("{n} devices connected"),
        },
        rows,
    })
}

fn icon(kind: &str) -> &'static str {
    match kind {
        "audio-headset" | "audio-headphones" => "󰋋",
        "audio-card" | "audio-speakers" => "󰓃",
        "input-keyboard" => "󰌌",
        "input-mouse" | "input-tablet" => "󰍽",
        "input-gaming" => "󰊴",
        "phone" => "󰏲",
        "computer" => "󰌢",
        "video-display" => "󰔂",
        _ => "󰂯",
    }
}

/// bluetoothctl can report a failure and still exit with 0.
fn ctl(args: &[&str]) -> Result<String, String> {
    let out = run("timeout", &[&["40", "bluetoothctl"], args].concat())?;
    match out.lines().find(|l| l.contains("Failed to") || l.contains("not available")) {
        Some(l) => Err(l.trim().to_string()),
        None => Ok(out),
    }
}

pub fn connect(mac: &str) -> Result<String, String> {
    ctl(&["connect", mac])
}

pub fn pair(mac: &str) -> Result<String, String> {
    ctl(&["--agent", "NoInputNoOutput", "pair", mac])?;
    ctl(&["trust", mac])?; // lets the device reconnect by itself later
    ctl(&["connect", mac])
}

pub fn disconnect(mac: &str) -> Result<String, String> {
    ctl(&["disconnect", mac])
}

pub fn forget(mac: &str) -> Result<String, String> {
    ctl(&["remove", mac])
}

pub fn power(on: bool) -> Result<String, String> {
    if on {
        let _ = run("rfkill", &["unblock", "bluetooth"]);
    }
    ctl(&["power", if on { "on" } else { "off" }])
}

/// Discovery lasts as long as the client that asked for it.
pub struct Scan(Child);

impl Scan {
    pub fn start() -> Option<Scan> {
        let secs = SCAN_SECONDS.to_string();
        Command::new("bluetoothctl").args(["--timeout", &secs, "scan", "on"])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .spawn().ok().map(Scan)
    }

    pub fn running(&mut self) -> bool {
        matches!(self.0.try_wait(), Ok(None))
    }
}

impl Drop for Scan {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_devices_in_order() {
        let s = build(r#"{"data":[{
            "/a":{"org.bluez.Adapter1":{"Powered":{"data":true}}},
            "/1":{"org.bluez.Device1":{"Address":{"data":"1"},"Alias":{"data":"Near"},"Name":{"data":"Near"},"RSSI":{"data":-60}}},
            "/2":{"org.bluez.Device1":{"Address":{"data":"2"},"Alias":{"data":"Buds"},"Name":{"data":"Buds"},"Paired":{"data":true}}},
            "/3":{"org.bluez.Device1":{"Address":{"data":"3"},"Alias":{"data":"Box"},"Name":{"data":"Box"},"Paired":{"data":true},"Connected":{"data":true}},
                  "org.bluez.Battery1":{"Percentage":{"data":70}}},
            "/4":{"org.bluez.Device1":{"Address":{"data":"4"},"Alias":{"data":"44-44"}}}
        }]}"#).unwrap();
        let names: Vec<_> = s.rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(names, ["Box", "Buds", "Near"]);
        assert_eq!(s.rows[0].meter, Meter::Battery(70));
        assert_eq!(s.rows[2].meter, Meter::Signal(80));
        assert_eq!(s.headline, "Box");
    }
}
