//! Wi-Fi, Bluetooth and sound in one terminal menu.
//! Usage: rice-menu [wifi|bluetooth|sound]

mod app;
mod bluetooth;
mod model;
mod sound;
mod theme;
mod ui;
mod wifi;

use app::{App, Msg};
use model::Page;
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let page = match std::env::args().nth(1).as_deref() {
        None | Some("wifi") => Page::Wifi,
        Some("bluetooth") => Page::Bluetooth,
        Some("sound") => Page::Sound,
        Some(_) => {
            eprintln!("usage: rice-menu [wifi|bluetooth|sound]");
            std::process::exit(2);
        }
    };
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, page);
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, page: Page) -> std::io::Result<()> {
    let (tx, rx) = mpsc::channel();
    let (wake, woken) = mpsc::channel::<()>();
    let watched = Arc::new(Mutex::new(page));

    // Keep the visible page fresh.
    let (out, current) = (tx.clone(), watched.clone());
    thread::spawn(move || loop {
        let page = *current.lock().unwrap();
        let (snap, every) = match page {
            Page::Wifi => (wifi::fetch(), 4000),
            Page::Bluetooth => (bluetooth::fetch(), 1500),
            Page::Sound => (sound::fetch(), 1000),
        };
        if out.send(Msg::Snapshot(page, snap)).is_err() {
            return;
        }
        if let Err(RecvTimeoutError::Disconnected) = woken.recv_timeout(Duration::from_millis(every)) {
            return;
        }
        while woken.try_recv().is_ok() {}
    });

    let input = tx.clone();
    thread::spawn(move || while let Ok(e) = event::read() {
        let msg = match e {
            Event::Key(k) if k.kind != KeyEventKind::Release => Msg::Key(k),
            Event::Resize(..) => Msg::Redraw,
            _ => continue,
        };
        if input.send(msg).is_err() {
            return;
        }
    });

    let mut app = App::new(page, tx, watched, wake);
    while !app.quit {
        terminal.draw(|f| ui::draw(f, &app))?;
        let wait = Duration::from_millis(if app.animating() { 90 } else { 60_000 });
        match rx.recv_timeout(wait) {
            Ok(msg) => {
                app.handle(msg);
                while !app.quit && let Ok(msg) = rx.try_recv() {
                    app.handle(msg);
                }
            }
            Err(_) => app.tick(),
        }
    }
    Ok(())
}
