//! Sound through pactl (PulseAudio or PipeWire).

use crate::model::{Kind, Meter, Row, Snapshot, run};
use serde_json::Value;

fn list(what: &str) -> Result<Vec<Value>, String> {
    let json = run("pactl", &["-f", "json", "list", what])?;
    serde_json::from_str(&json).map_err(|e| e.to_string())
}

pub fn fetch() -> Result<Snapshot, String> {
    let default = |what| run("pactl", &[what]).unwrap_or_default().trim().to_string();
    Ok(build(
        &list("sinks")?, &list("sources")?, &list("sink-inputs")?,
        &default("get-default-sink"), &default("get-default-source"),
    ))
}

fn volume(v: &Value) -> u32 {
    v["volume"].as_object().into_iter().flat_map(|m| m.values())
        .filter_map(|c| c["value_percent"].as_str()?.trim_end_matches('%').trim().parse().ok())
        .max().unwrap_or(0)
}

fn prop<'a>(v: &'a Value, key: &str) -> &'a str {
    v["properties"][key].as_str().unwrap_or("")
}

fn device(v: &Value, section: &'static str, default: &str, output: bool) -> Row {
    let name = v["name"].as_str().unwrap_or("").to_string();
    // "Headphones" reads better than "Alder Lake PCH-P High Definition ... Headphones".
    let short = prop(v, "device.profile.description");
    let title = if prop(v, "device.bus") == "pci" && !short.is_empty() { short }
        else { v["description"].as_str().unwrap_or(&name) };
    let unplugged = v["ports"].as_array().is_some_and(|p| {
        !p.is_empty() && p.iter().all(|p| p["availability"] == "not available")
    });
    let active = name == default;
    let hint = format!("{title} {}", prop(v, "device.icon_name")).to_lowercase();
    let icon = if !output { "󰍬" }
        else if hint.contains("hdmi") { "󰡁" }
        else if hint.contains("headphone") || hint.contains("headset") { "󰋋" }
        else { "󰓃" };
    Row {
        section,
        icon,
        title: title.to_string(),
        tag: if active { "default".into() } else if unplugged { "unplugged".into() } else { String::new() },
        meter: Meter::Volume(volume(v), v["mute"] == true),
        active,
        dim: unplugged && !active,
        kind: if output { Kind::Sink(name) } else { Kind::Source(name) },
    }
}

fn build(sinks: &[Value], sources: &[Value], apps: &[Value], sink: &str, source: &str) -> Snapshot {
    let mut rows: Vec<Row> = sinks.iter().map(|s| device(s, "Output", sink, true)).collect();
    rows.sort_by_key(|r| r.dim);
    let mut inputs: Vec<Row> = sources.iter()
        .filter(|s| !s["name"].as_str().unwrap_or("").ends_with(".monitor"))
        .map(|s| device(s, "Input", source, false)).collect();
    inputs.sort_by_key(|r| r.dim);

    let (headline, detail) = match rows.iter().find(|r| r.active) {
        Some(Row { title, meter: Meter::Volume(v, muted), .. }) =>
            (title.clone(), if *muted { "muted".into() } else { format!("volume {v}%") }),
        _ => ("No output".into(), String::new()),
    };
    rows.append(&mut inputs);
    rows.extend(apps.iter().map(|a| {
        let name = [prop(a, "application.name"), prop(a, "node.name"), "Unknown app"]
            .into_iter().find(|s| !s.is_empty()).unwrap();
        Row {
            section: "Apps",
            icon: "󰎆",
            title: name.to_string(),
            tag: if a["corked"] == true { "paused".into() } else { String::new() },
            meter: Meter::Volume(volume(a), a["mute"] == true),
            active: false,
            dim: false,
            kind: Kind::App(a["index"].as_u64().unwrap_or(0)),
        }
    }));
    Snapshot { powered: true, headline, detail, rows }
}

fn target(kind: &Kind) -> Option<(&'static str, String)> {
    match kind {
        Kind::Sink(n) => Some(("sink", n.clone())),
        Kind::Source(n) => Some(("source", n.clone())),
        Kind::App(i) => Some(("sink-input", i.to_string())),
        _ => None,
    }
}

/// Next volume in steps of 5, never pushing past 100% (louder only distorts).
pub fn step(now: u32, up: bool) -> u32 {
    if up { if now >= 100 { now } else { (now / 5 + 1) * 5 } }
    else { now.saturating_sub(1) / 5 * 5 }
}

pub fn set_volume(kind: &Kind, percent: u32) -> Result<String, String> {
    let (what, id) = target(kind).ok_or("Nothing to change")?;
    run("pactl", &[&format!("set-{what}-volume"), &id, &format!("{percent}%")])
}

pub fn toggle_mute(kind: &Kind) -> Result<String, String> {
    let (what, id) = target(kind).ok_or("Nothing to mute")?;
    run("pactl", &[&format!("set-{what}-mute"), &id, "toggle"])
}

pub fn set_default(kind: &Kind) -> Result<String, String> {
    let (what, id) = target(kind).ok_or("Nothing to select")?;
    run("pactl", &[&format!("set-default-{what}"), &id])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn steps_stay_in_range() {
        assert_eq!([step(39, true), step(40, true), step(98, true), step(100, true), step(153, true)], [40, 45, 100, 100, 153]);
        assert_eq!([step(153, false), step(40, false), step(39, false), step(3, false), step(0, false)], [150, 35, 35, 0, 0]);
    }

    #[test]
    fn names_and_orders_devices() {
        let vol = json!({"l": {"value_percent": "40%"}, "r": {"value_percent": "35%"}});
        let sinks = [
            json!({"name": "hp", "description": "Long Headphones", "mute": false, "volume": vol,
                   "ports": [{"availability": "not available"}],
                   "properties": {"device.bus": "pci", "device.profile.description": "Headphones"}}),
            json!({"name": "bt", "description": "Box", "mute": true, "volume": vol, "ports": []}),
        ];
        let sources = [json!({"name": "bt.monitor"}), json!({"name": "mic", "description": "Mic"})];
        let s = build(&sinks, &sources, &[], "bt", "mic");
        let t: Vec<_> = s.rows.iter().map(|r| (r.title.as_str(), r.tag.as_str())).collect();
        assert_eq!(t, [("Box", "default"), ("Headphones", "unplugged"), ("Mic", "default")]);
        assert_eq!(s.rows[0].meter, Meter::Volume(40, true));
        assert_eq!(s.detail, "muted");
    }
}
