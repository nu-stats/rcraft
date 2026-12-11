//! P1.2: the first-run offer of a portable R, shown in the Results pane when
//! no R is found. It shows the pinned version, the download size, where it
//! comes from and R's licence; nothing is fetched before the user's yes. The
//! download and install run on a worker thread with progress and Cancel, so
//! the window never waits on them.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, RichText};
use rcraft_rhost::portable::{self, Control, Offer};
use rcraft_rhost::Env;

use crate::look::Palette;

/// What the worker reports.
enum Msg {
    Progress(u64, u64),
    Installing,
    Done(Result<PathBuf, String>),
}

enum State {
    /// The offer, waiting for a yes.
    Asking,
    Working {
        rx: Receiver<Msg>,
        cancel: Arc<AtomicBool>,
        done: u64,
        total: u64,
        installing: bool,
    },
    Failed(String),
    /// R is installed; the caller starts it.
    Installed,
}

/// The offer and its download.
pub struct PortableOffer {
    offer: Result<Offer, String>,
    state: State,
    show_licence: bool,
}

impl Default for PortableOffer {
    fn default() -> PortableOffer {
        PortableOffer {
            offer: portable::offer().map_err(|e| e.to_string()),
            state: State::Asking,
            show_licence: false,
        }
    }
}

impl PortableOffer {
    /// Whether the download or install is going.
    pub fn is_busy(&self) -> bool {
        matches!(self.state, State::Working { .. })
    }

    /// Takes in the worker's news; true once R is installed (the caller then
    /// starts R again).
    pub fn poll(&mut self, ctx: &egui::Context) -> bool {
        if let State::Working {
            rx,
            done,
            total,
            installing,
            ..
        } = &mut self.state
        {
            loop {
                match rx.try_recv() {
                    Ok(Msg::Progress(d, t)) => {
                        *done = d;
                        *total = t;
                    }
                    Ok(Msg::Installing) => *installing = true,
                    Ok(Msg::Done(Ok(_))) => {
                        self.state = State::Installed;
                        return true;
                    }
                    Ok(Msg::Done(Err(why))) => {
                        self.state = State::Failed(why);
                        return false;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.state = State::Failed("the download stopped unexpectedly".into());
                        return false;
                    }
                }
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        false
    }

    /// Draws the offer, its progress or what went wrong.
    pub fn show(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let offer = match &self.offer {
            Ok(o) => o.clone(),
            Err(why) => {
                ui.label(RichText::new(why).color(pal.dim));
                return;
            }
        };
        ui.add_space(6.0);
        ui.label(RichText::new("Get R for RCraft").strong());
        ui.label(format!(
            "RCraft can download R {} ({}, {}) from {} and set it up in RCraft's own folder, \
             for you only. Nothing is downloaded until you say yes; the file is checked against \
             its pinned SHA-256 before anything runs.",
            offer.pin.version,
            offer.pin.file_name(),
            offer.size_text(),
            offer.pin.host()
        ));
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("R's licence: GPL-2 | GPL-3.").color(pal.dim));
            let label = if self.show_licence {
                "Hide the licence"
            } else {
                "Show the licence"
            };
            if crate::look::link(ui, label).clicked() {
                self.show_licence = !self.show_licence;
            }
        });
        if self.show_licence {
            ui.label(RichText::new(offer.licence).color(pal.dim));
            ui.hyperlink_to(portable::LICENCE_URL, portable::LICENCE_URL);
        }
        ui.add_space(4.0);
        match &self.state {
            State::Asking => {
                if ui
                    .button(format!(
                        "Download and set up R {} ({})",
                        offer.pin.version,
                        offer.size_text()
                    ))
                    .on_hover_text(offer.pin.url.clone())
                    .clicked()
                {
                    self.start(&offer);
                }
            }
            State::Working {
                cancel,
                done,
                total,
                installing,
                ..
            } => {
                if *installing {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Setting up R…");
                    });
                } else {
                    let share = if *total == 0 {
                        0.0
                    } else {
                        (*done as f64 / *total as f64) as f32
                    };
                    ui.add(egui::ProgressBar::new(share).show_percentage());
                    ui.label(
                        RichText::new(format!(
                            "{} of {} MB",
                            done / (1 << 20),
                            total.div_ceil(1 << 20)
                        ))
                        .color(pal.dim),
                    );
                    if ui.button("Cancel").clicked() {
                        cancel.store(true, Ordering::Relaxed);
                    }
                }
            }
            State::Failed(why) => {
                ui.label(RichText::new(why).color(pal.error));
                if ui.button("Try again").clicked() {
                    self.start(&offer);
                }
            }
            State::Installed => {
                ui.label("R is set up. Starting R…");
            }
        }
    }

    fn start(&mut self, offer: &Offer) {
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&cancel);
        let pin = offer.pin.clone();
        // a thread that cannot start (a browser has none) drops `tx`; the job
        // then ends as failed when it is polled, instead of a crash
        let _ = rcraft_core::platform::spawn("rcraft-portable-r", move || {
            let env = Env::from_process();
            let result = (|| {
                let dir = rcraft_rhost::library::app_data_dir(&env)
                    .ok_or("RCraft's folder is not known on this machine")?
                    .join("downloads");
                let file = portable::download(&pin, &dir, &mut |d, t| {
                    let _ = tx.send(Msg::Progress(d, t));
                    if stop.load(Ordering::Relaxed) {
                        Control::Cancel
                    } else {
                        Control::Continue
                    }
                })
                .map_err(|e| e.to_string())?;
                let _ = tx.send(Msg::Installing);
                let installed = portable::install(&pin, &file, &env).map_err(|e| e.to_string());
                let _ = std::fs::remove_file(&file);
                installed
            })();
            let _ = tx.send(Msg::Done(result.map_err(|e: String| e)));
        });
        self.state = State::Working {
            rx,
            cancel,
            done: 0,
            total: offer.pin.bytes,
            installing: false,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Accent;

    #[test]
    fn the_offer_draws_and_fetches_nothing_before_the_yes() {
        let mut offer = PortableOffer::default();
        let ctx = egui::Context::default();
        let pal = Palette::new(Accent::default(), false);
        for _ in 0..2 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| offer.show(ui, &pal));
            });
            assert!(!offer.poll(&ctx));
        }
        assert!(matches!(offer.state, State::Asking));
        assert!(!offer.is_busy());
        if let Ok(o) = &offer.offer {
            assert!(o.pin.url.starts_with("https://"));
            assert!(o.licence.contains("GPL-2 | GPL-3"));
        }
    }

    #[test]
    fn a_failed_worker_is_shown_not_a_crash() {
        let mut offer = PortableOffer::default();
        let (tx, rx) = channel();
        offer.state = State::Working {
            rx,
            cancel: Arc::new(AtomicBool::new(false)),
            done: 0,
            total: 10,
            installing: false,
        };
        let _ = tx.send(Msg::Progress(5, 10));
        let _ = tx.send(Msg::Done(Err("the server answered 404".into())));
        let ctx = egui::Context::default();
        assert!(!offer.poll(&ctx));
        assert!(matches!(offer.state, State::Failed(ref m) if m.contains("404")));
        // a worker that vanished is a message too
        let (tx, rx) = channel::<Msg>();
        drop(tx);
        offer.state = State::Working {
            rx,
            cancel: Arc::new(AtomicBool::new(false)),
            done: 0,
            total: 10,
            installing: false,
        };
        assert!(!offer.poll(&ctx));
        assert!(matches!(offer.state, State::Failed(_)));
    }
}
