//! State and key handling.

use crate::model::{Kind, Meter, Page, Row, Snapshot};
use crate::theme::Theme;
use crate::{bluetooth, sound, wifi};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::cell::Cell;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;

pub enum Msg {
    Key(KeyEvent),
    Redraw,
    Snapshot(Page, Result<Snapshot, String>),
    Done(Result<String, String>),
    /// A saved network needs a (new) password.
    AskPassword { ssid: String },
}

pub enum Tone {
    Good,
    Bad,
}

pub enum Popup {
    Password { ssid: String, text: String, show: bool },
    Forget { row: Row },
}

pub struct App {
    pub theme: Theme,
    pub page: Page,
    pub snaps: [Option<Result<Snapshot, String>>; 3],
    pub selected: usize,
    pub offset: Cell<usize>,
    pub popup: Option<Popup>,
    pub busy: Option<String>,
    pub status: Option<(Tone, String)>,
    pub scanning: bool,
    pub tick: usize,
    pub quit: bool,
    scan: Option<bluetooth::Scan>,
    greeted: [bool; 3],
    /// The page was just opened: start on the active row.
    fresh: bool,
    tx: Sender<Msg>,
    /// Page the refresh thread should watch, and how to wake it early.
    watched: Arc<Mutex<Page>>,
    wake: Sender<()>,
}

impl App {
    pub fn new(page: Page, tx: Sender<Msg>, watched: Arc<Mutex<Page>>, wake: Sender<()>) -> Self {
        App {
            theme: Theme::load(), page, snaps: [None, None, None], selected: 0, offset: Cell::new(0),
            popup: None, busy: None, status: None, scanning: false, tick: 0, quit: false,
            scan: None, greeted: [false; 3], fresh: true, tx, watched, wake,
        }
    }

    pub fn snapshot(&self) -> Option<&Result<Snapshot, String>> {
        self.snaps[self.page as usize].as_ref()
    }

    fn rows(&self) -> &[Row] {
        match self.snapshot() {
            Some(Ok(s)) => &s.rows,
            _ => &[],
        }
    }

    fn powered(&self) -> bool {
        matches!(self.snapshot(), Some(Ok(s)) if s.powered)
    }

    pub fn animating(&self) -> bool {
        self.busy.is_some() || self.scanning
    }

    pub fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if self.scanning && !self.scan.as_mut().is_some_and(|s| s.running()) {
            self.scanning = false;
            self.scan = None;
        }
    }

    pub fn hints(&self) -> Vec<(&'static str, &'static str)> {
        let row = self.rows().get(self.selected);
        let mut h = Vec::new();
        match row.map(|r| (&r.kind, r.active)) {
            Some((Kind::Network { .. }, true)) | Some((Kind::Device { .. }, true)) => h.push(("Enter", "disconnect")),
            Some((Kind::Device { paired: false, .. }, _)) => h.push(("Enter", "pair")),
            Some((Kind::Network { .. } | Kind::Device { .. }, _)) => h.push(("Enter", "connect")),
            Some((Kind::Sink(_) | Kind::Source(_), _)) => h.push(("Enter", "use")),
            _ => {}
        }
        match row.map(|r| &r.kind) {
            Some(Kind::Network { uuid: Some(_), .. }) => h.extend([("a", "auto-join"), ("x", "forget")]),
            Some(Kind::Device { paired: true, .. }) => h.push(("x", "forget")),
            Some(Kind::Sink(_) | Kind::Source(_) | Kind::App(_)) => h.extend([("←→", "volume"), ("m", "mute")]),
            _ => {}
        }
        if self.page != Page::Sound {
            if self.powered() {
                h.push(("r", "scan"));
            }
            h.push(("p", "power"));
        }
        h.extend([("Tab", "next"), ("q", "quit")]);
        h
    }

    pub fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Redraw => {}
            Msg::Key(k) => self.key(k),
            Msg::Snapshot(page, snap) => self.update(page, snap),
            Msg::AskPassword { ssid } => {
                self.busy = None;
                self.popup = Some(Popup::Password { ssid, text: String::new(), show: false });
            }
            Msg::Done(r) => {
                self.busy = None;
                self.status = match r {
                    Ok(s) if s.is_empty() => None,
                    Ok(s) => Some((Tone::Good, s)),
                    Err(e) => Some((Tone::Bad, e)),
                };
                self.refresh();
            }
        }
    }

    fn refresh(&self) {
        let _ = self.wake.send(());
    }

    fn update(&mut self, page: Page, snap: Result<Snapshot, String>) {
        let keep = (page == self.page).then(|| self.rows().get(self.selected).cloned()).flatten();
        // At the top, follow whatever comes first rather than one particular row.
        let pinned = self.selected > 0;
        let usable = matches!(&snap, Ok(s) if s.powered);
        let connected = matches!(&snap, Ok(s) if s.rows.iter().any(|r| r.active));
        self.snaps[page as usize] = Some(snap);
        if page != self.page {
            return;
        }
        let found = keep.filter(|_| pinned).and_then(|k| self.rows().iter().position(|r| r.same(&k)));
        self.selected = found.unwrap_or(self.selected).min(self.rows().len().saturating_sub(1));
        if self.fresh && usable {
            self.fresh = false;
            self.select_active();
        }

        // Look around once on opening. Bluetooth scanning makes wireless audio
        // stutter, so that one waits for `r` when something is connected.
        if usable && !self.greeted[page as usize] {
            self.greeted[page as usize] = true;
            match page {
                Page::Wifi => {
                    let wake = self.wake.clone();
                    thread::spawn(move || { let _ = wifi::scan(); let _ = wake.send(()); });
                }
                Page::Bluetooth if !connected => self.start_scan(),
                _ => {}
            }
        }
    }

    fn select_active(&mut self) {
        self.selected = self.rows().iter().position(|r| r.active).unwrap_or(0);
    }

    fn start_scan(&mut self) {
        self.scan = None; // ends a previous one first
        self.scan = bluetooth::Scan::start();
        self.scanning = self.scan.is_some();
    }

    fn go(&mut self, page: Page) {
        if page == self.page {
            return;
        }
        self.page = page;
        self.fresh = self.snapshot().is_none();
        self.select_active();
        self.offset.set(0);
        self.status = None;
        if page != Page::Bluetooth && self.busy.is_none() {
            self.scan = None;
            self.scanning = false;
        }
        *self.watched.lock().unwrap() = page;
        self.refresh();
    }

    /// Run something slow without freezing the UI. One at a time.
    fn work(&mut self, what: String, job: impl FnOnce() -> Msg + Send + 'static) {
        if self.busy.is_some() {
            return;
        }
        self.status = None;
        self.busy = Some(what);
        let tx = self.tx.clone();
        thread::spawn(move || { let _ = tx.send(job()); });
    }

    /// Run something quick right away.
    fn quick(&mut self, result: Result<String, String>) {
        self.status = result.err().map(|e| (Tone::Bad, e));
        self.refresh();
    }

    fn key(&mut self, k: KeyEvent) {
        if k.modifiers.contains(KeyModifiers::CONTROL) {
            if k.code == KeyCode::Char('c') {
                self.quit = true;
            }
            return;
        }
        if self.popup.is_some() {
            return self.popup_key(k.code);
        }
        let last = self.rows().len().saturating_sub(1);
        let row = self.rows().get(self.selected).cloned();
        match k.code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Tab => self.go(Page::ALL[(self.page as usize + 1) % 3]),
            KeyCode::BackTab => self.go(Page::ALL[(self.page as usize + 2) % 3]),
            KeyCode::Char(c @ '1'..='3') => self.go(Page::ALL[c as usize - '1' as usize]),
            KeyCode::Down | KeyCode::Char('j') => self.selected = (self.selected + 1).min(last),
            KeyCode::Up | KeyCode::Char('k') => self.selected = self.selected.saturating_sub(1),
            KeyCode::Home | KeyCode::Char('g') => self.selected = 0,
            KeyCode::End | KeyCode::Char('G') => self.selected = last,
            KeyCode::Char('p') if self.page != Page::Sound && self.snapshot().is_some() => self.power(),
            KeyCode::Char('r') if self.powered() => match self.page {
                Page::Wifi => self.work("Scanning".into(), || Msg::Done(wifi::scan().map(|_| String::new()))),
                Page::Bluetooth => { self.status = None; self.start_scan() }
                Page::Sound => {}
            },
            code => if let Some(row) = row { self.row_key(code, row) },
        }
    }

    fn power(&mut self) {
        let (on, page) = (!self.powered(), self.page);
        let name = if page == Page::Wifi { "Wi-Fi" } else { "Bluetooth" };
        if page == Page::Bluetooth {
            self.scan = None;
            self.scanning = false;
        }
        // Look around again after switching back on.
        self.greeted[page as usize] = false;
        self.work(format!("Turning {name} {}", if on { "on" } else { "off" }), move || {
            let r = if page == Page::Wifi { wifi::power(on) } else { bluetooth::power(on) };
            Msg::Done(r.map(|_| String::new()))
        });
    }

    fn row_key(&mut self, code: KeyCode, row: Row) {
        let title = row.title.clone();
        match (code, &row.kind) {
            (KeyCode::Enter, Kind::Network { .. }) => self.network(row),
            (KeyCode::Enter, Kind::Device { mac, paired }) => {
                let (mac, paired, active) = (mac.clone(), *paired, row.active);
                let what = if active { "Disconnecting" } else if paired { "Connecting to" } else { "Pairing with" };
                self.work(format!("{what} {title}"), move || Msg::Done(if active {
                    bluetooth::disconnect(&mac).map(|_| format!("Disconnected {title}"))
                } else {
                    let r = if paired { bluetooth::connect(&mac) } else { bluetooth::pair(&mac) };
                    r.map(|_| format!("Connected to {title}"))
                }));
            }
            (KeyCode::Enter, Kind::Sink(_) | Kind::Source(_)) => self.quick(sound::set_default(&row.kind)),
            (KeyCode::Char('m'), k @ (Kind::Sink(_) | Kind::Source(_) | Kind::App(_))) => self.quick(sound::toggle_mute(k)),
            (KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l' | '-' | '+' | '='), _) => {
                let Meter::Volume(now, muted) = row.meter else { return };
                let up = matches!(code, KeyCode::Right | KeyCode::Char('l' | '+' | '='));
                let next = sound::step(now, up);
                let r = sound::set_volume(&row.kind, next);
                // Show it at once so holding the key counts up smoothly.
                if r.is_ok() && let Some(Ok(s)) = &mut self.snaps[self.page as usize] {
                    s.rows[self.selected].meter = Meter::Volume(next, muted);
                }
                self.quick(r);
            }
            (KeyCode::Char('a'), Kind::Network { uuid: Some(uuid), auto, .. }) => {
                let r = wifi::set_auto(uuid, !auto);
                let ok = r.is_ok();
                self.quick(r);
                if ok {
                    self.status = Some((Tone::Good, if *auto {
                        format!("{title} will only connect when you pick it")
                    } else {
                        format!("{title} will connect automatically")
                    }));
                }
            }
            (KeyCode::Char('x'), Kind::Network { uuid: Some(_), .. } | Kind::Device { paired: true, .. })
                if self.busy.is_none() => self.popup = Some(Popup::Forget { row }),
            _ => {}
        }
    }

    fn network(&mut self, row: Row) {
        let Kind::Network { ssid, uuid, secured, enterprise, in_range, .. } = row.kind else { return };
        if self.busy.is_some() {
            return;
        }
        if row.active {
            return self.work(format!("Disconnecting {ssid}"), move || {
                Msg::Done(wifi::disconnect().map(|_| format!("Disconnected {ssid}")))
            });
        }
        if !in_range {
            self.status = Some((Tone::Bad, format!("{ssid} is out of range")));
            return;
        }
        match uuid {
            Some(uuid) => self.work(format!("Connecting to {ssid}"), move || match wifi::connect_saved(&uuid) {
                Ok(_) => Msg::Done(Ok(format!("Connected to {ssid}"))),
                Err(e) if secured && !enterprise && wifi::wants_password(&e) => Msg::AskPassword { ssid },
                Err(e) => Msg::Done(Err(e)),
            }),
            None if enterprise => self.status =
                Some((Tone::Bad, "This network needs a username: set it up once with nmtui or nmcli".into())),
            None if secured => self.popup = Some(Popup::Password { ssid, text: String::new(), show: false }),
            None => self.work(format!("Connecting to {ssid}"), move || {
                Msg::Done(wifi::connect_new(&ssid, None).map(|_| format!("Connected to {ssid}")))
            }),
        }
    }

    fn popup_key(&mut self, code: KeyCode) {
        match (&mut self.popup, code) {
            (Some(Popup::Password { text, .. }), KeyCode::Char(c)) => text.push(c),
            (Some(Popup::Password { text, .. }), KeyCode::Backspace) => { text.pop(); }
            (Some(Popup::Password { show, .. }), KeyCode::Tab) => *show = !*show,
            (Some(Popup::Password { ssid, text, .. }), KeyCode::Enter) if !text.is_empty() => {
                let (ssid, password) = (ssid.clone(), text.clone());
                self.popup = None;
                self.work(format!("Connecting to {ssid}"), move || {
                    Msg::Done(match wifi::connect_new(&ssid, Some(&password)) {
                        Ok(_) => Ok(format!("Connected to {ssid}")),
                        Err(e) if wifi::wants_password(&e) => Err(format!("Wrong password for {ssid}")),
                        Err(e) => Err(e),
                    })
                });
            }
            (Some(Popup::Forget { row }), KeyCode::Char('y')) => {
                let (title, kind) = (row.title.clone(), row.kind.clone());
                self.popup = None;
                self.work(format!("Forgetting {title}"), move || {
                    let r = match &kind {
                        Kind::Network { uuid: Some(uuid), .. } => wifi::forget(uuid),
                        Kind::Device { mac, .. } => bluetooth::forget(mac),
                        _ => Ok(String::new()),
                    };
                    Msg::Done(r.map(|_| format!("Forgot {title}")))
                });
            }
            (Some(Popup::Forget { .. }), KeyCode::Char('n' | 'q')) | (_, KeyCode::Esc) => self.popup = None,
            _ => {}
        }
    }
}
