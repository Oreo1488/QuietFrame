mod gallery;
mod layer;
mod media;
mod panels;
mod playback;
mod theme;
mod tray;
use anyhow::Result;
use gtk::{
    gdk, glib,
    prelude::*,
    Box as Panel,
    Orientation::{Horizontal as H, Vertical as V},
};
use quietframe::{scan, Photo, MODES};
use quietframe_omarchy::{integration, Paths, Prefs};
use std::{
    cell::{Cell, RefCell},
    fs,
    path::Path,
    rc::Rc,
    time::Duration,
};
const PAGE: usize = 18;

struct Ui {
    paths: Paths,
    desktop: Cell<bool>,
    targets: [gtk::Button; 2],
    next: gtk::Button,
    play: playback::Playback,
    tray_actions: RefCell<Vec<gtk::MenuItem>>,
    prefs: RefCell<Prefs>,
    win: gtk::ApplicationWindow,
    css: gtk::CssProvider,
    stage: Panel,
    library: Panel,
    headline: gtk::Label,
    sub: gtk::Label,
    look: Cell<theme::Look>,
    preview_task: RefCell<Option<glib::JoinHandle<()>>>,
    panel: Cell<bool>,
    message: gtk::Label,
    stat: gtk::Label,
    apply: gtk::Button,
    stop: gtk::Button,
    save: gtk::Button,
    index: Cell<gallery::Filter>,
    selection: Cell<usize>,
    photos: RefCell<Vec<Photo>>,
    ticket: Cell<u64>,
    loader: media::Loader,
    expanded: Cell<bool>,
    aspect: f64,
    scanning: Cell<bool>,
    dirty: Cell<bool>,
    busy: Cell<bool>,
}
fn label(text: &str, style: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.);
    l.style_context().add_class(style);
    l
}
fn ellipsis(l: &gtk::Label) {
    l.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    l.set_width_chars(3);
}
fn button(text: &str, style: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    b.style_context().add_class(style);
    b
}
fn nav(title: &str, icon: &str) -> gtk::Button {
    let b = gtk::Button::new();
    b.style_context().add_class("nav");
    let row = section(H, 9, 0, "nav-row");
    let img = gtk::Image::from_icon_name(Some(icon), gtk::IconSize::Button);
    push(&row, &img, false);
    let l = label(title, "nav-label");
    ellipsis(&l);
    push(&row, &l, true);
    b.add(&row);
    b
}
fn section(axis: gtk::Orientation, space: i32, pad: u32, class: &str) -> Panel {
    let b = Panel::new(axis, space);
    if !matches!(class, "bar" | "sheet") {
        b.set_border_width(pad);
    }
    b.style_context().add_class(class);
    b
}
fn push(container: &Panel, w: &impl IsA<gtk::Widget>, fill: bool) {
    container.pack_start(w, fill, fill, 0);
}
fn scroll(w: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let sc = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    sc.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    sc.add(w);
    sc
}
fn clear(box_: &Panel) {
    for child in box_.children() {
        box_.remove(&child);
    }
}
fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
fn connect(b: &gtk::Button, ui: &Rc<Ui>, f: impl Fn(&Rc<Ui>) + 'static) {
    let weak = Rc::downgrade(ui);
    b.connect_clicked(move |_| {
        if let Some(me) = weak.upgrade() {
            f(&me)
        }
    });
}
fn job<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    let mut done = Some(done);
    glib::timeout_add_local(Duration::from_millis(40), move || match rx.try_recv() {
        Ok(result) => {
            done.take().unwrap()(result);
            glib::ControlFlow::Break
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
        Err(_) => glib::ControlFlow::Break,
    });
}
impl Ui {
    fn build(app: &gtk::Application, paths: Paths, prefs: Prefs) -> Rc<Self> {
        let win = gtk::ApplicationWindow::new(app);
        win.set_title("QuietFrame  •  Omarchy");
        win.set_default_size(1260, 778);
        win.set_size_request(890, 540);
        win.set_widget_name("qf");
        win.set_icon_name(Some("quietframe"));
        let screen = gdk::Screen::default().unwrap();
        let aspect = gdk::Display::default()
            .and_then(|d| d.primary_monitor().or_else(|| d.monitor(0)))
            .map(|m| {
                let r = m.geometry();
                r.width() as f64 / r.height().max(1) as f64
            })
            .unwrap_or(16. / 9.);
        let css = gtk::CssProvider::new();
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 10,
        );
        let root = section(H, 18, 15, "root");
        win.add(&root);
        let rail = section(V, 8, 0, "rail");
        rail.set_width_request(178);
        push(&root, &rail, false);
        let logo = section(H, 9, 6, "logo");
        let icon = gtk::gdk_pixbuf::PixbufLoader::new();
        icon.set_size(39, 39);
        let _ = icon.write(include_bytes!("../../../docs/images/quietframe.svg"));
        let _ = icon.close();
        push(
            &logo,
            &gtk::Image::from_pixbuf(icon.pixbuf().as_ref()),
            false,
        );
        let brand = section(V, 1, 0, "brandbox");
        push(&brand, &label("QuietFrame", "brand"), false);
        let version = concat!(
            "Omarchy   ·   ",
            env!("CARGO_PKG_VERSION_MAJOR"),
            ".",
            env!("CARGO_PKG_VERSION_MINOR"),
            " β"
        );
        push(&brand, &label(version, "muted"), false);
        push(&logo, &brand, true);
        logo.set_margin_bottom(15);
        push(&rail, &logo, false);
        let targets = [
            nav("Блокировка", "system-lock-screen-symbolic"),
            nav("Рабочий стол", "video-display-symbolic"),
        ];
        push(&rail, &targets[1], false);
        push(&rail, &targets[0], false);
        let head = section(H, 2, 5, "group");
        head.set_margin_top(9);
        push(&head, &label("Фотографии", "caption"), true);
        let refresh = button("↻", "plain");
        refresh.set_tooltip_text(Some("Обновить подборку (F5)"));
        push(&head, &refresh, false);
        push(&rail, &head, false);
        let library = section(V, 4, 0, "sources");
        push(&rail, &scroll(&library), true);
        let appearance = nav("Оформление", "applications-graphics-symbolic");
        push(&rail, &appearance, false);
        let app_body = section(V, 12, 0, "body");
        push(&root, &app_body, true);
        let top = section(H, 8, 2, "top");
        push(&app_body, &top, false);
        let heading = section(V, 3, 2, "heading-box");
        let headline = label("Моя подборка", "heading");
        ellipsis(&headline);
        let sub = label("", "muted");
        ellipsis(&sub);
        push(&heading, &headline, false);
        push(&heading, &sub, false);
        push(&top, &heading, true);
        let add = button("＋  Добавить папку", "raised");
        let files = button("＋  Добавить фото", "secondary");
        let settings = button("Показ", "action");
        for b in [&add, &files, &settings] {
            b.set_valign(gtk::Align::Center);
            push(&top, b, false);
        }
        let stage = section(V, 8, 0, "stage");
        push(&app_body, &stage, true);
        let bar = section(H, 6, 0, "bar");
        push(&app_body, &bar, false);
        let log = button("Журнал", "plain");
        push(&bar, &log, false);
        let next = button("Далее  ›", "raised");
        next.set_tooltip_text(Some("Следующие обои рабочего стола (F6)"));
        push(&bar, &next, false);
        let message = label("", "note");
        ellipsis(&message);
        push(&bar, &message, true);
        let stat = label("", "muted");
        stat.set_margin_end(4);
        push(&bar, &stat, false);
        let apply = button("Включить", "action");
        let stop = button("Отключить", "danger");
        let save = button("Сохранить", "plain");
        save.set_tooltip_text(Some("Сохранить подборку без запуска показа"));
        for b in [&save, &stop, &apply] {
            push(&bar, b, false);
        }
        let look = theme::Look::load(&paths, prefs.photos.beige);
        let u = Rc::new(Ui {
            paths,
            desktop: Cell::new(false),
            targets,
            next,
            play: playback::Playback::default(),
            tray_actions: RefCell::default(),
            prefs: RefCell::new(prefs),
            win,
            css,
            stage,
            library,
            headline,
            sub,
            look: Cell::new(look),
            preview_task: RefCell::default(),
            panel: Cell::new(false),
            message,
            stat,
            apply,
            stop,
            save,
            index: Cell::new(gallery::Filter::All),
            selection: Cell::new(0),
            photos: RefCell::new(vec![]),
            ticket: Cell::new(0),
            loader: media::Loader::new(),
            expanded: Cell::new(false),
            aspect,
            scanning: Cell::new(false),
            dirty: Cell::new(false),
            busy: Cell::new(false),
        });
        u.palette();
        u.status();
        connect(&add, &u, |s| s.choose(true));
        connect(&files, &u, |s| s.choose(false));
        connect(&appearance, &u, |s| s.tab(4));
        connect(&settings, &u, |s| s.tab(1));
        connect(&log, &u, |s| s.tab(3));
        u.drop_target();
        if let Some(settings) = gtk::Settings::default() {
            let weak = Rc::downgrade(&u);
            let theme_ui = weak.clone();
            settings.connect_gtk_application_prefer_dark_theme_notify(move |_| {
                if let Some(ui) = theme_ui.upgrade() {
                    ui.palette();
                }
            });
            settings.connect_gtk_theme_name_notify(move |_| {
                if let Some(ui) = weak.upgrade() {
                    ui.palette();
                }
            });
        }
        for (i, b) in u.targets.iter().enumerate() {
            connect(b, &u, move |s| {
                if let Err(e) = s.select_target(i == 1) {
                    s.dialog(&format!("{e:#}"), false);
                }
            });
        }
        connect(&u.next, &u, Self::skip_photo);
        connect(&refresh, &u, Self::refresh);
        let compact = Cell::new(None);
        u.win.connect_size_allocate(move |_, rect| {
            let small = rect.width() < 1120;
            if compact.replace(Some(small)) != Some(small) {
                add.set_label(if small {
                    "＋ Папка"
                } else {
                    "＋  Добавить папку"
                });
                files.set_label(if small {
                    "＋ Фото"
                } else {
                    "＋  Добавить фото"
                });
            }
        });
        connect(&u.apply, &u, |s| s.change(true));
        connect(&u.save, &u, |s| {
            if s.enabled() {
                s.status();
                return;
            }
            let result = if s.desktop.get() {
                s.paths.save_desktop(&quietframe_omarchy::desktop::Desktop {
                    enabled: false,
                    pause_fullscreen: s.play.pause_fullscreen.get(),
                    prefs: s.prefs.borrow().clone(),
                })
            } else {
                s.paths.save(&s.prefs.borrow())
            };
            match result {
                Err(e) => {
                    s.dialog(&format!("{e:#}"), false);
                }
                Ok(()) => {
                    s.dirty.set(false);
                    s.status();
                    s.note("Сохранено  ·  показ выключен");
                }
            }
        });
        connect(&u.stop, &u, |s| s.change(false));
        let weak = Rc::downgrade(&u);
        u.win.connect_key_press_event(move |_, e| {
            if let Some(s) = weak.upgrade() {
                use gdk::keys::constants::{Escape as ESCAPE, F5, F6};
                match e.keyval() {
                    ESCAPE if s.expanded.get() => {
                        s.expanded.set(false);
                        s.show();
                    }
                    ESCAPE => {
                        s.stop_preview();
                        s.filter(gallery::Filter::All);
                    }
                    gdk::keys::constants::Left => s.move_photo(false, false),
                    gdk::keys::constants::Right => s.move_photo(true, false),
                    gdk::keys::constants::t => s.tab(2),
                    gdk::keys::constants::o => s.choose(false),
                    gdk::keys::constants::p => s.toggle_preview(),
                    F5 => s.refresh(),
                    F6 => s.skip_photo(),
                    _ => return glib::Propagation::Proceed,
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        u
    }
    fn note(&self, text: &str) {
        self.message.set_text(text);
        self.message.set_tooltip_text(Some(text));
    }
    fn enabled(&self) -> bool {
        if self.desktop.get() {
            self.play.enabled.get()
        } else {
            integration::enabled(&self.paths)
        }
    }
    fn refresh(self: &Rc<Self>) {
        self.rescan();
        if self.desktop.get() && self.play.enabled.get() {
            self.skip_photo();
        }
    }
    fn skip_photo(self: &Rc<Self>) {
        if let Err(e) = self.next_desktop() {
            self.dialog(&format!("{e:#}"), false);
        }
    }
    fn status(&self) {
        let enabled = self.enabled();
        let desktop = self.desktop.get();
        for (idx, b) in self.targets.iter().enumerate() {
            if idx == usize::from(desktop) {
                b.style_context().add_class("selected");
            } else {
                b.style_context().remove_class("selected");
            }
        }
        for item in self.tray_actions.borrow().iter() {
            item.set_sensitive(self.play.enabled.get());
        }
        self.next.set_no_show_all(!(desktop && enabled));
        self.next.set_visible(desktop && enabled);
        self.stat.set_text(&if !enabled {
            "○  Показ выключен".to_string()
        } else if desktop {
            format!("●  {}", self.play.message.get())
        } else {
            "●  Показ включён".to_string()
        });
        if enabled {
            self.stat.style_context().add_class("accent")
        } else {
            self.stat.style_context().remove_class("accent")
        }
        self.save.set_no_show_all(enabled);
        self.save.set_visible(!enabled);
        self.save
            .set_sensitive(self.dirty.get() && !self.busy.get());
        self.stop.set_no_show_all(!enabled);
        self.stop.set_visible(enabled);
        self.apply.set_label(if enabled {
            "Применить"
        } else {
            "Включить"
        });
        self.apply
            .set_sensitive(!self.scanning.get() && !self.busy.get());
        self.stop.set_sensitive(!self.busy.get());
        let count = self
            .photos
            .borrow()
            .iter()
            .filter(|f| !self.prefs.borrow().photos.exclude.contains(&f.path))
            .count();
        self.sub.set_text(&format!(
            "{}   ·   В показе {} из {}",
            if desktop {
                "Рабочий стол"
            } else {
                "Блокировка"
            },
            count,
            self.photos.borrow().len()
        ));
        if self.dirty.get() {
            self.note(if enabled {
                "Нажмите «Применить»"
            } else {
                "Есть несохранённые изменения"
            });
        } else {
            let p = self.prefs.borrow();
            self.note(&format!(
                "Сеть {} с    ·    Батарея {} с",
                p.photos.ac, p.photos.battery
            ));
        }
    }
    fn modified(&self) {
        self.dirty.set(true);
        self.status();
    }
    fn dialog(&self, msg: &str, confirm: bool) -> bool {
        let d = gtk::MessageDialog::new(
            Some(&self.win),
            gtk::DialogFlags::MODAL,
            if confirm {
                gtk::MessageType::Question
            } else {
                gtk::MessageType::Warning
            },
            if confirm {
                gtk::ButtonsType::OkCancel
            } else {
                gtk::ButtonsType::Close
            },
            msg,
        );
        d.set_title("QuietFrame");
        let response = d.run();
        d.close();
        response == gtk::ResponseType::Ok
    }
    fn can_quit(&self) -> bool {
        if self.busy.get() {
            return false;
        }
        if !self.dirty.get() {
            return true;
        }
        self.win.present();
        self.dialog("Закрыть QuietFrame без сохранения изменений?", true)
    }
    fn change(self: &Rc<Self>, enable: bool) {
        if self.busy.get() {
            return;
        }
        if self.desktop.get() {
            if let Err(e) = self.toggle_desktop(enable) {
                self.paths.log(&format!("Рабочий стол • {e:#}"));
                self.dialog(&format!("{e:#}"), false);
            }
            return;
        }
        if enable && !integration::enabled(&self.paths) && !self.dialog(
       "Включить показ на экране блокировки?\n\nФото будут видны до ввода пароля. QuietFrame сохранит копию hyprlock.conf и изменит фон и анимации Hyprlock. Отключение вернёт исходный файл.",true){return;}
        let p = self.paths.clone();
        let prefs = self.prefs.borrow().clone();
        self.busy.set(true);
        self.win.set_sensitive(false);
        self.note(if enable {
            "Подготовка первого кадра…"
        } else {
            "Восстановление…"
        });
        let s = self.clone();
        job(
            move || {
                if enable {
                    integration::apply(&p, &prefs)
                } else {
                    integration::disable(&p)
                }
            },
            move |result| {
                s.win.set_sensitive(true);
                s.busy.set(false);
                match result {
                    Ok(()) => {
                        if enable {
                            s.dirty.set(false);
                        }
                        s.status();
                        s.note(if enable {
                            "Сохранено  ·  со следующей блокировки"
                        } else {
                            "Исходный фон восстановлен"
                        });
                    }
                    Err(e) => {
                        s.status();
                        s.paths.log(&format!("{e:#}"));
                        s.dialog(&format!("{e:#}"), false);
                    }
                }
            },
        );
    }
    fn rescan(self: &Rc<Self>) {
        self.scanning.set(true);
        self.reset_preview();
        clear(&self.library);
        self.status();
        self.note("Поиск фотографий…");
        self.expanded.set(false);
        self.selection.set(0);
        clear(&self.stage);
        let loading = label("Поиск фотографий…", "muted");
        loading.set_xalign(0.5);
        push(&self.stage, &loading, true);
        self.stage.show_all();
        let ticket = self.ticket.get() + 1;
        self.ticket.set(ticket);
        let s = self.clone();
        let cfg = self.prefs.borrow().photos.clone();
        job(
            move || scan(&cfg),
            move |photos| {
                if s.ticket.get() != ticket {
                    return;
                }
                s.scanning.set(false);
                s.photos.replace(photos);
                if s.win.is_visible() {
                    s.show();
                }
                s.status();
            },
        );
    }
    fn restore(self: &Rc<Self>) {
        self.win.show_all();
        self.status();
        self.win.present();
        if self.ticket.get() == 0 {
            self.rescan();
        } else {
            self.show();
        }
    }
}

pub fn run(paths: Paths, command: Option<&str>) -> Result<()> {
    let prefs = paths.prefs()?;
    let app = gtk::Application::new(
        Some("io.github.Oreo1488.QuietFrame"),
        gtk::gio::ApplicationFlags::HANDLES_COMMAND_LINE,
    );
    let state = RefCell::new(None::<Rc<Ui>>);
    app.connect_command_line(move |app, cmd| {
        let args = cmd.arguments();
        let option = args.get(1).and_then(|s| s.to_str());
        if state.borrow().is_none() {
            if matches!(option, Some("--next" | "--desktop-disable")) {
                if option == Some("--desktop-disable") {
                    return match paths.desktop().and_then(|d| {
                        if let Some(mut cfg) = d {
                            cfg.enabled = false;
                            paths.save_desktop(&cfg)
                        } else {
                            Ok(())
                        }
                    }) {
                        Ok(()) => 0,
                        Err(e) => {
                            eprintln!("{e:#}");
                            1
                        }
                    };
                }
                eprintln!("Сначала запустите QuietFrame и включите рабочий стол.");
                return 1;
            }
            let cfg = match paths.desktop() {
                Ok(v) => v,
                Err(e) => {
                    paths.log(&format!("Рабочий стол • {e:#}"));
                    None
                }
            };
            let ui = Ui::build(app, paths.clone(), prefs.clone());
            let has_tray = tray::install(&ui, app);
            if option == Some("--desktop") || cfg.as_ref().is_some_and(|v| v.enabled) {
                let _ = ui.select_target(true);
            }
            ui.attach_desktop(cfg);
            ui.status();
            let s = ui.clone();
            ui.win.connect_delete_event(move |_, _| {
                if s.busy.get() {
                    return glib::Propagation::Stop;
                }
                if has_tray {
                    s.win.hide();
                    s.reset_preview();
                    clear(&s.stage);
                    glib::Propagation::Stop
                } else if s.can_quit() {
                    s.play.stop();
                    glib::Propagation::Proceed
                } else {
                    glib::Propagation::Stop
                }
            });
            let s = ui.clone();
            app.connect_shutdown(move |_| s.play.stop());
            if option == Some("--tray")
                && !has_tray
                && (!ui.play.enabled.get() || app.dbus_connection().is_none())
            {
                ui.restore();
            }
            state.replace(Some(ui));
        }
        let ui = state.borrow().as_ref().unwrap().clone();
        let result = match option {
            Some("--tray") => Ok(()),
            Some("--next") => ui.next_desktop(),
            Some("--desktop-disable") => ui.toggle_desktop(false),
            Some("--desktop") => {
                ui.restore();
                ui.select_target(true)
            }
            _ => {
                ui.restore();
                Ok(())
            }
        };
        if let Err(e) = result {
            ui.paths.log(&format!("{e:#}"));
            return 1;
        }
        0
    });
    let mut args = vec!["quietframe"];
    args.extend(command);
    anyhow::ensure!(
        app.run_with_args(&args) == glib::ExitCode::SUCCESS,
        "Команда QuietFrame не выполнена"
    );
    Ok(())
}
