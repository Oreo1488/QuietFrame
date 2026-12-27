use super::{layer, Ui};
use anyhow::{ensure, Result};
use gtk::{gio, glib, prelude::*};
use quietframe_omarchy::{
    desktop::{Desktop, Pause, Sequence, Step},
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
    pub message: Cell<&'static str>,
    task: RefCell<Option<glib::JoinHandle<()>>>,
    monitor: RefCell<Option<gio::FileMonitor>>,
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
        let mut prefs = if desktop {
            self.paths.first_desktop(&self.paths.prefs()?)?.prefs
        } else {
            self.paths.prefs()?
        };
        prefs.photos.beige = self.prefs.borrow().photos.beige;
        self.prefs.replace(prefs);
        self.desktop.set(desktop);
        self.dirty.set(false);
        self.index.set(None);
        self.tab(0);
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
        }
        self.play.enabled.set(true);
        self.desktop_status("Подготовка обоев…");
        let weak = Rc::downgrade(self);
        let smooth = prefs.smooth;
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
                let result = gio::spawn_blocking(move || {
                    let step = seq.step(size);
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
                        ui.play.background.borrow_mut().show(surface, smooth);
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
                            interval
                                .saturating_sub(start.elapsed())
                                .max(Duration::from_millis(500))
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
        if let Some(d) = gtk::gdk::Display::default() {
            let weak = Rc::downgrade(self);
            d.connect_monitor_added(move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    ui.play.background.borrow_mut().sync(false)
                }
            });
            let weak = Rc::downgrade(self);
            d.connect_monitor_removed(move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    ui.play.background.borrow_mut().sync(false)
                }
            });
        }
        // Omarchy restarts swaybg after replacing its symlink. Remap our
        // surface after that change, even for a single-photo collection.
        let file = gio::File::for_path(&self.paths.fallback);
        if let Some(parent) = file.parent() {
            if let Ok(monitor) =
                parent.monitor_directory(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)
            {
                let weak = Rc::downgrade(self);
                let pending = RefCell::new(None::<glib::JoinHandle<()>>);
                monitor.connect_changed(move |_, changed, other, _| {
                    if changed != &file && other != Some(&file) {
                        return;
                    }
                    if let Some(task) = pending.take() {
                        task.abort();
                    }
                    let weak = weak.clone();
                    pending.replace(Some(glib::spawn_future_local(async move {
                        glib::timeout_future(Duration::from_millis(1000)).await;
                        if let Some(ui) = weak.upgrade() {
                            ui.play.background.borrow_mut().sync(true);
                        }
                    })));
                });
                self.play.monitor.replace(Some(monitor));
            }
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
