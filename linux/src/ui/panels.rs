use super::*;
use gtk::ResponseType::{Cancel, Ok as Accept};
use quietframe::timing::PRESETS;

fn options(
    root: &Panel,
    title: &str,
    values: &[&str],
    initial: usize,
) -> (Rc<Cell<usize>>, Vec<gtk::Button>) {
    if !title.is_empty() {
        push(root, &label(title, "caption"), false);
    }
    let row = section(H, 4, 0, "choices");
    row.set_homogeneous(true);
    let value = Rc::new(Cell::new(initial));
    let buttons: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(i, t)| button(t, if i == initial { "selected" } else { "raised" }))
        .collect();
    for (idx, b) in buttons.iter().enumerate() {
        let buttons: Vec<_> = buttons.iter().map(|w| w.downgrade()).collect();
        let current = value.clone();
        b.connect_clicked(move |_| {
            current.set(idx);
            for (i, btn) in buttons.iter().enumerate() {
                if let Some(w) = btn.upgrade() {
                    let context = w.style_context();
                    context.remove_class("raised");
                    context.remove_class("selected");
                    context.add_class(if i == idx { "selected" } else { "raised" });
                }
            }
        });
        push(&row, b, true);
    }
    push(root, &row, false);
    (value, buttons)
}
fn check(root: &Panel, title: &str, on: bool) -> gtk::CheckButton {
    let b = gtk::CheckButton::with_label(title);
    b.set_active(on);
    push(root, &b, false);
    b
}
fn spin(root: &Panel, title: &str, value: u64, min: f64, max: f64) -> gtk::SpinButton {
    let row = section(H, 5, 0, "field");
    push(&row, &label(title, "caption"), true);
    let w = gtk::SpinButton::with_range(min, max, 1.);
    w.set_numeric(true);
    w.set_value(value as f64);
    w.set_width_chars(5);
    push(&row, &w, false);
    push(root, &row, false);
    w
}
fn accepted(dialog: &gtk::Dialog) -> bool {
    dialog.show_all();
    let accepted = dialog.run() == Accept;
    dialog.hide();
    accepted
}
impl Ui {
    pub(super) fn tab(self: &Rc<Self>, id: usize) {
        if id == 0 || self.busy.get() || self.panel.replace(true) {
            return;
        }
        let title = match id {
            1 => "Показ",
            2 if self.desktop.get() => "Таймер и питание",
            2 => "Интервал смены фото",
            3 => "Журнал",
            _ => "Цвет и тема",
        };
        let buttons: &[(&str, gtk::ResponseType)] = if id == 3 {
            &[("Закрыть", Cancel)]
        } else {
            &[("Отмена", Cancel), ("Готово", Accept)]
        };
        let dialog = gtk::Dialog::with_buttons(
            Some(title),
            Some(&self.win),
            gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
            buttons,
        );
        dialog.set_widget_name("qf");
        dialog.set_default_size(if id == 3 { 670 } else { 490 }, -1);
        if let Some(ok) = dialog.widget_for_response(Accept) {
            ok.style_context().add_class("suggested-action");
        }
        let body = section(V, 12, 18, "settings");
        push(&dialog.content_area(), &body, true);
        push(&body, &label(title, "heading"), false);
        match id {
            1 => self.playback_panel(&dialog, &body),
            2 => self.timer_panel(&dialog, &body),
            3 => self.log_panel(&dialog, &body),
            _ => self.color_panel(&dialog, &body),
        }
        dialog.close();
        self.panel.set(false);
    }
    fn playback_panel(self: &Rc<Self>, dialog: &gtk::Dialog, body: &Panel) {
        let p = self.prefs.borrow().clone();
        let cfg = &p.photos;
        let desktop = self.desktop.get();
        let (effect, _) = if desktop {
            options(
                body,
                "Переход на рабочем столе и в предпросмотре",
                &["Размытие", "Плавно", "Сразу"],
                if !p.smooth {
                    2
                } else {
                    usize::from(!p.blur_transition)
                },
            )
        } else {
            options(
                body,
                "Анимации Hyprlock",
                &["Плавно", "Сразу"],
                usize::from(!p.smooth),
            )
        };
        let (mode, _) = options(body, "Размещение на экране", &MODES, cfg.mode);
        let dark = spin(body, "Затемнение, %", cfg.dark.into(), 0., 80.);
        let blur = spin(body, "Размытие фона", cfg.blur.into(), 1., 25.);
        let shuffle = check(body, "Случайный порядок", cfg.random);
        let sub = check(body, "Включать подпапки", cfg.recursive);
        if !desktop {
            push(
                body,
                &label(
                    "Изменение анимаций действует на весь экран Hyprlock.",
                    "muted",
                ),
                false,
            );
        }
        push(
            body,
            &label(
                "Чтобы сохранить настройки, нажмите кнопку внизу главного окна.",
                "muted",
            ),
            false,
        );
        if !accepted(dialog) {
            return;
        }
        dark.update();
        blur.update();
        let mut next = p.clone();
        next.smooth = effect.get() != if desktop { 2 } else { 1 };
        next.blur_transition = desktop && effect.get() == 0;
        next.photos.mode = mode.get();
        next.photos.dark = dark.value_as_int() as u8;
        next.photos.blur = blur.value_as_int() as u8;
        next.photos.random = shuffle.is_active();
        next.photos.recursive = sub.is_active();
        if next.photos == p.photos
            && next.smooth == p.smooth
            && next.blur_transition == p.blur_transition
        {
            return;
        }
        self.prefs.replace(next);
        self.modified();
        if cfg.recursive != sub.is_active() {
            self.rescan();
        } else {
            self.show();
        }
    }
    fn timer_panel(self: &Rc<Self>, dialog: &gtk::Dialog, body: &Panel) {
        let cfg = self.prefs.borrow().photos.clone();
        let power =
            quietframe_omarchy::player::battery(Path::new("/sys/class/power_supply")).is_some();
        let (choice, selectors) = options(body, "", &["Сеть", "Батарея"], usize::from(power));
        let times = Rc::new([Cell::new(cfg.ac), Cell::new(cfg.battery)]);
        let grid = gtk::Grid::new();
        grid.set_column_homogeneous(true);
        grid.set_column_spacing(5);
        grid.set_row_spacing(6);
        push(body, &grid, false);
        let field = spin(body, "Своё время, с", times[choice.get()].get(), 5., 3600.);
        let mut chips = Vec::new();
        for (i, sec) in PRESETS.iter().copied().enumerate() {
            let text = match sec {
                3600 => "1 ч".to_string(),
                60.. => format!("{} мин", sec / 60),
                _ => format!("{sec} с"),
            };
            let chip = button(&text, "raised");
            let target = field.downgrade();
            chip.connect_clicked(move |_| {
                if let Some(s) = target.upgrade() {
                    s.set_value(sec as f64)
                }
            });
            grid.attach(&chip, (i % 5) as i32, (i / 5) as i32, 1, 1);
            chips.push(chip);
        }
        let info = label("", "muted");
        push(body, &info, false);
        let update = {
            let times = times.clone();
            let choice = choice.clone();
            move |s: &gtk::SpinButton| {
                let n = s.value_as_int() as u64;
                times[choice.get()].set(n);
                for (i, b) in chips.iter().enumerate() {
                    let context = b.style_context();
                    context.remove_class("selected");
                    context.remove_class("raised");
                    context.add_class(if PRESETS[i] == n {
                        "selected"
                    } else {
                        "raised"
                    });
                }
                info.set_text(&format!(
                    "Сеть   {} с      ·      Батарея   {} с      ·      от 5 до 3600 секунд",
                    times[0].get(),
                    times[1].get()
                ));
            }
        };
        update(&field);
        field.connect_value_changed(update);
        for (i, w) in selectors.iter().enumerate() {
            let times = times.clone();
            let field = field.clone();
            w.connect_clicked(move |_| field.set_value(times[i].get() as f64));
        }
        let low = check(body, "Пауза при заряде 15% и ниже", cfg.save_power);
        let fullscreen = self.desktop.get().then(|| {
            check(
                body,
                "Пауза в полноэкранном режиме",
                self.play.pause_fullscreen.get(),
            )
        });
        let start = self.desktop.get().then(|| {
            check(
                body,
                "Запускать в трее при входе",
                self.paths.startup_path().is_file(),
            )
        });
        if !accepted(dialog) {
            return;
        }
        field.update();
        if let Some(fullscreen) = fullscreen {
            if let Err(e) = self.set_fullscreen_pause(fullscreen.is_active()) {
                self.dialog(&format!("{e:#}"), false);
            }
        }
        if let Some(start) = start {
            if self.paths.startup_path().is_file() != start.is_active() {
                if let Err(e) = self.paths.startup(start.is_active()) {
                    self.dialog(&format!("{e:#}"), false);
                }
            }
        }
        let mut next = cfg.clone();
        next.ac = times[0].get();
        next.battery = times[1].get();
        next.save_power = low.is_active();
        if cfg != next {
            self.prefs.borrow_mut().photos = next;
            self.stop_preview();
            self.modified();
            self.show();
        }
    }
    fn color_panel(self: &Rc<Self>, dialog: &gtk::Dialog, body: &Panel) {
        let before = self.look.get();
        let (theme, selectors) = options(
            body,
            "Тема",
            &["Системная", "Тёмная", "Бежевая", "AMOLED"],
            before.theme,
        );
        for w in selectors {
            let weak = Rc::downgrade(self);
            let theme = theme.clone();
            w.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade() {
                    s.look.set(theme::Look {
                        theme: theme.get(),
                        ..s.look.get()
                    });
                    s.palette();
                }
            });
        }
        push(body, &label("Выбрать цвет", "caption"), false);
        let slider = gtk::Scale::with_range(H, 0., 360., 1.);
        slider.set_draw_value(false);
        slider.set_value(before.hue as f64);
        push(body, &slider, false);
        let row = section(H, 12, 3, "palette");
        row.set_homogeneous(true);
        let mut dots = vec![];
        for (i, hue) in theme::HUES.into_iter().enumerate() {
            let b = button("", &format!("hue{i}"));
            let target = slider.downgrade();
            b.connect_clicked(move |_| {
                if let Some(scale) = target.upgrade() {
                    scale.set_value(hue as f64)
                }
            });
            b.set_tooltip_text(Some(
                ["Коралл", "Песок", "Мята", "Небо", "Сирень", "Роза"][i],
            ));
            push(&row, &b, true);
            dots.push(b);
        }
        let weak = Rc::downgrade(self);
        let live = move |scale: &gtk::Scale| {
            let Some(s) = weak.upgrade() else { return };
            let hue = scale.value() as u16;
            for (i, b) in dots.iter().enumerate() {
                if hue == theme::HUES[i] {
                    b.style_context().add_class("mark");
                } else {
                    b.style_context().remove_class("mark");
                }
            }
            s.look.set(theme::Look {
                hue,
                ..s.look.get()
            });
            s.palette();
        };
        live(&slider);
        slider.connect_value_changed(live);
        push(body, &row, false);
        push(body, &label("Оттенки палитры", "caption"), false);
        let tones = section(H, 5, 0, "tones");
        tones.set_homogeneous(true);
        for i in 0..5 {
            push(&tones, &label("", &format!("tone{i}")), true);
        }
        push(body, &tones, false);
        let reduce = check(body, "Уменьшить движение", before.reduce);
        if accepted(dialog) {
            self.save_look(theme::Look {
                reduce: reduce.is_active(),
                ..self.look.get()
            });
        } else {
            self.look.set(before);
            self.palette();
        }
    }
    pub(super) fn copy_log(&self) -> bool {
        let file = self.paths.cache.join("journal.log");
        if !file.is_file() {
            self.note("Журнал пока пуст");
            return false;
        }
        let uri = gtk::gio::File::for_path(file).uri();
        let targets = [
            gtk::TargetEntry::new("text/uri-list", gtk::TargetFlags::empty(), 0),
            gtk::TargetEntry::new("x-special/gnome-copied-files", gtk::TargetFlags::empty(), 1),
        ];
        let ok = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_with_data(
            &targets,
            move |_, data, info| {
                if info == 0 {
                    data.set_uris(&[uri.as_str()]);
                } else {
                    data.set(
                        &gdk::Atom::intern("x-special/gnome-copied-files"),
                        8,
                        format!("copy\n{uri}").as_bytes(),
                    );
                }
            },
        );
        self.note(if ok {
            "Скопирован journal.log"
        } else {
            "Буфер обмена недоступен"
        });
        ok
    }
    fn log_panel(self: &Rc<Self>, dialog: &gtk::Dialog, body: &Panel) {
        let path = self.paths.cache.join("journal.log");
        let log = label("", "log");
        log.set_selectable(true);
        log.set_line_wrap(true);
        log.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
        log.set_width_chars(12);
        log.set_yalign(0.);
        let sc = scroll(&log);
        sc.set_height_request(240);
        push(body, &sc, true);
        let load = move || {
            let text = fs::read_to_string(&path).unwrap_or_default();
            if text.is_empty() {
                log.set_text("Журнал пуст");
            } else {
                log.set_text(&text.lines().rev().take(100).collect::<Vec<_>>().join("\n"));
            }
        };
        load();
        let row = section(H, 8, 0, "logactions");
        let refresh = button("Обновить", "raised");
        refresh.connect_clicked(move |_| load());
        let copy = button("Копировать файл", "secondary");
        let note = label("Ctrl+C", "muted");
        connect(&copy, self, {
            let l = note.clone();
            move |s| {
                l.set_text(if s.copy_log() {
                    "Файл в буфере"
                } else {
                    "Файл недоступен"
                })
            }
        });
        push(&row, &refresh, false);
        push(&row, &copy, false);
        push(&row, &note, true);
        dialog.connect_key_press_event(move |_, e| {
            if e.state().contains(gdk::ModifierType::CONTROL_MASK)
                && matches!(
                    e.keyval(),
                    gdk::keys::constants::c
                        | gdk::keys::constants::C
                        | gdk::keys::constants::Cyrillic_es
                )
            {
                copy.emit_clicked();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        push(body, &row, false);
        push(
            body,
            &label(
                "Перед отправкой проверьте, нет ли в журнале личных путей.",
                "muted",
            ),
            false,
        );
        accepted(dialog);
    }
}
