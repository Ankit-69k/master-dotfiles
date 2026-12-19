//! Wi-Fi through NetworkManager (nmcli).

use crate::model::{Kind, Meter, Row, Snapshot, run};

/// Split one `nmcli -t` line; nmcli escapes ':' and '\' with a backslash.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.last_mut().unwrap().extend(chars.next()),
            ':' => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    out
}

pub fn device() -> Result<String, String> {
    run("nmcli", &["-t", "-f", "DEVICE,TYPE", "device"])?
        .lines()
        .map(fields)
        .find(|f| f.get(1).is_some_and(|t| t == "wifi"))
        .map(|f| f[0].clone())
        .ok_or_else(|| "No Wi-Fi device found".into())
}

struct Saved {
    name: String,
    uuid: String,
    auto: bool,
}

pub fn fetch() -> Result<Snapshot, String> {
    let dev = device()?;
    if run("nmcli", &["radio", "wifi"])?.trim() != "enabled" {
        return Ok(Snapshot {
            headline: "Wi-Fi is off".into(),
            detail: "Press p to turn it on".into(),
            ..Default::default()
        });
    }
    let list = run("nmcli", &["-t", "-f", "ACTIVE,SSID,SIGNAL,SECURITY,FREQ",
        "device", "wifi", "list", "ifname", &dev, "--rescan", "no"])?;
    let saved = run("nmcli", &["-t", "-f", "NAME,UUID,TYPE,AUTOCONNECT", "connection", "show"])?;
    let ip = run("nmcli", &["-g", "IP4.ADDRESS", "device", "show", &dev]).unwrap_or_default();
    Ok(build(&list, &saved, &ip))
}

fn build(list: &str, saved: &str, ip: &str) -> Snapshot {
    let mut saved: Vec<Saved> = saved
        .lines()
        .map(fields)
        .filter(|f| f.len() >= 4 && f[2] == "802-11-wireless")
        .map(|f| Saved { name: f[0].clone(), uuid: f[1].clone(), auto: f[3] == "yes" })
        .collect();

    // One row per name: the access point in use, otherwise the strongest.
    let mut seen: Vec<(bool, String, u8, String, String)> = Vec::new();
    for f in list.lines().map(fields).filter(|f| f.len() >= 5 && !f[1].is_empty()) {
        let ap = (f[0] == "yes", f[1].clone(), f[2].parse().unwrap_or(0), f[3].clone(), f[4].clone());
        match seen.iter_mut().find(|s| s.1 == ap.1) {
            Some(s) if (ap.0, ap.2) > (s.0, s.2) => *s = ap,
            Some(_) => {}
            None => seen.push(ap),
        }
    }
    seen.sort_by(|a, b| (b.0, b.2).cmp(&(a.0, a.2)));

    let mut snap = Snapshot {
        powered: true,
        headline: "Not connected".into(),
        detail: "Pick a network below".into(),
        rows: vec![],
    };
    let mut other = Vec::new();
    for (active, ssid, signal, security, freq) in seen {
        let profile = saved.iter().position(|s| s.name == ssid).map(|i| saved.remove(i));
        if active {
            let mhz: u32 = freq.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            let band = match mhz { 0..3000 => "2.4 GHz", 3000..5925 => "5 GHz", _ => "6 GHz" };
            let ip = ip.lines().next().unwrap_or("").split('/').next().unwrap_or("");
            snap.headline = ssid.clone();
            snap.detail = [ip, band, if security.is_empty() { "open" } else { &security }]
                .into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ");
        }
        let known = profile.is_some() || active;
        let secured = !security.is_empty();
        let row = Row {
            section: if known { "Known networks" } else { "Other networks" },
            icon: if secured { "󰌾" } else { "󰌿" },
            title: ssid.clone(),
            tag: match (&profile, active) {
                (_, true) => "connected".into(),
                (Some(p), _) if !p.auto => "manual".into(),
                (None, _) if !secured => "open".into(),
                _ => String::new(),
            },
            meter: Meter::Signal(signal),
            active,
            dim: false,
            kind: Kind::Network {
                ssid, secured, enterprise: security.contains("802.1X"), in_range: true,
                auto: profile.as_ref().is_some_and(|p| p.auto),
                uuid: profile.map(|p| p.uuid),
            },
        };
        if known { snap.rows.push(row) } else { other.push(row) }
    }
    snap.rows.append(&mut other);
    snap.rows.extend(saved.into_iter().map(|s| Row {
        section: "Saved, out of range",
        icon: "󰤮",
        title: s.name.clone(),
        tag: if s.auto { String::new() } else { "manual".into() },
        meter: Meter::None,
        active: false,
        dim: true,
        kind: Kind::Network {
            ssid: s.name, uuid: Some(s.uuid), secured: true, enterprise: false, auto: s.auto, in_range: false,
        },
    }));
    snap
}

/// True when a failed connection should be retried with a new password.
pub fn wants_password(error: &str) -> bool {
    let e = error.to_lowercase();
    e.contains("secrets were required") || e.contains("password") || e.contains("no key available")
}

pub fn connect_saved(uuid: &str) -> Result<String, String> {
    run("nmcli", &["-w", "40", "connection", "up", "uuid", uuid])
}

pub fn connect_new(ssid: &str, password: Option<&str>) -> Result<String, String> {
    let dev = device()?;
    let mut args = vec!["-w", "40", "device", "wifi", "connect", ssid];
    if let Some(p) = password {
        args.extend(["password", p]);
    }
    args.extend(["ifname", &dev]);
    run("nmcli", &args)
}

pub fn disconnect() -> Result<String, String> {
    run("nmcli", &["device", "disconnect", &device()?])
}

pub fn forget(uuid: &str) -> Result<String, String> {
    run("nmcli", &["connection", "delete", "uuid", uuid])
}

pub fn set_auto(uuid: &str, on: bool) -> Result<String, String> {
    run("nmcli", &["connection", "modify", "uuid", uuid, "connection.autoconnect", if on { "yes" } else { "no" }])
}

pub fn power(on: bool) -> Result<String, String> {
    run("nmcli", &["radio", "wifi", if on { "on" } else { "off" }])
}

pub fn scan() -> Result<String, String> {
    // Listing with a forced rescan waits for the results, unlike `wifi rescan`.
    run("nmcli", &["-t", "-f", "SSID", "device", "wifi", "list", "--rescan", "yes"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescapes_fields() {
        assert_eq!(fields(r"yes:a\:b\\c:70"), ["yes", r"a:b\c", "70"]);
    }

    #[test]
    fn groups_and_dedupes_networks() {
        let s = build(
            "no:Cafe:90::2412 MHz\nno:Home:80:WPA2:2462 MHz\nyes:Home:60:WPA2:5180 MHz\nno::99:WPA2:2412 MHz\nno:Corp:50:WPA2 802.1X:6000 MHz\n",
            "Home:u1:802-11-wireless:yes\nOld:u2:802-11-wireless:no\nWired:u3:802-3-ethernet:yes\n",
            "10.0.0.2/24\n",
        );
        let titles: Vec<_> = s.rows.iter().map(|r| (r.section, r.title.as_str())).collect();
        assert_eq!(titles, [
            ("Known networks", "Home"), ("Other networks", "Cafe"),
            ("Other networks", "Corp"), ("Saved, out of range", "Old"),
        ]);
        assert!(s.rows[0].active);
        assert_eq!(s.rows[0].meter, Meter::Signal(60));
        assert_eq!(s.detail, "10.0.0.2  ·  5 GHz  ·  WPA2");
        assert!(matches!(&s.rows[2].kind, Kind::Network { enterprise: true, .. }));
    }
}
