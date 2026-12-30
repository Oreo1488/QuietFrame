use super::*;
use quietframe_omarchy::player;
use std::{collections::HashSet, path::PathBuf};
#[derive(Copy, Clone, PartialEq)]
pub(super) enum Filter {
    All,
    Files,
    Folder(usize),
}

fn icon_button(icon: &str, style: &str) -> gtk::Button {
    let b = gtk::Button::new();
    b.add(&gtk::Image::from_icon_name(
        Some(icon),
        gtk::IconSize::Button,
    ));
    b.style_context().add_class(style);
    b
}
impl Ui {
    pub(super) fn choose(self: &Rc<Self>, folder: bool) {
        let d = gtk::FileChooserNative::new(
            Some(if folder {
                "Выберите папки"
            } else {
                "Выберите фотографии"
            }),
            Some(&self.win),
            if folder {
                gtk::FileChooserAction::SelectFolder
            } else {
                gtk::FileChooserAction::Open
            },
            Some("Добавить"),
            Some("Отмена"),
        );
        d.set_local_only(true);
        d.set_select_multiple(true);
        if !folder {
            let filter = gtk::FileFilter::new();
            filter.set_name(Some("JPEG, PNG, BMP, WebP"));
            for mime in ["image/jpeg", "image/png", "image/bmp", "image/webp"] {
                filter.add_mime_type(mime);
            }
            for suffix in ["jpg", "jpeg", "png", "bmp", "webp"] {
                filter.add_pattern(&format!("*.{suffix}"));
                filter.add_pattern(&format!("*.{}", suffix.to_uppercase()));
            }
            d.add_filter(filter);
        }
        if d.run() == gtk::ResponseType::Accept {
            self.import(d.filenames());
        }
    }
    pub(super) fn drop_target(self: &Rc<Self>) {
        self.win.drag_dest_set(
            gtk::DestDefaults::ALL,
            &[gtk::TargetEntry::new(
                "text/uri-list",
                gtk::TargetFlags::empty(),
                0,
            )],
            gdk::DragAction::COPY,
        );
        let weak = Rc::downgrade(self);
        self.win
            .connect_drag_data_received(move |_, _, _, _, data, _, _| {
                if let Some(s) = weak.upgrade() {
                    let paths = data
                        .uris()
                        .iter()
                        .filter_map(|u| glib::filename_from_uri(u).ok())
                        .filter(|(_, host)| {
                            host.as_ref()
                                .is_none_or(|h| h.is_empty() || h == "localhost")
                        })
                        .map(|(p, _)| p)
                        .collect();
                    s.import(paths);
                }
            });
    }
    fn import(self: &Rc<Self>, paths: Vec<PathBuf>) {
        let local = quietframe::local_filter();
        let mut p = self.prefs.borrow_mut();
        let mut seen: HashSet<_> = p
            .photos
            .folders
            .iter()
            .chain(&p.photos.files)
            .cloned()
            .collect();
        let mut usable = 0;
        for path in paths {
            if path.to_str().is_none() || !local(&path) {
                continue;
            }
            let group = if path.is_dir() {
                &mut p.photos.folders
            } else if path.is_file() && quietframe::supported(&path) {
                &mut p.photos.files
            } else {
                continue;
            };
            usable += 1;
            if seen.insert(path.clone()) {
                group.push(path);
                self.dirty.set(true);
            }
        }
        drop(p);
        if usable == 0 {
            self.dialog(
                "Выберите локальные папки или файлы JPEG, PNG, BMP, WebP без символических ссылок.",
                false,
            );
            return;
        }
        self.index.set(Filter::All);
        self.rescan();
    }
    pub(super) fn filter(self: &Rc<Self>, f: Filter) {
        self.index.set(f);
        self.selection.set(0);
        self.expanded.set(false);
        self.stop_preview();
        self.show();
    }
    fn visible(&self) -> Vec<usize> {
        let p = self.prefs.borrow();
        let pinned: HashSet<_> = p.photos.files.iter().collect();
        self.photos
            .borrow()
            .iter()
            .enumerate()
            .filter_map(|(i, f)| match self.index.get() {
                Filter::All => Some(i),
                Filter::Files => pinned.contains(&f.path).then_some(i),
                Filter::Folder(k) => (k == f.group).then_some(i),
            })
            .collect()
    }
    fn sources(self: &Rc<Self>) {
        clear(&self.library);
        let p = self.prefs.borrow();
        let add = |text: &str, icon: &str, filter: Filter, hint: Option<&str>| {
            let b = nav(text, icon);
            b.set_tooltip_text(hint);
            if self.index.get() == filter {
                b.style_context().add_class("selected");
                self.headline.set_text(text);
            }
            connect(&b, self, move |s| s.filter(filter));
            push(&self.library, &b, false);
        };
        add("Моя подборка", "view-grid-symbolic", Filter::All, None);
        add(
            "Отдельные фото",
            "image-x-generic-symbolic",
            Filter::Files,
            Some("Фотографии, добавленные по одной или группой"),
        );
        for (i, dir) in p.photos.folders.iter().enumerate() {
            add(
                &name(dir),
                "folder-symbolic",
                Filter::Folder(i),
                dir.to_str(),
            );
        }
        self.library.show_all();
    }
    pub(super) fn stop_preview(&self) {
        if let Some(task) = self.preview_task.take() {
            task.abort();
        }
    }
    pub(super) fn reset_preview(&self) {
        self.stop_preview();
        self.loader.reset();
    }
    fn interval(&self) -> u64 {
        let p = self.prefs.borrow();
        if player::battery(Path::new("/sys/class/power_supply")).is_some() {
            p.photos.battery
        } else {
            p.photos.ac
        }
    }
    pub(super) fn toggle_preview(self: &Rc<Self>) {
        if self.scanning.get() || self.visible().is_empty() {
            return;
        }
        if self.preview_task.borrow().is_some() {
            self.stop_preview();
        } else {
            let weak = Rc::downgrade(self);
            let task = glib::spawn_future_local(async move {
                loop {
                    let Some(wait) = weak.upgrade().map(|s| s.interval()) else {
                        break;
                    };
                    glib::timeout_future(Duration::from_secs(wait)).await;
                    let Some(s) = weak.upgrade() else { break };
                    if !s.win.is_visible() {
                        break;
                    }
                    if !s.panel.get() {
                        s.move_photo(true, true);
                    }
                }
            });
            self.preview_task.replace(Some(task));
            self.move_photo(true, true);
            return;
        }
        self.show();
    }
    pub(super) fn move_photo(self: &Rc<Self>, forward: bool, checked_only: bool) {
        if self.scanning.get() {
            return;
        }
        let indices = self.visible();
        let n = indices.len();
        let mut i = self.selection.get();
        for _ in 0..n {
            i = if forward {
                (i + 1) % n
            } else {
                (i + n - 1) % n
            };
            if !checked_only
                || !self
                    .prefs
                    .borrow()
                    .photos
                    .exclude
                    .contains(&self.photos.borrow()[indices[i]].path)
            {
                self.selection.set(i);
                self.show();
                return;
            }
        }
        self.stop_preview();
        self.show();
        self.note("Отметьте фото в открытом разделе");
    }
    pub(super) fn show(self: &Rc<Self>) {
        if self.scanning.get() {
            return;
        }
        self.loader.cancel();
        clear(&self.stage);
        self.sources();
        let indices = self.visible();
        let n = indices.len();
        if n == 0 {
            self.reset_preview();
            let blank = section(V, 14, 0, "sheet");
            let center = section(V, 12, 0, "center");
            center.set_halign(gtk::Align::Center);
            center.set_valign(gtk::Align::Center);
            let icon =
                gtk::Image::from_icon_name(Some("folder-pictures-symbolic"), gtk::IconSize::Dialog);
            icon.set_pixel_size(54);
            push(&center, &icon, false);
            let title = label("Добавьте фотографии", "heading");
            title.set_xalign(0.5);
            push(&center, &title, false);
            let l = label("Перетащите сюда папки и снимки с компьютера", "muted");
            l.set_xalign(0.5);
            push(&center, &l, false);
            let add = button("Выбрать фото", "action");
            add.set_halign(gtk::Align::Center);
            connect(&add, self, |s| s.choose(false));
            push(&center, &add, false);
            push(&blank, &center, true);
            if self.index.get() != Filter::All {
                self.remove_source(&blank, None);
            }
            push(&self.stage, &blank, true);
        } else {
            let sel = self.selection.get().min(n - 1);
            self.selection.set(sel);
            let body = section(H, 13, 0, "content");
            push(&self.stage, &body, true);
            let photo = self.photos.borrow()[indices[sel]].clone();
            self.preview(&body, &photo, sel, n);
            if !self.expanded.get() {
                self.gallery(&body, &indices, sel);
                body.reorder_child(&body.children()[1], 0);
            }
        }
        self.stage.show_all();
    }
    fn gallery(self: &Rc<Self>, body: &Panel, indices: &[usize], sel: usize) {
        let left = section(V, 7, 0, "sheet");
        left.set_hexpand(false);
        left.set_width_request(305);
        let weak = left.downgrade();
        body.connect_size_allocate(move |_, rect| {
            if let Some(l) = weak.upgrade() {
                let width = (rect.width() * 36 / 100).clamp(300, 460);
                if l.width_request() != width {
                    l.set_width_request(width);
                }
            }
        });
        push(body, &left, false);
        let tools = section(H, 2, 0, "tools");
        push(&left, &tools, false);
        let list = self.look.get().list;
        for (title, mode) in [("Сетка", false), ("Список", true)] {
            let b = button(title, if mode == list { "selected" } else { "small" });
            connect(&b, self, move |s| {
                let mut look = s.look.get();
                look.list = mode;
                s.save_look(look);
                s.show();
            });
            push(&tools, &b, false);
        }
        let photos = self.photos.borrow();
        let p = self.prefs.borrow();
        let included = |i: usize| !p.photos.exclude.contains(&photos[i].path);
        let all = button(
            if indices.iter().all(|i| included(*i)) {
                "Снять все"
            } else {
                "Выбрать все"
            },
            "small",
        );
        tools.pack_end(&all, false, false, 0);
        connect(&all, self, |s| {
            let indices = s.visible();
            let photos = s.photos.borrow();
            let mut p = s.prefs.borrow_mut();
            let on = indices
                .iter()
                .all(|&i| !p.photos.exclude.contains(&photos[i].path));
            for i in indices {
                if on {
                    p.photos.exclude.insert(photos[i].path.clone());
                } else {
                    p.photos.exclude.remove(&photos[i].path);
                }
            }
            drop(p);
            s.modified();
            s.show();
        });
        let grid = gtk::Grid::new();
        grid.set_column_homogeneous(true);
        grid.set_column_spacing(6);
        grid.set_row_spacing(6);
        let start = sel / PAGE * PAGE;
        let columns = if list { 1 } else { 3 };
        for (i, &idx) in indices.iter().enumerate().skip(start).take(PAGE) {
            let f = &photos[idx];
            let tile = gtk::Button::new();
            tile.style_context().add_class("tile");
            if i == sel {
                tile.style_context().add_class("active");
            }
            tile.set_tooltip_text(f.path.to_str());
            connect(&tile, self, move |s| {
                s.selection.set(i);
                s.show();
            });
            let check = gtk::CheckButton::new();
            check.set_active(included(idx));
            check.set_tooltip_text(Some("Включить в показ"));
            let weak = Rc::downgrade(self);
            let path = f.path.clone();
            let toggle = all.clone();
            check.connect_toggled(move |b| {
                let Some(s) = weak.upgrade() else { return };
                let mut p = s.prefs.borrow_mut();
                if b.is_active() {
                    p.photos.exclude.remove(&path);
                } else {
                    p.photos.exclude.insert(path.clone());
                }
                drop(p);
                toggle.set_label(
                    if s.visible().iter().all(|&i| {
                        !s.prefs
                            .borrow()
                            .photos
                            .exclude
                            .contains(&s.photos.borrow()[i].path)
                    }) {
                        "Снять все"
                    } else {
                        "Выбрать все"
                    },
                );
                s.modified();
            });
            let cell = section(H, 2, 0, "cell");
            cell.set_hexpand(true);
            if list {
                let meta = section(V, 3, 4, "file");
                let nm = label(&name(&f.path), "caption");
                ellipsis(&nm);
                push(&meta, &nm, false);
                push(
                    &meta,
                    &label(&format!("{:.2} МБ", f.size as f64 / 1048576.), "muted"),
                    false,
                );
                tile.add(&meta);
                push(&cell, &check, false);
                push(&cell, &tile, true);
            } else {
                let thumb = self.loader.thumb(f.path.clone());
                let weak = thumb.downgrade();
                left.connect_size_allocate(move |_, rect| {
                    if let Some(area) = weak.upgrade() {
                        let h = ((rect.width() - 62) / 3 * 13 / 10).clamp(102, 180);
                        if area.height_request() != h {
                            area.set_height_request(h);
                        }
                    }
                });
                tile.add(&thumb);
                let overlay = gtk::Overlay::new();
                overlay.add(&tile);
                check.set_halign(gtk::Align::End);
                check.set_valign(gtk::Align::Start);
                check.set_margin_top(7);
                check.set_margin_end(7);
                overlay.add_overlay(&check);
                push(&cell, &overlay, true);
            }
            let k = i - start;
            grid.attach(&cell, (k % columns) as i32, (k / columns) as i32, 1, 1);
        }
        let sc = scroll(&grid);
        push(&left, &sc, true);
        let adj = sc.vadjustment();
        let row = (sel - start) / columns;
        let count = (indices.len() - start).min(PAGE).div_ceil(columns);
        glib::idle_add_local_once(move || {
            let y = (row as f64 * adj.upper() / count as f64 - adj.page_size() * 0.42).max(0.);
            adj.set_value(y);
        });
        if indices.len() > PAGE {
            let pages = section(H, 4, 0, "pages");
            let prev = button("‹", "raised");
            let next = button("›", "raised");
            prev.set_sensitive(start > 0);
            next.set_sensitive(start + PAGE < indices.len());
            connect(&prev, self, move |s| {
                s.selection.set(start.saturating_sub(PAGE));
                s.show();
            });
            connect(&next, self, move |s| {
                s.selection.set(start + PAGE);
                s.show();
            });
            push(&pages, &prev, false);
            let l = label(
                &format!("{} / {}", start / PAGE + 1, indices.len().div_ceil(PAGE)),
                "muted",
            );
            l.set_xalign(0.5);
            push(&pages, &l, true);
            push(&pages, &next, false);
            push(&left, &pages, false);
        }
        self.remove_source(&left, Some(photos[indices[sel]].path.clone()));
    }
    fn remove_source(self: &Rc<Self>, panel: &Panel, file: Option<PathBuf>) {
        let filter = self.index.get();
        let text = match filter {
            Filter::All => return,
            Filter::Files if self.prefs.borrow().photos.files.is_empty() => return,
            Filter::Files if file.is_some() => "Убрать выбранное фото",
            Filter::Files => "Убрать недоступные ссылки",
            Filter::Folder(_) => "Убрать папку",
        };
        let remove = button(text, "danger");
        connect(&remove, self, move |s| {
            if !s.dialog("Убрать источник из подборки? Оригиналы останутся на диске. Фото из подключённых папок останутся в показе.",true){return}
            let mut p = s.prefs.borrow_mut();
            match filter {
                Filter::Folder(i) => {
                    p.photos.folders.remove(i);
                    s.index.set(Filter::All);
                }
                Filter::Files => p
                    .photos
                    .files
                    .retain(|v| file.as_ref().is_some_and(|f| f != v)),
                Filter::All => return,
            }
            drop(p);
            s.dirty.set(true);
            s.rescan();
        });
        push(panel, &remove, false);
    }
    fn preview(self: &Rc<Self>, body: &Panel, pic: &Photo, sel: usize, n: usize) {
        let preview = section(V, 10, 0, "preview");
        push(body, &preview, true);
        let p = self.prefs.borrow();
        let effect = layer::Effect::new(
            p.smooth,
            self.desktop.get() && p.blur_transition,
            self.look.get().reduce,
        );
        let view = self
            .loader
            .preview(pic.path.clone(), &p.photos, self.aspect, effect);
        push(&preview, &view, true);
        let footer = section(V, 6, 0, "sheet");
        let info = section(H, 6, 0, "info");
        let l = label(&name(&pic.path), "caption");
        ellipsis(&l);
        l.set_tooltip_text(pic.path.to_str());
        push(&info, &l, true);
        push(&info, &label(&format!("{} / {n}", sel + 1), "muted"), false);
        push(&footer, &info, false);
        let row = section(H, 4, 0, "controls");
        let time = button(&format!("{} с  ⌃", self.interval()), "secondary");
        time.set_tooltip_text(Some("Интервал и питание (T)"));
        connect(&time, self, |s| s.tab(2));
        push(&row, &time, false);
        let controls = section(H, 4, 0, "transport");
        controls.set_halign(gtk::Align::Center);
        let prev = icon_button("go-previous-symbolic", "circle");
        let next = icon_button("go-next-symbolic", "circle");
        let play = icon_button(
            if self.preview_task.borrow().is_some() {
                "media-playback-pause-symbolic"
            } else {
                "media-playback-start-symbolic"
            },
            "action",
        );
        play.set_tooltip_text(Some("Предпросмотр отмеченных фото (P)"));
        prev.set_tooltip_text(Some("Предыдущее фото"));
        next.set_tooltip_text(Some("Следующее фото"));
        connect(&prev, self, |s| s.move_photo(false, false));
        connect(&next, self, |s| s.move_photo(true, false));
        connect(&play, self, Self::toggle_preview);
        for b in [&prev, &play, &next] {
            push(&controls, b, false);
        }
        push(&row, &controls, true);
        let zoom = icon_button(
            if self.expanded.get() {
                "view-restore-symbolic"
            } else {
                "view-fullscreen-symbolic"
            },
            "circle",
        );
        zoom.set_tooltip_text(Some("Развернуть / свернуть"));
        connect(&zoom, self, |s| {
            s.expanded.set(!s.expanded.get());
            s.show()
        });
        push(&row, &zoom, false);
        push(&footer, &row, false);
        push(&preview, &footer, false);
    }
}
