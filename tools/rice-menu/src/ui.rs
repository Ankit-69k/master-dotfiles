//! Drawing only; all state lives in `App`.

use crate::app::{App, Popup, Tone};
use crate::model::{Meter, Page, Row};
use crate::theme::Theme;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Padding, Paragraph},
};

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const BAR: usize = 18;

fn label(page: Page) -> (&'static str, &'static str) {
    match page {
        Page::Wifi => ("󰖩", "Wi-Fi"),
        Page::Bluetooth => ("󰂯", "Bluetooth"),
        Page::Sound => ("󰕾", "Sound"),
    }
}

fn card<'a>(t: &Theme) -> Block<'a> {
    Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(t.faint))
        .padding(Padding::horizontal(1))
}

/// Cut to a display width, with an ellipsis when something is lost.
fn fit(s: &str, width: usize) -> String {
    if Span::raw(s).width() <= width {
        return s.to_string();
    }
    let mut out = String::new();
    for c in s.chars() {
        if Span::raw(format!("{out}{c}")).width() + 1 > width {
            break;
        }
        out.push(c);
    }
    out + "…"
}

pub fn draw(f: &mut Frame, app: &App) {
    let t = &app.theme;
    let area = f.area().inner(ratatui::layout::Margin { horizontal: 1, vertical: 0 });
    let [tabs, _, head, list, status, keys] = Layout::vertical([
        Constraint::Length(1), Constraint::Length(1), Constraint::Length(4),
        Constraint::Min(3), Constraint::Length(1), Constraint::Length(1),
    ]).areas(area);

    draw_tabs(f, app, tabs);
    draw_head(f, app, head);
    draw_list(f, app, list);

    let line = if let Some(what) = &app.busy {
        Line::from(vec![SPINNER[app.tick % SPINNER.len()].fg(t.accent), format!(" {what}").fg(t.muted)])
    } else if let Some((tone, text)) = &app.status {
        let (icon, color) = match tone { Tone::Good => ("󰄬", t.good), Tone::Bad => ("󰅖", t.bad) };
        Line::from(format!("{icon} {}", fit(text, status.width.saturating_sub(4) as usize))).fg(color)
    } else if app.scanning {
        Line::from(vec![SPINNER[app.tick % SPINNER.len()].fg(t.accent), " Looking for devices".fg(t.muted)])
    } else {
        Line::default()
    };
    f.render_widget(Paragraph::new(line), status.inner(ratatui::layout::Margin { horizontal: 1, vertical: 0 }));

    let mut spans = vec![Span::raw(" ")];
    for (k, what) in app.hints() {
        spans.push(Span::from(k).fg(t.accent).bold());
        spans.push(format!(" {what}   ").fg(t.faint));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), keys);

    match &app.popup {
        Some(Popup::Password { ssid, text, show, .. }) => {
            let shown = if *show { text.clone() } else { "•".repeat(text.chars().count()) };
            // Keep the end visible while typing something long.
            let room = 44;
            let skip = shown.chars().count().saturating_sub(room);
            let shown: String = shown.chars().skip(skip).collect();
            popup(f, t, &format!(" 󰌾 {} ", fit(ssid, 36)), vec![
                Line::from("Password".fg(t.muted)),
                Line::from(vec![shown.fg(t.fg), "█".fg(t.accent)]),
                Line::default(),
                hint_line(t, &[("Enter", "connect"), ("Tab", if *show { "hide" } else { "show" }), ("Esc", "cancel")]),
            ]);
        }
        Some(Popup::Forget { row }) => popup(f, t, " Forget ", vec![
            Line::from(vec!["Forget ".fg(t.fg), fit(&row.title, 36).fg(t.accent).bold(), "?".fg(t.fg)]),
            Line::from("You will have to set it up again to use it.".fg(t.muted)),
            Line::default(),
            hint_line(t, &[("y", "forget"), ("n", "keep")]),
        ]),
        None => {}
    }
}

fn hint_line(t: &Theme, hints: &[(&'static str, &'static str)]) -> Line<'static> {
    Line::from(hints.iter().flat_map(|(k, w)| [k.fg(t.accent).bold(), format!(" {w}   ").fg(t.faint)]).collect::<Vec<_>>())
}

fn popup(f: &mut Frame, t: &Theme, title: &str, lines: Vec<Line>) {
    let a = f.area();
    let (w, h) = (52.min(a.width), (lines.len() as u16 + 4).min(a.height));
    let r = Rect::new((a.width - w) / 2, (a.height - h) / 2, w, h);
    f.render_widget(Clear, r);
    let block = card(t).border_style(Style::new().fg(t.accent)).padding(Padding::new(2, 2, 1, 1))
        .title(Span::from(title.to_string()).fg(t.accent).bold());
    f.render_widget(Paragraph::new(lines).block(block), r);
}

fn draw_tabs(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let mut spans = Vec::new();
    for p in Page::ALL {
        let (icon, name) = label(p);
        if p == app.page {
            spans.push("\u{e0b6}".fg(t.accent));
            spans.push(format!("{icon}  {name}").fg(t.bg).bg(t.accent).bold());
            spans.push("\u{e0b4}".fg(t.accent));
        } else {
            spans.push(format!(" {icon}  {name} ").fg(t.muted));
        }
        spans.push(Span::raw("  "));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
    if app.page != Page::Sound && let Some(Ok(s)) = app.snapshot() {
        let state = if s.powered { "󰔡 on ".fg(t.good) } else { "󰨙 off ".fg(t.faint) };
        f.render_widget(Paragraph::new(Line::from(state)).alignment(Alignment::Right), area);
    }
}

fn draw_head(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let (icon, _) = label(app.page);
    let lines = match app.snapshot() {
        None => vec![Line::from("Loading…".fg(t.faint))],
        Some(Err(e)) => vec![Line::from(format!("󰀦  {e}").fg(t.bad))],
        Some(Ok(s)) => {
            let on = s.rows.iter().any(|r| r.active);
            let width = area.width.saturating_sub(8) as usize;
            vec![
                Line::from(vec![
                    format!("{icon}  ").fg(if on { t.accent } else { t.faint }),
                    fit(&s.headline, width).fg(if on { t.fg } else { t.muted }).bold(),
                ]),
                Line::from(format!("   {}", fit(&s.detail, width)).fg(t.muted)),
            ]
        }
    };
    f.render_widget(Paragraph::new(lines).block(card(t)), area);
}

fn draw_list(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let block = card(t).padding(Padding::ZERO);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let Some(Ok(s)) = app.snapshot() else { return };
    if s.rows.is_empty() {
        let text = if s.powered { "Nothing found yet" } else { "󰤂" };
        let [_, mid, _] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1), Constraint::Fill(1)]).areas(inner);
        f.render_widget(Paragraph::new(text.fg(t.faint)).alignment(Alignment::Center), mid);
        return;
    }

    let mut lines: Vec<Line> = Vec::new();
    let (mut top, mut bottom) = (0, 0);
    let mut section = "";
    for (i, row) in s.rows.iter().enumerate() {
        let start = lines.len();
        if row.section != section {
            if !section.is_empty() {
                lines.push(Line::default());
            }
            lines.push(Line::from(format!("  {}", row.section).fg(t.faint).add_modifier(Modifier::BOLD)));
            section = row.section;
        }
        if i == app.selected {
            // Scrolling to a section's first row brings its heading along.
            (top, bottom) = (start, lines.len());
        }
        lines.push(draw_row(t, row, i == app.selected, inner.width as usize));
    }

    let height = inner.height as usize;
    let mut offset = app.offset.get().min(lines.len().saturating_sub(height));
    offset = offset.min(top).max((bottom + 1).saturating_sub(height));
    app.offset.set(offset);
    let more = lines.len() > offset + height;
    f.render_widget(Paragraph::new(lines.into_iter().skip(offset).take(height).collect::<Vec<_>>()), inner);
    for (show, y, arrow) in [(offset > 0, area.y, " ↑ "), (more, area.bottom() - 1, " ↓ ")] {
        if show {
            f.render_widget(Paragraph::new(arrow.fg(t.accent)), Rect::new(area.right().saturating_sub(6), y, 3, 1));
        }
    }
}

fn draw_row(t: &Theme, row: &Row, selected: bool, width: usize) -> Line<'static> {
    let mut meter: Vec<Span> = Vec::new();
    match row.meter {
        Meter::None => {}
        Meter::Signal(s) => {
            let icon = ["󰤯", "󰤟", "󰤢", "󰤥", "󰤨"][(s as usize / 20).min(4)];
            let c = if s >= 60 { t.good } else if s >= 35 { t.warn } else { t.bad };
            meter.push(icon.fg(c));
            meter.push(format!(" {s:>3}%").fg(t.muted));
        }
        Meter::Battery(b) => {
            let icon = ["󰁺", "󰁻", "󰁼", "󰁽", "󰁾", "󰁿", "󰂀", "󰂁", "󰂂", "󰁹"][(b as usize / 10).min(9)];
            meter.push(icon.fg(if b > 30 { t.good } else if b > 15 { t.warn } else { t.bad }));
            meter.push(format!(" {b:>3}%").fg(t.muted));
        }
        Meter::Volume(v, muted) => {
            let full = (v.min(100) as usize * BAR + 50) / 100;
            let c = if muted || row.dim { t.faint } else if v > 100 { t.warn } else { t.accent };
            meter.push("━".repeat(full).fg(c));
            meter.push("─".repeat(BAR - full).fg(t.faint));
            meter.push(if muted { "  󰝟 ".fg(t.bad) } else { format!(" {v:>3}%").fg(if row.dim { t.faint } else { t.muted }) });
        }
    }
    let meter_w: usize = meter.iter().map(Span::width).sum();

    // marker(2) icon+gap(3) title … tag gap meter margin(1)
    let room = width.saturating_sub(2 + 3 + meter_w + 1 + 2);
    let tag = fit(&row.tag, room / 2);
    let title = fit(&row.title, room.saturating_sub(Span::raw(&tag).width() + 2));
    let pad = room.saturating_sub(Span::raw(&tag).width() + Span::raw(&title).width());

    let color = if row.active { t.accent } else if row.dim { t.faint } else { t.fg };
    let mut spans = vec![
        if selected { "▌ ".fg(t.accent) } else { Span::raw("  ") },
        format!("{}  ", row.icon).fg(if row.active { t.accent } else { t.faint }),
        if row.active || selected { title.fg(color).bold() } else { title.fg(color) },
        Span::raw(" ".repeat(pad)),
        tag.fg(if row.active { t.good } else { t.faint }),
        Span::raw("  "),
    ];
    spans.extend(meter);
    spans.push(Span::raw(" "));
    let line = Line::from(spans);
    if selected { line.bg(t.selection) } else { line }
}
