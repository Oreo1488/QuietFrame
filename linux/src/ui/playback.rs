use super::{layer, Ui};
use anyhow::{ensure, Context, Result};
use gtk::{gio, glib, prelude::*};
use quietframe_omarchy::{
    desktop::{fullscreen, Desktop, Pause, Sequence, Step},
    Prefs,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Playback {
    pub enabled: Cell<bool>,
    pub pause_fullscreen: Cell<bool>,
    pub message: Cell<&'static str>,
    task: RefCell<Option<glib::JoinHandle<()>>>,
    pub background: RefCell<layer::Background>,
}

impl Playback {
    pub fn stop(&self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.background.borrow_mut().clear();
        self.enabled.set(false);
        self.message.set("");
    }
}

impl Ui {
    pub(super) fn set_fullscreen_pause(&self, enabled: bool) -> Result<()> {
        if self.play.pause_fullscreen.get() != enabled {
            // Persist just this option. Leave any unsaved gallery edits alone.
            let mut desktop = self
                .paths
                .desktop()?
                .context("Не найдены настройки рабочего стола")?;
            desktop.pause_fullscreen = enabled;
            self.paths.save_desktop(&desktop)?;
            self.play.pause_fullscreen.set(enabled);
        }
        Ok(())
    }

    async fn fullscreen(&self) -> bool {
        self.play.pause_fullscreen.get()
            && gio::spawn_blocking(fullscreen::active)
                .await
                .unwrap_or(false)
            && self.play.pause_fullscreen.get()
    }

    async fn countdown(&self, mut left: Duration, mut paused: bool) {
        const CHECK: Duration = Duration::from_secs(1);
        let playing = self.play.message.get();
        let mut reported = false;
        loop {
            if paused != reported {
                reported = paused;
                if paused {
                    self.paths.log("Рабочий стол • Пауза • полный экран");
                    self.desktop_status("Пауза • полный экран");
                } else {
                    self.paths
                        .log("Рабочий стол • показ продолжен после полного экрана");
                    self.desktop_status(playing);
                }
            }
            if !paused && left.is_zero() {
                return;
            }
            let start = Instant::now();
            glib::timeout_future(if paused { CHECK } else { left.min(CHECK) }).await;
            let full = self.fullscreen().await;
            if !paused {
                left = left.saturating_sub(start.elapsed());
            }
            paused = full;
        }
    }

    // Keep animation and commit in the same cancellable playback task.
    async fn transition(&self) -> bool {
        let start = Instant::now();
        let mut checked = start;
        loop {
            glib::timeout_future(Duration::from_millis(33)).await;
            if checked.elapsed() >= Duration::from_millis(95) {
                if self.fullscreen().await {
                    self.play.background.borrow().rollback();
                    return false;
                }
                checked = Instant::now();
            }
            if !self.play.background.borrow().tick(start) {
                return true;
            }
        }
    }

    pub(super) fn select_target(self: &Rc<Self>, desktop: bool) -> Result<()> {
        if desktop == self.desktop.get() || self.busy.get() {
            return Ok(());
        }
        if self.dirty.get()
            && !self.dialog(
                "Переключить режим и отменить несохранённые изменения в текущей вкладке?",
                true,
            )
        {
            return Ok(());
        }
        let prefs = if desktop {
            self.paths.first_desktop(&self.paths.prefs()?)?.prefs
        } else {
            self.paths.prefs()?
        };
        self.prefs.replace(prefs);
        self.desktop.set(desktop);
        self.dirty.set(false);
        self.index.set(super::gallery::Filter::All);
        self.reset_preview();
        if self.win.is_visible() {
            self.rescan();
        } else {
            self.ticket.set(0);
        }
        Ok(())
    }

    pub(super) fn toggle_desktop(self: &Rc<Self>, enable: bool) -> Result<()> {
        if enable {
            ensure!(
                self.desktop.get() && !self.scanning.get(),
                "Дождитесь окончания поиска фотографий."
            );
            let prefs = self.prefs.borrow().clone();
            ensure!(
                self.photos
                    .borrow()
                    .iter()
                    .any(|f| !prefs.photos.exclude.contains(&f.path)),
                "Отметьте хотя бы одно фото для рабочего стола."
            );
            layer::check()?;
            if !self.play.enabled.get() && !self.dialog(
                "Включить слайд-шоу на рабочем столе?\n\nОдин кадр появится на всех мониторах. QuietFrame останется в трее, если он доступен. При отключении вернётся фон темы Omarchy.",true){return Ok(());}
            self.paths.save_desktop(&Desktop {
                enabled: true,
                pause_fullscreen: self.play.pause_fullscreen.get(),
                prefs: prefs.clone(),
            })?;
            self.dirty.set(false);
            self.start_desktop(prefs);
        } else {
            if let Some(mut cfg) = self.paths.desktop()? {
                cfg.enabled = false;
                self.paths.save_desktop(&cfg)?;
            }
            self.play.stop();
            self.paths.log("Рабочий стол • показ отключён");
        }
        self.status();
        Ok(())
    }
    pub(super) fn next_desktop(self: &Rc<Self>) -> Result<()> {
        ensure!(self.play.enabled.get(), "Показ на рабочем столе выключен.");
        layer::check()?;
        if let Some(cfg) = self.paths.desktop()?.filter(|cfg| cfg.enabled) {
            self.start_desktop(cfg.prefs);
        }
        Ok(())
    }
    pub(super) fn desktop_status(&self, msg: &'static str) {
        if self.play.message.replace(msg) != msg && self.desktop.get() {
            self.status();
        }
    }

    pub(super) fn start_desktop(self: &Rc<Self>, prefs: Prefs) {
        if let Some(old) = self.play.task.take() {
            old.abort();
            self.play.background.borrow().rollback();
        }
        self.play.enabled.set(true);
        self.desktop_status("Подготовка обоев…");
        let weak = Rc::downgrade(self);
        let style = (prefs.smooth, prefs.blur_transition);
        let paths = self.paths.clone();
        let mut seq = Sequence::new(&paths, prefs);
        let task = glib::spawn_future_local(async move {
            // Coalesce repeated F6 presses before allocating a full-size frame.
            glib::timeout_future(Duration::from_millis(100)).await;
            loop {
                // Never hold the UI during decoding or a timeout. Aborting the
                // future discards a stale result without advancing the queue.
                let size = layer::size();
                let start = Instant::now();
                let Some(ui) = weak.upgrade() else { return };
                let auto_pause = ui.play.pause_fullscreen.get();
                drop(ui);
                let result = gio::spawn_blocking(move || {
                    let step = seq.step(size, auto_pause);
                    (seq, step)
                })
                .await;
                let Some(ui) = weak.upgrade() else { return };
                let Ok((next, step)) = result else {
                    ui.desktop_status("Ошибка декодера");
                    paths.log("Рабочий стол • ошибка декодера");
                    return;
                };
                seq = next;
                let delay = match step {
                    Ok(Step::Wait(reason)) => {
                        let msg = match reason {
                            Pause::Fullscreen => {
                                ui.countdown(Duration::ZERO, true).await;
                                continue;
                            }
                            Pause::Lock => "Пауза • блокировка",
                            Pause::Display => "Пауза • дисплей",
                            Pause::Battery => "Пауза • заряд ≤ 15%",
                        };
                        if ui.play.message.get() != msg {
                            paths.log(&format!("Рабочий стол • {msg}"));
                        }
                        ui.desktop_status(msg);
                        Duration::from_secs(if reason == Pause::Battery { 15 } else { 3 })
                    }
                    Ok(Step::Frame {
                        pixels,
                        interval,
                        single,
                        low,
                    }) => {
                        let (width, height) = pixels.dimensions();
                        let surface =
                            layer::surface(pixels.into_raw(), width as i32, height as i32);
                        let Ok(surface) = surface else {
                            ui.desktop_status("Ошибка вывода");
                            paths.log("Рабочий стол • не удалось создать поверхность");
                            return;
                        };
                        let effect = layer::Effect::new(style.0, style.1, ui.look.get().reduce);
                        if ui.fullscreen().await {
                            drop(surface);
                            ui.countdown(Duration::ZERO, true).await;
                            continue;
                        }
                        let animated = ui.play.background.borrow_mut().show(surface, effect);
                        if animated && !ui.transition().await {
                            ui.countdown(Duration::ZERO, true).await;
                            continue;
                        }
                        if let Err(e) = seq.commit(&paths) {
                            paths.log(&format!("Рабочий стол • очередь • {e:#}"));
                        }
                        paths.log(&format!(
                            "Рабочий стол • новый кадр • {} с",
                            interval.as_secs()
                        ));
                        ui.desktop_status(if single {
                            "Одно фото"
                        } else if low {
                            "Пауза • заряд ≤ 15%"
                        } else {
                            "Показ включён"
                        });
                        if single {
                            return;
                        }
                        if low {
                            Duration::from_secs(15)
                        } else {
                            let remaining = interval
                                .saturating_sub(start.elapsed())
                                .max(Duration::from_millis(500));
                            ui.countdown(remaining, false).await;
                            continue;
                        }
                    }
                    Err(e) => {
                        paths.log(&format!("Рабочий стол • {e:#}"));
                        ui.desktop_status("Нет доступных фото");
                        Duration::from_secs(60)
                    }
                };
                drop(ui);
                glib::timeout_future(delay).await;
            }
        });
        self.play.task.replace(Some(task));
    }

    pub(super) fn attach_desktop(self: &Rc<Self>, cfg: Option<Desktop>) {
        self.play
            .pause_fullscreen
            .set(cfg.as_ref().is_none_or(|d| d.pause_fullscreen));
        if let Some(d) = gtk::gdk::Display::default() {
            let weak = Rc::downgrade(self);
            d.connect_monitor_added(move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    ui.play.background.borrow_mut().sync()
                }
            });
            let weak = Rc::downgrade(self);
            d.connect_monitor_removed(move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    ui.play.background.borrow_mut().sync()
                }
            });
        }
        if let Some(d) = cfg.filter(|d| d.enabled) {
            self.play.enabled.set(true);
            if let Err(e) = layer::check() {
                self.paths.log(&format!("Рабочий стол • {e:#}"));
                self.desktop_status("См. журнал");
            } else {
                self.start_desktop(d.prefs);
            }
        }
    }
}
