use super::*;
use media::{Key, Kind};
use Action::*;
#[derive(PartialEq, Copy, Clone)]
enum Style {
    Plain,
    Quiet,
    Active,
    Primary,
    Warn,
}
use Style::*;
impl App {
    fn button(
        &mut self,
        d: &Canvas,
        q: R,
        a: Action,
        icon: Option<Icon>,
        title: &str,
        style: Style,
    ) {
        self.buttons.push((q, a));
        let p = d.p;
        let over = self.hover == Some(a);
        let fg = match style {
            Primary => p.on_primary,
            Active => p.accent,
            Warn => p.danger,
            _ => {
                if over {
                    p.accent
                } else {
                    p.text
                }
            }
        };
        let bg = match style {
            Primary => Some(if over {
                if self.profiles.cfg.beige {
                    0x125246
                } else {
                    0x2475BE
                }
            } else {
                p.primary
            }),
            Active => Some(p.select),
            _ if over => Some(p.hover),
            Quiet => Some(p.raised),
            _ => None,
        };
        if let Some(c) = bg {
            d.box_(q, 7, c)
        }
        if let Some(s) = icon {
            d.icon(
                if title.is_empty() {
                    q.left + (q.w() - 20) / 2
                } else {
                    q.left + 10
                },
                q.top + (q.h() - 20) / 2,
                s,
                if style == Plain && !over { p.dim } else { fg },
            );
        }
        if !title.is_empty() {
            if icon.is_some() {
                d.text(
                    r(q.left + 37, q.top, q.w() - 40, q.h()),
                    title,
                    STRONG,
                    fg,
                    LEFT,
                )
            } else {
                d.text(q, title, STRONG, fg, CENTER)
            }
        }
    }
    fn switch(&mut self, d: &Canvas, q: R, a: Action, title: &str, on: bool) {
        let p = d.p;
        self.buttons.push((q, a));
        let color = if self.hover == Some(a) {
            p.accent
        } else {
            p.text
        };
        d.text(
            r(q.left, q.top, q.w() - 44, q.h()),
            title,
            BODY,
            color,
            RIGHT,
        );
        let x = q.right - 34;
        let y = q.top + q.h() / 2 - 10;
        d.box_(r(x, y, 34, 20), 10, if on { p.primary } else { p.line });
        d.dot(
            x + if on { 17 } else { 3 },
            y + 3,
            14,
            if on { p.on_primary } else { p.dim },
        );
    }
    fn top(&mut self, d: &Canvas, w: i32) {
        let p = d.p;
        d.panel(r(14, 12, w - 28, 64), 12, p.layer, p.line);
        d.logo(32, 27);
        let x = if w >= 1030 {
            d.text(r(75, 12, 121, 64), "QuietFrame", BRAND, p.text, LEFT);
            206
        } else {
            82
        };
        let desktop = self.profiles.target == Target::Desktop;
        d.panel(r(x, 21, 322, 46), 10, p.bg, p.line);
        self.button(
            d,
            r(x + 4, 25, 144, 38),
            Select(Target::Lock),
            Some(Icon::Lock),
            "Блокировка",
            if desktop { Plain } else { Active },
        );
        self.button(
            d,
            r(x + 150, 25, 168, 38),
            Select(Target::Desktop),
            Some(Icon::Monitor),
            "Рабочий стол",
            if desktop { Active } else { Plain },
        );
        let add = x + 339;
        let free = w - 228 - add;
        let add_width = if free >= 265 { 167 } else { 44 };
        self.button(
            d,
            r(add, 25, add_width, 38),
            Add,
            Some(Icon::Add),
            if add_width > 44 {
                "Добавить папку"
            } else {
                ""
            },
            Quiet,
        );
        self.button(
            d,
            r(add + add_width + 6, 25, 42, 38),
            Refresh,
            Some(Icon::Sync),
            "",
            Plain,
        );
        let label = free >= 364;
        self.button(
            d,
            r(add + add_width + 53, 25, if label { 140 } else { 42 }, 38),
            Personalize,
            Some(Icon::Windows),
            if label { "Фон Windows" } else { "" },
            Plain,
        );
        self.button(
            d,
            r(w - 222, 25, 40, 38),
            Theme,
            Some(if self.profiles.cfg.beige {
                Icon::Moon
            } else {
                Icon::Sun
            }),
            "",
            Quiet,
        );
        d.box_(r(w - 169, 30, 1, 28), 0, p.line);
        let arm = r(w - 155, 25, 123, 38);
        let action = Arm(self.profiles.target);
        let state = if desktop {
            if self.profiles.enabled {
                Schedule::Enabled
            } else {
                Schedule::Disabled
            }
        } else {
            self.schedule
        };
        match state {
            Schedule::Checking => {
                d.box_(arm, 7, p.raised);
                d.text(arm, "Проверка…", STRONG, p.dim, CENTER);
            }
            Schedule::Failed => self.button(d, arm, action, Some(Icon::Sync), "Повторить", Warn),
            Schedule::Disabled => {
                self.button(d, arm, action, Some(Icon::Play), "Включить", Primary)
            }
            Schedule::Enabled => self.button(d, arm, action, Some(Icon::Stop), "Отключить", Active),
        }
    }
    fn bottom(&mut self, d: &Canvas, w: i32, h: i32) -> i32 {
        let p = d.p;
        let y = h - 76;
        d.panel(r(14, y, w - 28, 64), 12, p.layer, p.line);
        for (t, ic, caption, x, width) in [
            (Tab::Display, Icon::Monitor, "Показ", 27, 104),
            (Tab::Power, Icon::Clock, "Интервал и питание", 140, 193),
            (Tab::Log, Icon::Journal, "Журнал", 342, 114),
        ] {
            self.button(
                d,
                r(x, y + 11, width, 42),
                Action::Drawer(t),
                Some(ic),
                caption,
                if self.tab == Some(t) { Active } else { Plain },
            );
            if t != Tab::Log {
                d.box_(r(x + width + 4, y + 21, 1, 22), 0, p.line)
            }
        }
        let total: usize = self.gallery.albums.iter().map(|a| a.included).sum();
        let desktop = self.profiles.target == Target::Desktop;
        let next = desktop && self.profiles.enabled;
        if next {
            let big = w >= 920;
            self.button(
                d,
                r(475, y + 13, if big { 166 } else { 44 }, 38),
                NextPhoto,
                Some(Icon::Next),
                if big {
                    "Следующее фото"
                } else {
                    ""
                },
                Quiet,
            );
        }
        if w >= if next { 1080 } else { 892 } {
            let x = w - 424;
            d.icon(x, y + 22, Icon::Photo, p.dim);
            let text = if self.scanning {
                "Поиск фото…".to_string()
            } else {
                format!("В показе  {total} из {}", self.photos.len())
            };
            d.text(r(x + 28, y, 150, 64), &text, SMALL, p.text, LEFT);
        }
        d.box_(r(w - 235, y + 20, 1, 24), 0, p.line);
        use wallpaper::Status;
        let (status, c) = if desktop {
            if !self.profiles.enabled {
                ("Показ выключен", p.dim)
            } else {
                match self.wallpaper.status {
                    Status::Starting => ("Подготовка обоев…", p.dim),
                    Status::Playing => ("Показ включён", p.success),
                    Status::Paused => ("Пауза", p.warm),
                    Status::LowBattery => ("Пауза • заряд ≤ 15%", p.warm),
                    Status::Single => ("Выбрано одно фото", p.success),
                    Status::Empty => ("Нет доступных фото", p.warm),
                    Status::Error => ("Ошибка • см. журнал", p.danger),
                }
            }
        } else {
            match self.schedule {
                Schedule::Checking => ("Проверка запуска…", p.dim),
                Schedule::Failed => ("Ошибка проверки", p.danger),
                Schedule::Enabled => ("Автозапуск включён", p.success),
                Schedule::Disabled => ("Автозапуск выключен", p.dim),
            }
        };
        d.dot(w - 214, y + 28, 8, c);
        d.text(r(w - 197, y, 175, 64), status, SMALL, c, LEFT);
        let Some(tab) = self.tab else { return y - 14 };
        let height = match tab {
            Tab::Log => 140,
            Tab::Power => 142,
            Tab::Display => 106,
        };
        let top = y - height - 8;
        d.panel(r(14, top, w - 28, height), 11, p.layer, p.line);
        self.button(
            d,
            r(w - 62, top + 9, 36, 36),
            Close,
            Some(Icon::Close),
            "",
            Plain,
        );
        match tab {
            Tab::Display => {
                let cw = (w - 375) / 4;
                d.text(r(34, top + 11, 310, 26), "Кадрирование", BODY, p.dim, LEFT);
                for (i, s) in MODES.iter().enumerate() {
                    self.button(
                        d,
                        r(32 + i as i32 * cw, top + 46, cw - 6, 39),
                        Mode(i),
                        None,
                        s,
                        if self.profiles.cfg.mode == i {
                            Active
                        } else {
                            Quiet
                        },
                    );
                }
                let x = 32 + 4 * cw + 13;
                d.text(r(x, top + 11, 127, 26), "Затемнение", BODY, p.dim, LEFT);
                d.text(
                    r(x + 137, top + 11, 127, 26),
                    "Размытие фона",
                    BODY,
                    p.dim,
                    LEFT,
                );
                self.button(
                    d,
                    r(x, top + 46, 127, 39),
                    Dark,
                    Some(Icon::Moon),
                    &format!("{} %", self.profiles.cfg.dark),
                    Quiet,
                );
                self.button(
                    d,
                    r(x + 137, top + 46, 127, 39),
                    Blur,
                    Some(Icon::Photo),
                    &format!("{}", self.profiles.cfg.blur),
                    Quiet,
                );
            }
            Tab::Power => {
                let title = if self.edit.is_some() {
                    "Введите 5–3600 с   ·   Enter — сохранить"
                } else {
                    "Интервал смены фото"
                };
                d.text(r(34, top + 8, w - 450, 30), title, NAME, p.text, LEFT);
                if self.edit.is_none() && w >= 920 {
                    d.text(
                        r(243, top + 8, w - 660, 30),
                        "Нажмите на число для ввода секунд",
                        SMALL,
                        p.dim,
                        LEFT,
                    );
                }
                self.switch(
                    d,
                    r(w - 406, top + 6, 320, 34),
                    Economy,
                    "Один кадр при заряде 15% и ниже",
                    self.profiles.cfg.save_power,
                );
                for (row, (src, icon, label)) in [
                    (Supply::Mains, Icon::Clock, "От сети"),
                    (Supply::Battery, Icon::Power, "От батареи"),
                ]
                .into_iter()
                .enumerate()
                {
                    let yy = top + 46 + row as i32 * 43;
                    let value = self.profiles.cfg.interval(src);
                    d.icon(34, yy + 7, icon, p.dim);
                    d.text(r(63, yy, 96, 34), label, STRONG, p.text, LEFT);
                    self.button(
                        d,
                        r(162, yy, 34, 34),
                        SetInterval(src, value.saturating_sub(1).max(MIN_SECONDS)),
                        None,
                        "−",
                        Quiet,
                    );
                    let field = r(201, yy, 85, 34);
                    if let Some((_, digits)) = self.edit.as_ref().filter(|(s, _)| *s == src) {
                        d.panel(field, 7, p.select, p.accent);
                        d.text(field, &format!("{digits}| с"), STRONG, p.accent, CENTER);
                    } else {
                        self.button(
                            d,
                            field,
                            EditInterval(src),
                            None,
                            &format!("{value} с"),
                            Quiet,
                        );
                    }
                    self.button(
                        d,
                        r(291, yy, 34, 34),
                        SetInterval(src, (value + 1).min(MAX_SECONDS)),
                        None,
                        "+",
                        Quiet,
                    );
                    d.box_(r(342, yy + 4, 1, 26), 0, p.line);
                    let compact = [5, 10, 15, 30, 60, 300, 3600];
                    let choices: &[u64] = if w >= 1010 { &PRESETS } else { &compact };
                    let step = (w - 384) / choices.len() as i32;
                    for (i, &v) in choices.iter().enumerate() {
                        self.button(
                            d,
                            r(357 + i as i32 * step, yy, step - 5, 34),
                            SetInterval(src, v),
                            None,
                            &time(v),
                            if v == value { Active } else { Quiet },
                        );
                    }
                }
            }
            Tab::Log => {
                self.button(
                    d,
                    r(w - 332, top + 11, 145, 34),
                    Journal,
                    Some(Icon::Journal),
                    "Открыть лог",
                    Quiet,
                );
                self.button(
                    d,
                    r(w - 178, top + 11, 102, 34),
                    Clear,
                    None,
                    "Очистить",
                    Quiet,
                );
                d.text(
                    r(34, top + 13, w - 384, 28),
                    "Последние события",
                    NAME,
                    p.text,
                    LEFT,
                );
                for (i, l) in self.journal.lines().rev().take(3).enumerate() {
                    d.text(
                        r(34, top + 51 + i as i32 * 25, w - 68, 23),
                        l,
                        SMALL,
                        if l.contains("Ошибка") {
                            p.danger
                        } else {
                            p.dim
                        },
                        LEFT,
                    )
                }
            }
        }
        top - 12
    }
    fn home(&mut self, d: &Canvas, w: i32, bottom: i32) {
        let p = d.p;
        let n = self.profiles.cfg.folders.len();
        d.text(r(25, 82, 152, 54), "Мои папки", TITLE, p.text, LEFT);
        self.switch(
            d,
            r(w - 427, 88, 185, 42),
            Shuffle,
            "Перемешивать",
            self.profiles.cfg.random,
        );
        self.switch(
            d,
            r(w - 238, 88, 211, 42),
            Recursive,
            "Включать подпапки",
            self.profiles.cfg.recursive,
        );
        let y = 144;
        let h = bottom - y;
        if n == 0 {
            d.panel(r(14, y, w - 28, h), 13, p.layer, p.line);
            let (x, cy) = (w / 2, y + h / 2);
            if h > 242 {
                d.box_(r(x - 43, cy - 107, 86, 72), 14, p.select);
                d.panel(r(x - 29, cy - 96, 41, 38), 6, p.layer, p.accent);
                d.box_(r(x - 11, cy - 85, 42, 38), 7, p.primary);
                d.icon(x, cy - 76, Icon::Photo, p.on_primary);
            }
            let b = if h > 242 { cy - 18 } else { cy - 62 };
            d.text(
                r(30, b, w - 60, 32),
                "Добавьте первую папку",
                TITLE,
                p.text,
                CENTER,
            );
            d.text(
                r(30, b + 37, w - 60, 26),
                if self.profiles.target == Target::Desktop {
                    "Выберите локальную папку с фотографиями для рабочего стола."
                } else {
                    "Выберите локальную папку с фотографиями для экрана блокировки."
                },
                BODY,
                p.dim,
                CENTER,
            );
            self.button(
                d,
                r(x - 86, b + 82, 172, 40),
                Add,
                Some(Icon::Add),
                "Добавить папку",
                Primary,
            );
            return;
        }
        let cols = if n == 1 {
            2
        } else {
            ((w - 16) / 330).clamp(2, 5)
        };
        let rows = if n == 1 { 1 } else { (h / 194).clamp(1, 4) };
        let cell_w = (w - 28 - (cols - 1) * 14) / cols;
        let cell_h = ((h - (rows - 1) * 14) / rows).min((cell_w * 55 / 100 + 71).min(398));
        self.page_size = (cols * rows) as usize;
        let pages = n.div_ceil(self.page_size);
        self.gallery.page = self.gallery.page.min(pages - 1);
        if pages > 1 {
            self.button(d, r(176, 92, 32, 34), Grid(-1), Some(Icon::Left), "", Quiet);
            d.text(
                r(208, 92, 74, 34),
                &format!("{} / {pages}", self.gallery.page + 1),
                SMALL,
                p.dim,
                CENTER,
            );
            self.button(d, r(282, 92, 32, 34), Grid(1), Some(Icon::Right), "", Quiet);
        }
        for j in 0..self.page_size {
            let i = self.gallery.page * self.page_size + j;
            let x = 14 + (j as i32 % cols) * (cell_w + 14);
            let y = y + (j as i32 / cols) * (cell_h + 14);
            let q = r(x, y, cell_w, cell_h);
            if i == n {
                self.buttons.push((q, Add));
                let hy = y + cell_h / 2;
                d.panel(
                    q,
                    12,
                    if self.hover == Some(Add) {
                        p.hover
                    } else {
                        p.bg
                    },
                    if self.hover == Some(Add) {
                        p.accent
                    } else {
                        p.line
                    },
                );
                d.box_(r(x + cell_w / 2 - 19, hy - 37, 38, 38), 11, p.raised);
                d.icon(x + cell_w / 2 - 10, hy - 28, Icon::Plus, p.accent);
                d.text(
                    r(x, hy + 10, cell_w, 26),
                    "Добавить папку",
                    STRONG,
                    p.dim,
                    CENTER,
                );
                break;
            }
            let over = self.hover == Some(Folder(i));
            self.buttons.push((q, Folder(i)));
            d.panel(
                q,
                12,
                if over { p.hover } else { p.layer },
                if over { p.accent } else { p.line },
            );
            let area = r(x + 9, y + 9, cell_w - 18, cell_h - 79);
            d.box_(area, 7, p.stage);
            let album = &self.gallery.albums[i];
            let total = album.files.len();
            if let Some(&file) = album
                .files
                .iter()
                .find(|&&idx| !self.profiles.cfg.exclude.contains(&self.photos[idx].path))
                .or_else(|| album.files.first())
            {
                match self
                    .media
                    .get(Key(self.photos[file].path.clone(), Kind::Cover))
                {
                    Ok(img) => d.image(area, img, 7),
                    Err(s) => d.text(area, s, SMALL, p.dim, CENTER),
                }
            } else {
                d.text(
                    area,
                    if self.scanning {
                        "Поиск фото…"
                    } else {
                        "Нет доступных фото"
                    },
                    BODY,
                    p.dim,
                    CENTER,
                )
            }
            let base = q.bottom - 66;
            d.icon(x + 17, base + 10, Icon::Folder, p.warm);
            d.text(
                r(x + 46, base + 6, cell_w - 95, 27),
                &name(&self.profiles.cfg.folders[i]),
                NAME,
                p.text,
                LEFT,
            );
            let count = if self.scanning {
                "Чтение папки".to_string()
            } else {
                format!("В показе  {} из {total}", album.included)
            };
            d.text(
                r(x + 46, base + 31, cell_w - 88, 23),
                &count,
                SMALL,
                p.dim,
                LEFT,
            );
            d.icon(
                q.right - 37,
                base + 21,
                Icon::Right,
                if over { p.accent } else { p.dim },
            );
        }
    }
    fn preview(&mut self, d: &Canvas, q: R, big: bool) {
        let p = d.p;
        let Some(i) = self.gallery.current() else {
            return;
        };
        let total = self.gallery.files().len();
        let photo = &self.photos[i];
        d.panel(q, 12, p.layer, p.line);
        let (sw, sh) = self.screen;
        let key = Key(
            photo.path.clone(),
            Kind::Screen {
                w: sw,
                h: sh,
                mode: self.profiles.cfg.mode,
                dark: self.profiles.cfg.dark,
                blur: self.profiles.cfg.blur,
            },
        );
        let x = q.left + 17;
        let top = q.top;
        let small = q.h() < 290;
        d.text(
            r(x, top + 8, q.w() - 210, 34),
            if big {
                "Просмотр фото"
            } else {
                "Предпросмотр"
            },
            NAME,
            p.text,
            LEFT,
        );
        d.text(
            r(q.right - 185, top + 8, 116, 34),
            &format!("{} / {total}", self.gallery.selected + 1),
            BODY,
            p.dim,
            RIGHT,
        );
        self.button(
            d,
            r(q.right - 52, top + 7, 36, 36),
            Zoom,
            Some(if big { Icon::Close } else { Icon::Zoom }),
            "",
            Quiet,
        );
        let area = r(
            q.left + 14,
            top + 51,
            q.w() - 28,
            q.h() - if small { 102 } else { 134 },
        );
        d.box_(area, 8, p.stage);
        self.buttons.push((area, Zoom));
        let mut info = String::new();
        let photo = &self.photos[i];
        match self.media.get(key) {
            Ok(img) => {
                let (iw, ih) = img.original;
                info = format!("{iw} × {ih}   ·   ");
                let scale = (area.w() as f32 / img.w as f32).min(area.h() as f32 / img.h as f32);
                let (w, h) = (
                    (scale * img.w as f32).round() as i32,
                    (scale * img.h as f32).round() as i32,
                );
                d.image(
                    r(
                        area.left + (area.w() - w) / 2,
                        area.top + (area.h() - h) / 2,
                        w,
                        h,
                    ),
                    img,
                    7,
                );
            }
            Err(s) => d.text(area, s, BODY, p.dim, CENTER),
        }
        let y = q.bottom - if small { 48 } else { 69 };
        d.text(
            r(x, y + 2, q.w() - 138, 28),
            &name(&photo.path),
            STRONG,
            p.text,
            LEFT,
        );
        if !small {
            info += &format!(
                "{:.2} МБ   ·   {}",
                photo.size as f64 / 1048576.,
                MODES[self.profiles.cfg.mode]
            );
            d.text(r(x, y + 29, q.w() - 140, 24), &info, SMALL, p.dim, LEFT);
        }
        let cy = q.bottom - if small { 43 } else { 56 };
        self.button(
            d,
            r(q.right - 98, cy, 37, 36),
            Move(-1),
            Some(Icon::Left),
            "",
            Quiet,
        );
        self.button(
            d,
            r(q.right - 52, cy, 37, 36),
            Move(1),
            Some(Icon::Right),
            "",
            Quiet,
        );
    }
    fn album(&mut self, d: &Canvas, w: i32, bottom: i32, f: usize) {
        let p = d.p;
        let path = &self.profiles.cfg.folders[f];
        let title = name(path);
        let detail = path.to_string_lossy().to_string();
        self.button(
            d,
            r(14, 93, 107, 38),
            Home,
            Some(Icon::Back),
            "Папки",
            Quiet,
        );
        d.text(r(140, 82, w - 345, 31), &title, NAME, p.text, LEFT);
        d.text(r(140, 109, w - 345, 23), &detail, SMALL, p.dim, LEFT);
        self.button(
            d,
            r(w - 179, 93, 162, 38),
            Remove,
            Some(Icon::Remove),
            "Убрать папку",
            Warn,
        );
        let h = bottom - 144;
        let count = self.gallery.files().len();
        if count == 0 {
            let q = r(14, 144, w - 28, h);
            d.panel(q, 12, p.layer, p.line);
            if self.scanning {
                d.text(q, "Поиск фотографий…", NAME, p.dim, CENTER);
                return;
            }
            d.text(
                r(q.left, 144 + h / 2 - 43, q.w(), 33),
                "Здесь пока нет доступных фото",
                NAME,
                p.text,
                CENTER,
            );
            d.text(
                r(32, 144 + h / 2 - 5, w - 64, 29),
                "Проверьте путь и вложенные папки. Поддерживаются JPG, PNG, BMP и WebP.",
                BODY,
                p.dim,
                CENTER,
            );
            return;
        }
        let lw = ((w - 42) * 39 / 100).clamp(310, 520);
        let row_h = if h >= 388 { 58 } else { 48 };
        let rows = ((h - 62) / row_h).max(1) as usize;
        if self.rows != rows {
            self.rows = rows;
            self.gallery.reveal(rows);
        }
        self.gallery.offset = self.gallery.offset.min(count.saturating_sub(rows));
        self.preview(d, r(28 + lw, 144, w - 42 - lw, h), false);
        let list = r(14, 144, lw, h);
        d.panel(list, 12, p.layer, p.line);
        let n = self.gallery.albums[f].included;
        d.text(
            r(31, 153, lw - 145, 32),
            &format!("Фото  ·  {count}"),
            NAME,
            p.text,
            LEFT,
        );
        self.button(
            d,
            r(list.right - 138, 154, 125, 30),
            All,
            None,
            if n == count {
                "Снять все"
            } else {
                "Выбрать все"
            },
            if self.hover == Some(All) {
                Active
            } else {
                Quiet
            },
        );
        let has_scroll = count > rows;
        let spare = if has_scroll { 27 } else { 9 };
        let offset = self.gallery.offset;
        for j in offset..count.min(offset + rows) {
            let i = self.gallery.files()[j];
            let file = &self.photos[i];
            let top = 196 + (j - offset) as i32 * row_h;
            let row = r(22, top, lw - 8 - spare, row_h - 3);
            let cy = top + (row_h - 3) / 2;
            let sel = j == self.gallery.selected;
            self.buttons.push((row, Row(j)));
            self.buttons.push((r(22, top, 37, row_h - 3), Toggle(j)));
            let on = !self.profiles.cfg.exclude.contains(&file.path);
            let over = self.hover == Some(Row(j)) || self.hover == Some(Toggle(j));
            if sel {
                d.box_(row, 7, p.select);
                d.box_(r(22, cy - 12, 3, 24), 1, p.accent);
            } else if over {
                d.box_(row, 7, p.hover)
            }
            if on {
                d.box_(r(34, cy - 8, 16, 16), 4, p.primary);
                d.icon(32, cy - 10, Icon::Check, p.on_primary);
            } else {
                d.panel(r(34, cy - 8, 16, 16), 4, p.layer, p.dim);
            }
            let tile = r(62, cy - 18, 52, 36);
            if let Ok(img) = self.media.get(Key(file.path.clone(), Kind::Mini)) {
                d.image(tile, img, 5);
            } else {
                d.box_(tile, 5, p.stage);
                d.icon(78, cy - 10, Icon::Photo, p.dim);
            }
            d.text(
                r(126, cy - 22, row.right - 136, 24),
                &name(&file.path),
                BODY,
                if sel {
                    p.accent
                } else if !on {
                    p.dim
                } else {
                    p.text
                },
                LEFT,
            );
            let ext = file
                .path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_uppercase();
            let size = if file.size >= 1048576 {
                format!("{:.2} МБ", file.size as f64 / 1048576.)
            } else {
                format!("{} КБ", file.size.div_ceil(1024))
            };
            d.text(
                r(126, cy + 1, row.right - 136, 20),
                &format!("{ext}   ·   {size}"),
                TINY,
                p.dim,
                LEFT,
            );
        }
        if has_scroll {
            let x = list.right - 24;
            self.button(
                d,
                r(x, 193, 20, 22),
                Scroll(-(rows as isize)),
                Some(Icon::Up),
                "",
                Plain,
            );
            self.button(
                d,
                r(x, bottom - 32, 20, 22),
                Scroll(rows as isize),
                Some(Icon::Down),
                "",
                Plain,
            );
            let len = (bottom - 252).max(15);
            let thumb = ((len as i64 * rows as i64 / count as i64) as i32).max(14);
            let y = 217 + ((len - thumb) as i64 * offset as i64 / (count - rows) as i64) as i32;
            d.box_(r(x + 8, 217, 4, len), 2, p.line);
            let drag = Thumb(y - 217, (len - thumb).max(1));
            let over = self.drag.is_some() || self.hover == Some(drag);
            d.box_(
                if over {
                    r(x + 6, y, 8, thumb)
                } else {
                    r(x + 8, y, 4, thumb)
                },
                3,
                if over { p.accent } else { p.dim },
            );
            self.buttons.push((r(x, y, 20, thumb), drag));
            self.buttons
                .push((r(x, 217, 20, y - 217), Scroll(-(rows as isize))));
            self.buttons.push((
                r(x, y + thumb, 20, 217 + len - y - thumb),
                Scroll(rows as isize),
            ));
        }
    }
    pub(super) fn paint(&mut self, d: &Canvas, w: i32, h: i32) {
        self.buttons.clear();
        d.box_(r(0, 0, w + 2, h + 2), 0, d.p.bg);
        if self.gallery.expanded {
            self.preview(d, r(14, 12, w - 28, h - 24), true);
        } else {
            self.top(d, w);
            let bottom = self.bottom(d, w, h);
            if let Some(f) = self.gallery.folder {
                self.album(d, w, bottom, f)
            } else {
                self.home(d, w, bottom)
            }
        }
        self.media.load_next();
    }
}
