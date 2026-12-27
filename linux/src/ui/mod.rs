mod layer;
mod media;
mod playback;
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
const PAGE: usize = 32;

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
    drawer: Panel,
    message: gtk::Label,
    stat: gtk::Label,
    apply: gtk::Button,
    stop: gtk::Button,
    save: gtk::Button,
    theme: gtk::Button,
    tabs: Vec<gtk::Button>,
    open_tab: Cell<usize>,
    index: Cell<Option<usize>>,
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
        win.set_default_size(1160, 740);
        win.set_size_request(860, 560);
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
        let root = section(V, 12, 14, "root");
        win.add(&root);
        let top = section(H, 9, 10, "bar");
        push(&root, &top, false);
        let icon = gtk::gdk_pixbuf::PixbufLoader::new();
        icon.set_size(34, 34);
        let _ = icon.write(include_bytes!("../../../docs/images/quietframe.svg"));
        let _ = icon.close();
        let logo = gtk::Image::from_pixbuf(icon.pixbuf().as_ref());
        push(&top, &logo, false);
        let brand = label("QuietFrame", "brand");
        brand.set_margin_end(3);
        push(&top, &brand, false);
        push(&top, &gtk::Separator::new(V), false);
        let targets = [
            button("Блокировка", "target"),
            button("Рабочий стол", "target"),
        ];
        let choice = section(H, 2, 0, "choice");
        for item in &targets {
            push(&choice, item, false);
        }
        push(&top, &choice, false);
        let add = button("＋  Добавить папку", "raised");
        push(&top, &add, false);
        let refresh = button("↻", "plain");
        refresh.set_tooltip_text(Some("Обновить папки (F5)"));
        push(&top, &refresh, false);
        let theme = button("", "raised");
        let apply = button("", "action");
        let stop = button("Отключить", "danger");
        top.pack_end(&apply, false, false, 0);
        top.pack_end(&stop, false, false, 0);
        let save = button("Сохранить", "plain");
        save.set_tooltip_text(Some("Сохранить настройки без включения показа"));
        top.pack_end(&save, false, false, 0);
        top.pack_end(&theme, false, false, 0);
        let stage = section(V, 11, 0, "stage");
        push(&root, &stage, true);
        let bottom = section(V, 5, 9, "bar");
        push(&root, &bottom, false);
        let drawer = section(V, 8, 0, "drawer");
        push(&bottom, &drawer, false);
        let bar = section(H, 6, 0, "tabs");
        push(&bottom, &bar, false);
        let tabs = ["Показ", "Интервал и питание", "Журнал"]
            .map(|text| button(text, "tab"))
            .to_vec();
        for t in &tabs {
            push(&bar, t, false);
        }
        let next = button("Следующее фото  ›", "raised");
        next.set_tooltip_text(Some("Сменить обои (F6)"));
        push(&bar, &next, false);
        let message = label("", "note");
        ellipsis(&message);
        message.set_xalign(1.);
        message.set_margin_end(8);
        push(&bar, &message, true);
        push(&bar, &gtk::Separator::new(V), false);
        let stat = label("", "muted");
        stat.set_margin_start(8);
        push(&bar, &stat, false);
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
            drawer,
            message,
            stat,
            apply,
            stop,
            save,
            theme,
            tabs,
            open_tab: Cell::new(0),
            index: Cell::new(None),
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
        connect(&add, &u, Self::add);
        for (i, b) in u.targets.iter().enumerate() {
            connect(b, &u, move |s| {
                if let Err(e) = s.select_target(i == 1) {
                    s.dialog(&format!("{e:#}"), false);
                }
            });
        }
        connect(&u.next, &u, Self::skip_photo);
        connect(&refresh, &u, Self::refresh);
        let weak = Rc::downgrade(&u);
        add.set_tooltip_text(Some("Добавить папку"));
        // Changing a button label requests another layout, even for identical text.
        let last_layout = Cell::new(None);
        u.win.connect_size_allocate(move |_, size| {
            let width = size.width();
            let layout = (width < 1070, width < 930, width < 1000);
            if last_layout.replace(Some(layout)) == Some(layout) {
                return;
            }
            brand.set_no_show_all(layout.0);
            brand.set_visible(!layout.0);
            add.set_label(if layout.1 {
                "＋ Папка"
            } else {
                "＋  Добавить папку"
            });
            if let Some(s) = weak.upgrade() {
                s.next.set_label(if layout.2 {
                    "Далее  ›"
                } else {
                    "Следующее фото  ›"
                });
            }
        });
        for (i, b) in u.tabs.iter().enumerate() {
            connect(b, &u, move |s| {
                s.tab(if s.open_tab.get() == i + 1 { 0 } else { i + 1 })
            });
        }
        connect(&u.theme, &u, |s| {
            let old = s.prefs.borrow().photos.beige;
            s.prefs.borrow_mut().photos.beige = !old;
            s.palette();
            let _ = fs::write(
                s.paths.config.join("theme"),
                if old { "dark" } else { "beige" },
            );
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
                    ESCAPE if s.open_tab.get() != 0 => s.tab(0),
                    ESCAPE if s.index.get().is_some() => {
                        s.index.set(None);
                        s.show();
                    }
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
    fn palette(&self) {
        let beige = self.prefs.borrow().photos.beige;
        self.theme.set_label(if beige {
            "☾  Тёмная"
        } else {
            "☀  Бежевая"
        });
        let colors = if beige {
            [
                "#e9decc", "#f5ecdb", "#ede2d0", "#302b25", "#716352", "#d6c6ad", "#116354",
                "#196958", "#d4e1cd", "#a4422c",
            ]
        } else {
            [
                "#16191e", "#21252c", "#2b3039", "#eff3f8", "#abb6c6", "#353c46", "#7abfff",
                "#236cac", "#243f58", "#ff998e",
            ]
        };
        let mut sheet = String::new();
        for (name, v) in [
            "bg", "layer", "raised", "fg", "dim", "edge", "accent", "primary", "tint", "danger",
        ]
        .iter()
        .zip(colors)
        {
            sheet.push_str(&format!("@define-color {name} {v};\n"));
        }
        sheet.push_str(include_str!("style.css"));
        if let Err(e) = self.css.load_from_data(sheet.as_bytes()) {
            eprintln!("{e}");
        }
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
            "▶  Включить"
        });
        self.apply
            .set_sensitive(!self.scanning.get() && !self.busy.get());
        self.stop.set_sensitive(!self.busy.get());
        if self.dirty.get() {
            self.note("Есть несохранённые изменения");
        } else {
            let p = self.prefs.borrow();
            let photos = self.photos.borrow();
            let count = photos
                .iter()
                .filter(|f| !p.photos.exclude.contains(&f.path))
                .count();
            self.note(&format!(
                "В показе  {count} из {}   ·   {} / {} с",
                photos.len(),
                p.photos.ac,
                p.photos.battery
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
                if s.open_tab.get() == 3 {
                    s.tab(3);
                }
            },
        );
    }
    fn add(self: &Rc<Self>) {
        let dialog = gtk::FileChooserNative::new(
            Some("Выберите папку"),
            Some(&self.win),
            gtk::FileChooserAction::SelectFolder,
            Some("Добавить"),
            Some("Отмена"),
        );
        dialog.set_local_only(true);
        if dialog.run() != gtk::ResponseType::Accept {
            return;
        }
        let Some(path) = dialog.filename() else {
            return;
        };
        if !quietframe::local(&path) || path.to_str().is_none() {
            self.dialog("Выберите локальную папку без символических ссылок.", false);
            return;
        }
        let mut p = self.prefs.borrow_mut();
        let folders = &mut p.photos.folders;
        let idx = folders.iter().position(|v| v == &path).unwrap_or_else(|| {
            folders.push(path);
            self.dirty.set(true);
            folders.len() - 1
        });
        drop(p);
        self.index.set(Some(idx));
        self.rescan();
    }
    fn rescan(self: &Rc<Self>) {
        self.scanning.set(true);
        self.loader.cancel();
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
    fn show(self: &Rc<Self>) {
        if self.scanning.get() {
            return;
        }
        self.loader.cancel();
        clear(&self.stage);
        if let Some(i) = self.index.get() {
            self.album(i);
        } else {
            self.home();
        }
        self.stage.show_all();
    }
    fn home(self: &Rc<Self>) {
        let heading = section(H, 12, 4, "row");
        push(&heading, &label("Мои папки", "heading"), true);
        let p = self.prefs.borrow();
        let cfg = &p.photos;
        let toggle = gtk::CheckButton::with_label("Перемешивать");
        toggle.set_active(cfg.random);
        let s = self.clone();
        toggle.connect_toggled(move |b| {
            s.prefs.borrow_mut().photos.random = b.is_active();
            s.modified();
        });
        push(&heading, &toggle, false);
        let recursive = gtk::CheckButton::with_label("Включать подпапки");
        recursive.set_active(cfg.recursive);
        let s = self.clone();
        recursive.connect_toggled(move |b| {
            s.prefs.borrow_mut().photos.recursive = b.is_active();
            s.dirty.set(true);
            s.rescan();
        });
        push(&heading, &recursive, false);
        push(&self.stage, &heading, false);
        if cfg.folders.is_empty() {
            let blank = section(V, 14, 16, "sheet");
            blank.set_halign(gtk::Align::Fill);
            blank.set_valign(gtk::Align::Fill);
            let center = section(V, 15, 5, "center");
            center.set_valign(gtk::Align::Center);
            center.set_halign(gtk::Align::Center);
            let icon =
                gtk::Image::from_icon_name(Some("folder-pictures-symbolic"), gtk::IconSize::Dialog);
            icon.set_pixel_size(56);
            push(&center, &icon, false);
            for (title, kind) in [
                ("Добавьте папку с фотографиями", "heading"),
                (
                    "Выберите снимки для показа на экране блокировки Omarchy.",
                    "muted",
                ),
            ] {
                let line = label(title, kind);
                line.set_xalign(0.5);
                push(&center, &line, false);
            }
            let btn = button("＋  Выбрать папку", "action");
            btn.set_halign(gtk::Align::Center);
            connect(&btn, self, Self::add);
            push(&center, &btn, false);
            push(&blank, &center, true);
            push(&self.stage, &blank, true);
            return;
        }
        let grid = gtk::Grid::new();
        grid.set_column_homogeneous(true);
        grid.set_column_spacing(12);
        grid.set_row_spacing(12);
        grid.set_valign(gtk::Align::Start);
        let files = self.photos.borrow();
        for (i, path) in cfg.folders.iter().enumerate() {
            let card = gtk::Button::new();
            card.style_context().add_class("card");
            let inside = section(V, 0, 0, "inner");
            let list = files.iter().filter(|f| f.group == i).collect::<Vec<_>>();
            if let Some(photo) = list.first() {
                let img = self
                    .loader
                    .image(photo.path.clone(), cfg, true, self.aspect);
                img.set_height_request(145);
                push(&inside, &img, false);
            } else {
                let empty = label("Нет доступных фото", "muted");
                empty.set_xalign(0.5);
                empty.set_height_request(145);
                push(&inside, &empty, false);
            }
            let info = section(V, 4, 12, "info");
            let title = label(&name(path), "caption");
            ellipsis(&title);
            push(&info, &title, false);
            let n = list
                .iter()
                .filter(|f| !cfg.exclude.contains(&f.path))
                .count();
            push(
                &info,
                &label(&format!("В показе  {n} из {}", list.len()), "muted"),
                false,
            );
            push(&inside, &info, false);
            card.add(&inside);
            card.set_tooltip_text(path.to_str());
            connect(&card, self, move |s| {
                s.index.set(Some(i));
                s.selection.set(0);
                s.show();
            });
            grid.attach(&card, i as i32 % 3, i as i32 / 3, 1, 1);
        }
        let i = cfg.folders.len() as i32;
        let add = button("＋  Добавить папку", "placeholder");
        add.set_height_request(205);
        connect(&add, self, Self::add);
        grid.attach(&add, i % 3, i / 3, 1, 1);
        push(&self.stage, &scroll(&grid), true);
    }

    fn album(self: &Rc<Self>, index: usize) {
        let p = self.prefs.borrow();
        let path = &p.photos.folders[index];
        let files = self.photos.borrow();
        let list = files
            .iter()
            .filter(|f| f.group == index)
            .collect::<Vec<_>>();
        let n = list.len();
        let selected = self.selection.get().min(n.saturating_sub(1));
        let big = self.expanded.get();
        if !big {
            let head = section(H, 12, 0, "info");
            let back = button("‹  Папки", "raised");
            connect(&back, self, |s| {
                s.index.set(None);
                s.show();
            });
            push(&head, &back, false);
            let folder = label(&name(path), "heading");
            ellipsis(&folder);
            folder.set_tooltip_text(path.to_str());
            push(&head, &folder, true);
            let remove = button("Убрать папку", "danger");
            connect(&remove, self, move |s| {
                if !s.dialog("Убрать папку из показа? Файлы останутся на диске.", true)
                {
                    return;
                }
                s.prefs.borrow_mut().photos.folders.remove(index);
                s.index.set(None);
                s.dirty.set(true);
                s.rescan();
            });
            push(&head, &remove, false);
            push(&self.stage, &head, false);
        }
        if n == 0 {
            let empty = label(
                "Нет доступных фотографий. Проверьте папку и настройки подпапок.",
                "muted",
            );
            empty.set_xalign(0.5);
            push(&self.stage, &empty, true);
            return;
        }
        let content = section(H, 12, 0, "content");
        push(&self.stage, &content, true);
        if !big {
            let left = section(V, 6, 9, "sheet");
            left.set_width_request(320);
            let title = section(H, 3, 0, "headingbar");
            push(&left, &title, false);
            push(&title, &label(&format!("Фото  ·  {n}"), "caption"), true);
            let all_on = list.iter().all(|f| !p.photos.exclude.contains(&f.path));
            let all = button(
                if all_on {
                    "Снять все"
                } else {
                    "Выбрать все"
                },
                "raised",
            );
            push(&title, &all, false);
            connect(&all, self, move |s| {
                let mut p = s.prefs.borrow_mut();
                for photo in s.photos.borrow().iter().filter(|f| f.group == index) {
                    if all_on {
                        p.photos.exclude.insert(photo.path.clone());
                    } else {
                        p.photos.exclude.remove(&photo.path);
                    }
                }
                drop(p);
                s.modified();
                s.show();
            });
            let rows = section(V, 2, 0, "rows");
            let start = selected / PAGE * PAGE;
            for (i, f) in list.iter().enumerate().skip(start).take(PAGE) {
                let row = section(H, 3, 1, if i == selected { "chosen" } else { "row" });
                let ch = gtk::CheckButton::new();
                ch.set_active(!p.photos.exclude.contains(&f.path));
                let file = f.path.clone();
                let s = self.clone();
                ch.connect_toggled(move |cb| {
                    let mut cfg = s.prefs.borrow_mut();
                    if cb.is_active() {
                        cfg.photos.exclude.remove(&file);
                    } else {
                        cfg.photos.exclude.insert(file.clone());
                    }
                    drop(cfg);
                    s.modified();
                });
                push(&row, &ch, false);
                let select = gtk::Button::new();
                select.style_context().add_class("filename");
                let line = section(V, 3, 0, "meta");
                let nm = label(&name(&f.path), "caption");
                ellipsis(&nm);
                push(&line, &nm, false);
                let meta = format!(
                    "{}  ·  {:.1} МБ",
                    f.path
                        .extension()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_uppercase(),
                    f.size as f64 / 1048576.
                );
                push(&line, &label(&meta, "muted"), false);
                select.add(&line);
                select.set_tooltip_text(f.path.to_str());
                connect(&select, self, move |s| {
                    s.selection.set(i);
                    s.show();
                });
                push(&row, &select, true);
                push(&rows, &row, false);
            }
            let sc = scroll(&rows);
            push(&left, &sc, true);
            let adj = sc.vadjustment();
            let item = selected - start;
            glib::idle_add_local_once(move || {
                let y = (item as f64 * 54. - adj.page_size() * 0.4).max(0.);
                adj.set_value(y);
            });
            if n > PAGE {
                let pages = section(H, 5, 0, "pages");
                let prev = button("‹", "raised");
                let next = button("›", "raised");
                prev.set_sensitive(start > 0);
                next.set_sensitive(start + PAGE < n);
                connect(&prev, self, move |s| {
                    s.selection.set(start.saturating_sub(PAGE));
                    s.show()
                });
                connect(&next, self, move |s| {
                    s.selection.set(start + PAGE);
                    s.show()
                });
                push(&pages, &prev, false);
                let l = label(
                    &format!("{} / {}", start / PAGE + 1, n.div_ceil(PAGE)),
                    "muted",
                );
                l.set_xalign(0.5);
                push(&pages, &l, true);
                push(&pages, &next, false);
                push(&left, &pages, false);
            }
            push(&content, &left, false);
        }
        let right = section(V, 7, 10, "sheet");
        push(&content, &right, true);
        let head = section(H, 8, 0, "preview-title");
        push(&head, &label("Предпросмотр", "caption"), true);
        push(
            &head,
            &label(&format!("{} / {n}", selected + 1), "muted"),
            false,
        );
        let zoom = button(
            if big {
                "Свернуть"
            } else {
                "Развернуть"
            },
            "raised",
        );
        connect(&zoom, self, |s| {
            s.expanded.set(!s.expanded.get());
            s.show()
        });
        push(&head, &zoom, false);
        push(&right, &head, false);
        let pic = list[selected];
        let view = self
            .loader
            .image(pic.path.clone(), &p.photos, false, self.aspect);
        push(&right, &view, true);
        let footer = section(H, 7, 0, "photo-footer");
        let file = label(&name(&pic.path), "caption");
        ellipsis(&file);
        push(&footer, &file, true);
        for (title, target) in [("‹", (selected + n - 1) % n), ("›", (selected + 1) % n)] {
            let b = button(title, "raised");
            connect(&b, self, move |s| {
                s.selection.set(target);
                s.show()
            });
            push(&footer, &b, false);
        }
        push(&right, &footer, false);
    }
    fn tab(self: &Rc<Self>, id: usize) {
        clear(&self.drawer);
        self.open_tab.set(id);
        for (i, t) in self.tabs.iter().enumerate() {
            if i + 1 == id {
                t.style_context().add_class("selected")
            } else {
                t.style_context().remove_class("selected")
            }
        }
        let p = self.prefs.borrow();
        let cfg = &p.photos;
        let row = section(H, 10, 5, "option");
        match id {
            1 => {
                let mode = gtk::ComboBoxText::new();
                for text in MODES {
                    mode.append_text(text);
                }
                mode.set_active(Some(cfg.mode as u32));
                let s = self.clone();
                mode.connect_changed(move |m| {
                    s.prefs.borrow_mut().photos.mode = m.active().unwrap_or(0) as usize;
                    s.modified();
                    s.show();
                });
                push(&row, &label("Кадр", "caption"), false);
                push(&row, &mode, false);
                for (title, val, max, step) in [
                    ("Затемнение, %", cfg.dark, 80., 5.),
                    ("Размытие", cfg.blur, 25., 1.),
                ] {
                    let spin =
                        gtk::SpinButton::with_range(if max == 80. { 0. } else { 1. }, max, step);
                    spin.set_value(val as f64);
                    spin.set_width_chars(3);
                    let s = self.clone();
                    spin.connect_value_changed(move |sp| {
                        let mut p = s.prefs.borrow_mut();
                        let val = sp.value_as_int() as u8;
                        if max == 80. {
                            p.photos.dark = val;
                        } else {
                            p.photos.blur = val;
                        }
                        drop(p);
                        s.modified();
                        if s.index.get().is_some() {
                            s.show();
                        }
                    });
                    push(&row, &label(title, "muted"), false);
                    push(&row, &spin, false);
                }
                let smooth = gtk::CheckButton::with_label("Плавная смена");
                smooth.set_active(p.smooth);
                smooth.set_tooltip_text(Some(if self.desktop.get() {
                    "Плавный переход между обоями за 0,36 с."
                } else {
                    "Использует общую настройку анимаций Hyprlock."
                }));
                let s = self.clone();
                smooth.connect_toggled(move |b| {
                    s.prefs.borrow_mut().smooth = b.is_active();
                    s.modified();
                });
                push(&row, &smooth, false);
            }
            2 => {
                for (title, secs, ac) in [
                    ("От сети, с", cfg.ac, true),
                    ("От батареи, с", cfg.battery, false),
                ] {
                    let spin = gtk::SpinButton::with_range(5., 3600., 1.);
                    spin.set_value(secs as f64);
                    spin.set_width_chars(4);
                    let s = self.clone();
                    spin.connect_value_changed(move |sp| {
                        let seconds = sp.value_as_int() as u64;
                        if ac {
                            s.prefs.borrow_mut().photos.ac = seconds;
                        } else {
                            s.prefs.borrow_mut().photos.battery = seconds;
                        }
                        s.modified();
                    });
                    push(&row, &label(title, "caption"), false);
                    push(&row, &spin, false);
                }
                let low = gtk::CheckButton::with_label("Один кадр при заряде ≤ 15%");
                low.set_active(cfg.save_power);
                let s = self.clone();
                low.connect_toggled(move |b| {
                    s.prefs.borrow_mut().photos.save_power = b.is_active();
                    s.modified();
                });
                push(&row, &low, false);
                if self.desktop.get() {
                    let start = gtk::CheckButton::with_label("Запуск при входе");
                    start.set_active(self.paths.startup_path().is_file());
                    start
                        .set_tooltip_text(Some("Запускать QuietFrame в трее через автозапуск XDG"));
                    let s = self.clone();
                    let updating = Cell::new(false);
                    start.connect_toggled(move |b| {
                        if updating.get() {
                            return;
                        }
                        if let Err(e) = s.paths.startup(b.is_active()) {
                            updating.set(true);
                            b.set_active(!b.is_active());
                            updating.set(false);
                            s.dialog(&format!("{e:#}"), false);
                        }
                    });
                    push(&self.drawer, &start, false);
                }
            }
            3 => {
                let text =
                    fs::read_to_string(self.paths.cache.join("journal.log")).unwrap_or_default();
                let log = if text.trim().is_empty() {
                    "Журнал пуст".to_owned()
                } else {
                    text.lines().rev().take(25).collect::<Vec<_>>().join("\n")
                };
                let l = label(&log, "muted");
                l.set_selectable(true);
                l.set_line_wrap(true);
                l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
                l.set_width_chars(10);
                l.set_yalign(0.);
                let sc = scroll(&l);
                sc.set_height_request(95);
                push(&row, &sc, true);
                let refresh = button("Обновить", "raised");
                connect(&refresh, self, |s| s.tab(3));
                push(&row, &refresh, false);
            }
            _ => return,
        }
        let close = button("×", "plain");
        connect(&close, self, |s| s.tab(0));
        row.pack_end(&close, false, false, 0);
        push(&self.drawer, &row, false);
        push(&self.drawer, &gtk::Separator::new(H), false);
        self.drawer.show_all();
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
    let mut prefs = paths.prefs()?;
    if let Ok(theme) = fs::read_to_string(paths.config.join("theme")) {
        prefs.photos.beige = theme == "beige";
    }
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
                    s.loader.cancel();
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
