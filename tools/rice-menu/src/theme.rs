//! Colours come from the active rice theme, so the menus follow `rice theme`.

use ratatui::style::Color;
use std::{env, fs, path::PathBuf};

pub struct Theme {
    pub bg: Color,
    pub fg: Color,
    pub muted: Color,
    pub faint: Color,
    pub selection: Color,
    pub accent: Color,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
}

fn hex(s: &str) -> Option<Color> {
    let n = u32::from_str_radix(s.trim().trim_start_matches('#'), 16).ok()?;
    Some(Color::Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

impl Theme {
    pub fn load() -> Self {
        let rice = env::var_os("RICE_DIR").map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join("my-rice")
        });
        let name = fs::read_to_string(rice.join("generated/ACTIVE_THEME")).unwrap_or_default();
        let path = rice.join("themes").join(name.trim()).join("colors.conf");
        Self::parse(&fs::read_to_string(path).unwrap_or_default())
    }

    fn parse(text: &str) -> Self {
        let get = |key: &str, fallback: Color| {
            text.lines()
                .filter_map(|l| l.split_once('='))
                .find(|(k, _)| k.trim() == key)
                .and_then(|(_, v)| hex(v))
                .unwrap_or(fallback)
        };
        Theme {
            bg: get("background", Color::Black),
            fg: get("foreground", Color::Reset),
            muted: get("foreground_alt", Color::Gray),
            faint: get("comment", Color::DarkGray),
            selection: get("selection", Color::DarkGray),
            accent: get("accent", Color::Magenta),
            good: get("green", Color::Green),
            warn: get("yellow", Color::Yellow),
            bad: get("red", Color::Red),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_colors_and_falls_back() {
        let t = Theme::parse("# c\naccent=c4a7e7\nred=oops\n");
        assert_eq!(t.accent, Color::Rgb(0xc4, 0xa7, 0xe7));
        assert_eq!(t.bad, Color::Red);
    }
}
