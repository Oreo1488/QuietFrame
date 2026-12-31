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
    Glass,
}
use Style::*;
fn state(on: bool) -> Style {
    if on {
        Active
    } else {
        Plain
    }
}
fn segment(on: bool) -> Style {
    if on {
        Primary
    } else {
        Quiet
    }
}
impl App {
    fn panel(&self, d: &Canvas, q: R, rad: i32) {
        if d.p.bg == 0 {
            d.panel(q, rad, d.p.layer, d.p.line)
        } else {
            d.box_(q, rad, d.p.layer)
        }
    }
    fn button(
        &mut self,
        d: &Canvas,
        q: R,
        a: Action,
        icon: Option<Icon>,
        label: &str,
        style: Style,
    ) {
        self.buttons.push((q, a));
        let p = d.p;
        let hover = self.hover == Some(a);
        let fg = match style {
            Primary => p.on_primary,
            Active => p.accent,
            Warn => p.danger,
            Glass => 0xffffff,
            Plain if !hover => p.dim,
            _ => p.text,
        };
        let radius = if hover || style == Primary && a == Play {
            q.h() / 3
        } else {
            q.h() / 2
        };
        match style {
            Glass => d.shade(q, radius, if hover { 195 } else { 149 }),
            Primary => d.box_(q, radius, p.primary),
            Active => d.box_(q, radius, p.select),
            _ if hover => d.box_(q, radius, p.hover),
            Quiet => d.box_(q, radius, p.raised),
            _ => {}
        }
        let narrow = q.w() < 147;
        let left = if narrow { 10 } else { 16 };
        if let Some(ic) = icon {
            d.icon(
                q.left
                    + if label.is_empty() {
                        (q.w() - 20) / 2
                    } else {
                        left
                    },
                q.top + (q.h() - 20) / 2,
                ic,
                fg,
            );
        }
        if !label.is_empty() {
            let start = if icon.is_some() { left + 27 } else { 4 };
            d.text(
                r(q.left + start, q.top, q.w() - start - 4, q.h()),
                label,
                if q.h() < 36 || q.w() < 91 {
                    SMALL
                } else if style == Plain {
                    BODY
                } else {
                    STRONG
                },
                fg,
                if icon.is_some() { LEFT } else { CENTER },
            );
        }
    }
    pub(super) fn paint(&mut self, d: &Canvas, w: i32, h: i32) {
        self.buttons.clear();
        let p = d.p;
        d.box_(r(0, 0, w + 3, h + 3), 0, p.bg);
        if self.gallery.expanded && self.gallery.current().is_some() {
            self.stage(d, r(14, 14, w - 28, h - 28));
        } else {
            let compact = w < 1100 || h < 660;
            let nav = if w < 940 {
                166
            } else if compact {
                192
            } else {
                232
            };
            self.nav_width = nav;
            let margin = if compact { 12 } else { 22 };
            let top = if compact { 78 } else { 106 };
            let bottom = h - if compact { 64 } else { 76 };
            let x = nav + 6;
            let right = w - margin;
            let area = r(x, top, right - x, bottom - top - 14);
            self.sidebar(d, nav, h);
            let target = self.profiles.target;
            let desktop = target == Target::Desktop;
            let f = self.gallery.folder.unwrap_or(self.all());
            let folder = f < self.profiles.cfg.folders.len();
            let title = if folder {
                name(&self.profiles.cfg.folders[f])
            } else if f == self.all() {
                "Моя подборка".into()
            } else {
                "Отдельные фото".into()
            };
            let place = if desktop {
                "Рабочий стол"
            } else {
                "Блокировка"
            };
            let stats = if self.scanning {
                format!("{place}   ·   Поиск фото…")
            } else {
                format!(
                    "{place}   ·   В показе {} из {}",
                    self.gallery.albums[self.all()].included,
                    self.photos.len()
                )
            };
            let (bw, sw, bh) = if w < 965 {
                (108, 91, 42)
            } else if compact {
                (150, 103, 44)
            } else {
                (184, 119, 51)
            };
            let y = (top - bh) / 2;
            let bx = right - sw - 2 * bw - 18;
            d.text(
                r(x + 2, y - 5, bx - x - 10, bh - 9),
                &title,
                if compact { TITLE } else { 7 },
                p.text,
                LEFT,
            );
            d.text(
                r(x + 2, y + bh - 14, bx - x - 6, 22),
                &stats,
                if compact { TINY } else { BODY },
                p.dim,
                LEFT,
            );
            self.button(
                d,
                r(bx, y, bw, bh),
                Add,
                Some(Icon::Add),
                if bw < 130 {
                    "Папка"
                } else {
                    "Добавить папку"
                },
                Quiet,
            );
            self.button(
                d,
                r(bx + bw + 9, y, bw, bh),
                AddPhotos,
                Some(Icon::Plus),
                if bw < 130 {
                    "Фото"
                } else {
                    "Добавить фото"
                },
                Active,
            );
            self.button(
                d,
                r(right - sw, y, sw, bh),
                Drawer(Tab::Display),
                Some(Icon::Movie),
                "Показ",
                Primary,
            );
            if self.gallery.current().is_some() {
                let gap = if compact { 12 } else { 18 };
                let width = (area.w() * 39 / 100).clamp(252, 525);
                self.stage(
                    d,
                    r(
                        area.left + width + gap,
                        top,
                        area.w() - width - gap,
                        area.h(),
                    ),
                );
                self.album(d, r(x, top, width, area.h()));
            } else {
                self.panel(d, area, 28);
                let mid = (area.left + area.right) / 2;
                let cy = (area.top + area.bottom) / 2 - 6;
                for (i, color) in [p.raised, p.select, p.primary].into_iter().enumerate() {
                    d.box_(
                        r(mid - 84 + i as i32 * 17, cy - 96 - i as i32 * 8, 128, 89),
                        20,
                        color,
                    );
                }
                d.lines(
                    mid - 50,
                    cy - 112,
                    &[(13, 69), (44, 38), (66, 58), (87, 34), (114, 61)],
                    p.on_primary,
                    4.,
                );
                d.dot(mid - 25, cy - 96, 14, p.on_primary);
                let label = if self.scanning {
                    "Ищем фотографии…"
                } else if !self.photos.is_empty() {
                    "Здесь пока нет снимков"
                } else {
                    "Соберите своё слайд-шоу"
                };
                d.text(
                    r(area.left, cy + 10, area.w(), 38),
                    label,
                    TITLE,
                    p.text,
                    CENTER,
                );
                d.text(
                    r(area.left, cy + 51, area.w(), 23),
                    "Перетащите фото и папки сюда или выберите их на компьютере",
                    BODY,
                    p.dim,
                    CENTER,
                );
                self.button(
                    d,
                    r(mid - 174, cy + 94, 170, 46),
                    Add,
                    Some(Icon::Add),
                    "Добавить папку",
                    Quiet,
                );
                self.button(
                    d,
                    r(mid + 4, cy + 94, 170, 46),
                    AddPhotos,
                    Some(Icon::Plus),
                    "Добавить фото",
                    Primary,
                );
            }
            let bh = if compact { 46 } else { 54 };
            self.panel(d, r(x, bottom, right - x, bh), 23);
            let by = bottom + (bh - 38) / 2;
            self.button(
                d,
                r(x + 8, by, 110, 38),
                Drawer(Tab::Log),
                Some(Icon::Journal),
                "Журнал",
                Plain,
            );
            if folder {
                self.button(
                    d,
                    r(x + 121, by, if compact { 42 } else { 160 }, 38),
                    Remove,
                    Some(Icon::Remove),
                    if compact {
                        ""
                    } else {
                        "Убрать папку"
                    },
                    Warn,
                );
            }
            let (caption, status, on) = if desktop {
                use wallpaper::Status::*;
                if self.profiles.enabled {
                    (
                        "Отключить",
                        match self.wallpaper.status {
                            Starting => "Подготовка…",
                            Playing => "Обои меняются",
                            Paused => "На паузе",
                            Fullscreen => "Пауза • полный экран",
                            LowBattery => "Экономия заряда",
                            Single => "Один снимок",
                            Empty => "Нет доступных фото",
                            Error => "Ошибка • см. журнал",
                        },
                        true,
                    )
                } else {
                    ("Включить", "Рабочий стол выключен", false)
                }
            } else {
                match self.schedule {
                    Schedule::Enabled => ("Отключить", "При блокировке включено", true),
                    Schedule::Disabled => ("Включить", "При блокировке выключено", false),
                    Schedule::Checking => ("Проверка", "Планировщик Windows", false),
                    Schedule::Failed => ("Повторить", "Проверьте Планировщик", false),
                }
            };
            let ax = right - 145;
            let sx = if folder {
                if compact {
                    x + 165
                } else {
                    x + 289
                }
            } else {
                x + 126
            };
            if desktop && on {
                self.button(
                    d,
                    r(sx, by, if compact { 42 } else { 170 }, 38),
                    NextPhoto,
                    Some(Icon::Next),
                    if compact {
                        ""
                    } else {
                        "Следующие обои"
                    },
                    Quiet,
                );
            }
            d.text(
                r(ax - 218, by, 201, 38),
                status,
                SMALL,
                if on { p.success } else { p.dim },
                RIGHT,
            );
            self.button(
                d,
                r(ax, by, 136, 38),
                Arm(target),
                Some(if on { Icon::Stop } else { Icon::Play }),
                caption,
                if on { Active } else { Primary },
            );
        }
        self.media.load_next();
        if self.tab.is_none() {
            self.popup = None;
        }
    }
    fn sidebar(&mut self, d: &Canvas, w: i32, h: i32) {
        let p = d.p;
        let compact = w <= 192 || h < 660;
        let x = if compact { 8 } else { 16 };
        let width = w - 2 * x;
        let top = if compact { 73 } else { 102 };
        let rh = if compact { 41 } else { 48 };
        d.logo(x + 3, (top - 42) / 2 - 2);
        d.text(
            r(x + 54, top / 2 - 24, w - x - 55, 26),
            "QuietFrame",
            if w < 180 { NAME } else { BRAND },
            p.text,
            LEFT,
        );
        d.text(
            r(x + 55, top / 2 + 1, w - x - 56, 20),
            env!("CARGO_PKG_VERSION"),
            TINY,
            p.dim,
            LEFT,
        );
        for (k, profile, icon, title) in [
            (0, Target::Desktop, Icon::Monitor, "Рабочий стол"),
            (1, Target::Lock, Icon::Lock, "Блокировка"),
        ] {
            self.button(
                d,
                r(x, top + k * (rh + 4), width, rh),
                Select(profile),
                Some(icon),
                title,
                state(self.profiles.target == profile),
            );
        }
        let divider = top + 2 * rh + if compact { 15 } else { 30 };
        d.box_(r(x, divider, width, 1), 0, p.raised);
        d.text(
            r(x + 13, divider + 8, width - 50, 32),
            "Фотографии",
            SMALL,
            p.dim,
            LEFT,
        );
        self.button(
            d,
            r(w - x - 36, divider + 6, 35, 35),
            Refresh,
            Some(Icon::Sync),
            "",
            Plain,
        );
        let mut y = divider + 45;
        let step = if compact { 36 } else { 43 };
        let all = self.all();
        let count = self.profiles.cfg.folders.len();
        for (idx, act, label, symbol) in [
            (all, Home, "Моя подборка", Icon::Movie),
            (count, Folder(count), "Отдельные фото", Icon::Photo),
        ] {
            let selected = self.gallery.folder == Some(idx);
            let b = r(x, y, width, step - 2);
            self.button(
                d,
                b,
                act,
                Some(symbol),
                if compact && idx == count {
                    "Отдельные"
                } else {
                    label
                },
                state(selected),
            );
            if !compact {
                d.text(
                    r(b.right - 48, b.top, 36, b.h()),
                    &self.gallery.albums[idx].files.len().to_string(),
                    SMALL,
                    p.dim,
                    RIGHT,
                );
            }
            y += step;
        }
        let low = h - if compact { 95 } else { 120 };
        let slots = ((low - y) / step).max(1) as usize;
        let paging = count > slots;
        let visible = if paging {
            slots.saturating_sub(1).max(1)
        } else {
            slots
        };
        self.nav = self.nav.min(count.saturating_sub(visible));
        for i in self.nav..(self.nav + visible).min(count) {
            let q = r(x, y, width, step - 2);
            let act = Folder(i);
            let selected = self.gallery.folder == Some(i);
            self.button(d, q, act, None, "", state(selected));
            let c = if selected { p.accent } else { p.dim };
            d.icon(x + 13, y + (q.h() - 20) / 2, Icon::Folder, c);
            d.text(
                r(x + 41, y, width - 82, q.h()),
                &name(&self.profiles.cfg.folders[i]),
                BODY,
                c,
                LEFT,
            );
            d.text(
                r(q.right - 44, y, 32, q.h()),
                &self.gallery.albums[i].files.len().to_string(),
                TINY,
                c,
                RIGHT,
            );
            y += step;
        }
        if paging {
            self.button(d, r(x, y, 34, 30), Nav(-1), Some(Icon::Up), "", Quiet);
            self.button(
                d,
                r(w - x - 34, y, 34, 30),
                Nav(1),
                Some(Icon::Down),
                "",
                Quiet,
            );
            d.text(
                r(x + 35, y, width - 70, 30),
                &format!("{} / {}", self.nav + 1, count),
                TINY,
                p.dim,
                CENTER,
            );
        }
        if !self.missing.is_empty() {
            self.button(
                d,
                r(x, low, width, 39),
                Drawer(Tab::Missing),
                None,
                &format!("Недоступно • {}", self.missing.len()),
                Warn,
            );
        } else {
            self.button(
                d,
                r(x, low, width, 39),
                Personalize,
                Some(Icon::Windows),
                "Фон Windows",
                Plain,
            );
        }
        self.button(
            d,
            r(x, h - 51, width, 42),
            Drawer(Tab::Colors),
            Some(Icon::Paint),
            "Оформление",
            Plain,
        );
        if !compact {
            d.dot(w - 48, h - 38, 16, p.primary);
        }
    }

    fn album(&mut self, d: &Canvas, q: R) {
        self.panel(d, q, 28);
        let p = d.p;
        let list = self.look.list;
        let tiny = q.w() < 363;
        let space = if tiny { 10 } else { 16 };
        let body = q.pad(space);
        let seg = if tiny { 47 } else { 96 };
        self.button(
            d,
            r(body.left, body.top, seg, 39),
            Layout(false),
            Some(Icon::Grid),
            if tiny { "" } else { "Сетка" },
            segment(!list),
        );
        self.button(
            d,
            r(body.left + seg + 3, body.top, seg, 39),
            Layout(true),
            Some(Icon::List),
            if tiny { "" } else { "Список" },
            segment(list),
        );
        let total = self.gallery.files().len();
        let included = self.gallery.albums[self.gallery.folder.unwrap()].included;
        self.button(
            d,
            r(body.right - 115, body.top, 115, 39),
            All,
            None,
            if included == total {
                "Снять все"
            } else {
                "Выбрать все"
            },
            Plain,
        );
        let top = body.top + 52;
        let height = body.bottom - top;
        let cols = if list {
            1
        } else if q.w() < 315 {
            2
        } else {
            3
        };
        let rows = if list {
            (height / 64).clamp(1, 14)
        } else {
            (height / 149).clamp(2, 5)
        };
        let resized = self.cols != cols as usize || self.rows != (rows * cols) as usize;
        self.cols = cols as usize;
        self.rows = (rows * cols) as usize;
        if resized {
            self.gallery.reveal(self.rows);
        }
        let last = total.div_ceil(self.cols).saturating_sub(rows as usize);
        let mut start = self
            .gallery
            .offset
            .min(total.saturating_sub(1))
            .div_ceil(self.cols)
            .min(last);
        if self.gallery.offset == self.gallery.selected {
            start = self.gallery.selected / self.cols;
            start = start.min(last);
        }
        self.gallery.offset = start * self.cols;
        let gap = if list { 5 } else { 8 };
        let cw = (body.w() - (cols - 1) * gap) / cols;
        let ch = (height - (rows - 1) * gap) / rows;
        for n in 0..self.rows {
            let j = self.gallery.offset + n;
            let Some(&i) = self.gallery.files().get(j) else {
                break;
            };
            let photo = &self.photos[i];
            let selected = j == self.gallery.selected;
            let on = !self.profiles.cfg.exclude.contains(&photo.path);
            let q = r(
                body.left + n as i32 % cols * (cw + gap),
                top + n as i32 / cols * (ch + gap),
                cw,
                ch,
            );
            let mark = if selected {
                p.primary
            } else if self.hover == Some(Row(j)) {
                p.line
            } else {
                p.raised
            };
            self.buttons.push((q, Row(j)));
            let rad = if tiny { 15 } else { 20 };
            let thumb = if list {
                d.box_(
                    q,
                    rad,
                    if selected {
                        p.select
                    } else if self.hover == Some(Row(j)) {
                        p.hover
                    } else {
                        p.raised
                    },
                );
                let side = (q.h() - 12).min(56);
                let tx = q.left + side + 19;
                let h = q.top + ch / 2;
                d.text(
                    r(tx, h - 21, q.right - tx - 40, 21),
                    &name(&photo.path),
                    STRONG,
                    p.text,
                    LEFT,
                );
                let from = photo.path.parent().map(name).unwrap_or_default();
                d.text(
                    r(tx, h + 2, q.right - tx - 40, 18),
                    &format!("{:.1} МБ  ·  {from}", photo.size as f64 / 1048576.),
                    TINY,
                    p.dim,
                    LEFT,
                );
                r(q.left + 6, h - side / 2, side, side)
            } else {
                if selected || self.hover == Some(Row(j)) {
                    d.box_(q, rad, mark);
                    d.box_(q.pad(3), rad - 3, p.layer);
                }
                q.pad(if selected { 5 } else { 1 })
            };
            d.box_(thumb, rad - 4, p.stage);
            match self.media.get(Key(photo.path.clone(), Kind::Mini)) {
                Ok(img) => d.image(thumb, &img, rad - 4),
                Err(msg) => d.text(
                    thumb,
                    if msg.starts_with('З') {
                        "…"
                    } else {
                        "Ошибка"
                    },
                    TINY,
                    p.dim,
                    CENTER,
                ),
            }
            let cy = if list {
                q.top + q.h() / 2 - 11
            } else {
                q.top + 10
            };
            let cx = q.right - 33;
            if on {
                d.dot(cx, cy, 22, p.primary);
                d.icon(cx + 1, cy + 1, Icon::Check, p.on_primary);
            } else {
                d.shade(r(cx, cy, 22, 22), 11, 90);
                d.outline(r(cx + 1, cy + 1, 20, 20), 10, 0xffffff);
            }
            self.buttons.push((r(cx - 6, cy - 6, 34, 34), Toggle(j)));
        }
        if last > 0 {
            let size = (height * rows / total.div_ceil(self.cols) as i32).max(24);
            let span = (height - size).max(1);
            let y = top + (span as f64 * start as f64 / last as f64).round() as i32;
            d.box_(r(q.right - 7, top, 4, height), 2, p.raised);
            d.box_(r(q.right - 7, y, 4, size), 2, p.line);
            self.buttons
                .push((r(q.right - 10, y, 10, size), Thumb(y, span)));
        }
    }
    fn stage(&mut self, d: &Canvas, q: R) {
        let Some(i) = self.gallery.current() else {
            return;
        };
        let p = d.p;
        let small = q.w() < 510 || q.h() < 500;
        let deck_h = if small { 87 } else { 118 };
        let hero = r(q.left, q.top, q.w(), q.h() - deck_h - 14);
        let deck = r(q.left, q.bottom - deck_h, q.w(), deck_h);
        d.box_(hero, 26, p.stage);
        let size = self.frame(d, hero, i);
        let n = self.gallery.files().len();
        let selected = self.gallery.selected;
        let badge = r(q.left + 15, q.top + 16, if n >= 100 { 130 } else { 92 }, 37);
        d.shade(badge, 19, 154);
        d.icon(badge.left + 12, badge.top + 8, Icon::Movie, 0xffffff);
        d.text(
            r(badge.left + 35, badge.top, badge.w() - 43, 37),
            &format!("{} / {}", selected + 1, n),
            SMALL,
            0xffffff,
            CENTER,
        );
        let zoomed = self.gallery.expanded;
        self.button(
            d,
            r(q.right - 56, q.top + 15, 39, 39),
            Zoom,
            Some(if zoomed { Icon::Close } else { Icon::Zoom }),
            "",
            Glass,
        );
        if zoomed {
            self.button(
                d,
                r(q.right - 173, q.top + 15, 108, 39),
                Drawer(Tab::Display),
                Some(Icon::Movie),
                "Показ",
                Primary,
            );
        }
        let photo = &self.photos[i];
        let on = !self.profiles.cfg.exclude.contains(&photo.path);
        let base = hero.bottom - 86;
        // Give white metadata a readable backdrop over very light photos.
        for k in 0..16 {
            d.shade(
                r(
                    hero.left,
                    base - 28 + k * 4,
                    hero.w(),
                    hero.bottom - (base - 28 + k * 4),
                ),
                26,
                22,
            );
        }
        let tw = if small { 42 } else { 148 };
        let line = r(hero.left + 21, base + 5, hero.w() - tw - 62, 29);
        d.text(
            line,
            &name(&photo.path),
            if small { NAME } else { BRAND },
            0xffffff,
            LEFT,
        );
        let info = if let Some((width, height)) = size {
            format!(
                "{}    ·    {width} × {height}",
                photo.path.parent().map(name).unwrap_or_default()
            )
        } else if self.preview.loading {
            "Загрузка…".into()
        } else {
            "Не удалось открыть фото".into()
        };
        d.text(
            r(line.left, base + 36, line.w(), 23),
            &info,
            SMALL,
            0xeeeeee,
            LEFT,
        );
        self.button(
            d,
            r(hero.right - tw - 16, base + 13, tw, 40),
            Toggle(selected),
            Some(if on { Icon::Check } else { Icon::Plus }),
            if small {
                ""
            } else if on {
                "В показе"
            } else {
                "Добавить"
            },
            Glass,
        );
        self.panel(d, deck, 26);
        let a = deck.pad(if small { 11 } else { 21 });
        let parts = n.min((a.w() / 12) as usize).max(1);
        for k in 0..parts {
            let left = a.left + a.w() * k as i32 / parts as i32;
            let right = a.left + a.w() * (k + 1) as i32 / parts as i32;
            let current = k == selected * parts / n;
            let rect = r(left, a.top, right - left - 4, if current { 7 } else { 5 });
            let off = parts == n
                && self
                    .profiles
                    .cfg
                    .exclude
                    .contains(&self.photos[self.gallery.files()[k]].path);
            if off && !current {
                d.outline(rect, 3, p.raised)
            } else {
                d.box_(rect, 4, if current { p.primary } else { p.hover });
            }
            self.buttons.push((rect.pad(-3), Row(k * n / parts)));
        }
        let cy = (a.top + 11 + a.bottom) / 2 + 3;
        let slim = deck.w() < 395;
        let tw = if slim { 76 } else { 108 };
        let b = r(a.left, cy - 20, tw, 41);
        self.timer_rect = b;
        let interval = time(self.profiles.cfg.interval(self.supply));
        self.button(
            d,
            b,
            Drawer(Tab::Power),
            (!slim).then_some(Icon::Clock),
            if slim { &interval } else { "" },
            Active,
        );
        if !slim {
            d.box_(
                b,
                21,
                if self.hover == Some(Drawer(Tab::Power)) {
                    p.hover
                } else {
                    p.select
                },
            );
            d.icon(b.left + 10, cy - 10, Icon::Clock, p.accent);
            d.text(
                r(b.left + 33, b.top, 52, b.h()),
                &interval,
                STRONG,
                p.accent,
                CENTER,
            );
            d.icon(
                b.right - 24,
                cy - 10,
                if self.tab == Some(Tab::Power) {
                    Icon::Down
                } else {
                    Icon::Up
                },
                p.accent,
            );
        }
        let side = if small { 36 } else { 48 };
        let play = if small { 56 } else { 84 };
        let mid = ((deck.left + deck.right) / 2).max(b.right + side + play / 2 + 9);
        self.button(
            d,
            r(mid - play / 2 - 6 - side, cy - side / 2, side, side),
            Move(-1),
            Some(Icon::Left),
            "",
            Quiet,
        );
        self.button(
            d,
            r(mid - play / 2, cy - side / 2 - 5, play, side + 10),
            Play,
            Some(if self.preview.playing {
                Icon::Pause
            } else {
                Icon::Play
            }),
            "",
            Primary,
        );
        self.button(
            d,
            r(mid + play / 2 + 6, cy - side / 2, side, side),
            Move(1),
            Some(Icon::Right),
            "",
            Quiet,
        );
        let loose = self.gallery.albums[self.profiles.cfg.folders.len()]
            .files
            .binary_search(&i)
            .is_ok();
        self.button(
            d,
            r(a.right - 38, cy - 19, 38, 38),
            RemovePhoto,
            Some(if loose {
                Icon::Trash
            } else if on {
                Icon::Close
            } else {
                Icon::Plus
            }),
            "",
            Plain,
        );
    }
}
impl App {
    pub(super) fn overlay(&mut self, d: &Canvas, tab: Tab, w: i32, h: i32) {
        let p = d.p;
        let full = r(0, 0, w, h);
        d.shade(full, 0, if tab == Tab::Power { 44 } else { 92 });
        self.buttons.clear();
        self.buttons.push((full, Close));
        let (width, height, title) = match tab {
            Tab::Colors => (463, 474, "Цвет и тема"),
            Tab::Power if self.profiles.target == Target::Desktop => (416, 411, "Таймер и питание"),
            Tab::Power => (416, 363, "Интервал смены фото"),
            Tab::Log => ((w - 100).min(890), (h - 70).min(525), "Журнал"),
            Tab::Display => (559, 478, "Показ"),
            Tab::Missing => (575, 390, "Недоступные фото"),
        };
        let (x, y) = match tab {
            Tab::Power if self.gallery.current().is_some() => (
                (self.timer_rect.left).min(w - width - 16),
                (self.timer_rect.top - height - 10).max(9),
            ),
            Tab::Colors if w > 1160 => (w - width - 30, (h - height) / 2),
            _ => ((w - width) / 2, (h - height) / 2),
        };
        let slide = if let Some(t) = self.popup {
            let dt = t.elapsed().as_secs_f32();
            if dt > 0.24 {
                self.popup = None;
                0
            } else {
                (17. * (-18. * dt).exp() * (dt * 20.).cos()).round() as i32
            }
        } else {
            0
        };
        let panel = r(x, y + slide, width, height);
        d.shade(panel.pad(-4), 32, 36);
        d.panel(panel, 28, p.layer, p.line);
        self.buttons.push((panel, Nop));
        let q = panel.pad(20);
        let x = q.left;
        let y = q.top;
        let width = q.w();
        d.text(r(x + 2, y, width - 41, 32), title, BRAND, p.text, LEFT);
        self.button(
            d,
            r(q.right - 34, y - 2, 36, 36),
            Close,
            Some(Icon::Close),
            "",
            Plain,
        );
        match tab {
            Tab::Power => {
                let (s, value) = self.edit.clone().unwrap_or((
                    self.supply,
                    self.profiles.cfg.interval(self.supply).to_string(),
                ));
                for (j, supply, label) in
                    [(0, Supply::Mains, "Сеть"), (1, Supply::Battery, "Батарея")]
                {
                    let t = format!("{label}   ·   {}", time(self.profiles.cfg.interval(supply)));
                    self.button(
                        d,
                        r(x + j * 190, y + 44, 186, 38),
                        EditInterval(supply),
                        None,
                        &t,
                        state(s == supply),
                    );
                }
                let n = value.parse::<u64>().unwrap_or_default();
                for (i, &v) in PRESETS.iter().enumerate() {
                    let i = i as i32;
                    self.button(
                        d,
                        r(x + i % 5 * 76, y + 95 + i / 5 * 47, 71, 42),
                        SetInterval(s, v),
                        None,
                        &time(v),
                        segment(n == v),
                    );
                }
                d.text(r(x, y + 193, width, 25), "Своё время", STRONG, p.text, LEFT);
                d.text(
                    r(x, y + 193, width, 25),
                    "5–3600 секунд",
                    SMALL,
                    if (5..=3600).contains(&n) {
                        p.dim
                    } else {
                        p.danger
                    },
                    RIGHT,
                );
                let row = y + 225;
                d.box_(r(x, row, 242, 44), 22, p.raised);
                self.button(d, r(x + 2, row + 2, 40, 40), Adjust(-1), None, "−", Plain);
                self.button(
                    d,
                    r(x + 200, row + 2, 40, 40),
                    Adjust(1),
                    Some(Icon::Plus),
                    "",
                    Plain,
                );
                self.button(
                    d,
                    r(x + 45, row + 2, 152, 40),
                    Number,
                    None,
                    &if self.typing {
                        format!("{value}│")
                    } else {
                        value
                    },
                    Plain,
                );
                self.button(
                    d,
                    r(x + 250, row, 126, 44),
                    SaveTime,
                    None,
                    "Применить",
                    Primary,
                );
                let eco = self.profiles.cfg.save_power;
                self.button(
                    d,
                    r(x, y + 283, width, 40),
                    Economy,
                    Some(Icon::Power),
                    if eco {
                        "Пауза при заряде ≤ 15%    ·    Вкл"
                    } else {
                        "Пауза при заряде ≤ 15%    ·    Выкл"
                    },
                    state(eco),
                );
                if self.profiles.target == Target::Desktop {
                    let pause = self.profiles.pause_fullscreen;
                    self.button(
                        d,
                        r(x, y + 331, width, 40),
                        PauseFullscreen,
                        Some(Icon::Zoom),
                        if pause {
                            "Пауза в полноэкранном режиме   ·   Вкл"
                        } else {
                            "Пауза в полноэкранном режиме   ·   Выкл"
                        },
                        state(pause),
                    );
                }
            }
            Tab::Display => {
                d.text(
                    r(x, y + 42, width, 26),
                    "Переход на рабочем столе и в предпросмотре",
                    STRONG,
                    p.text,
                    LEFT,
                );
                for (i, label) in ["Размытие", "Плавно", "Сразу"].iter().enumerate()
                {
                    self.button(
                        d,
                        r(x + i as i32 * 175, y + 75, 169, 40),
                        Effect(i as u8),
                        None,
                        label,
                        segment(self.look.effect == i as u8),
                    );
                }
                d.text(
                    r(x, y + 121, width, 24),
                    if self.motion() {
                        "На экране блокировки переходом управляет Windows."
                    } else {
                        "Анимации отключены в оформлении или параметрах Windows."
                    },
                    SMALL,
                    p.dim,
                    LEFT,
                );
                d.text(
                    r(x, y + 157, width, 24),
                    "Размещение на экране",
                    STRONG,
                    p.text,
                    LEFT,
                );
                for (i, label) in MODES.iter().enumerate() {
                    self.button(
                        d,
                        r(x + i as i32 * 131, y + 189, 125, 39),
                        Mode(i),
                        None,
                        label,
                        segment(self.profiles.cfg.mode == i),
                    );
                }
                for (i, a, text) in [
                    (
                        0,
                        Dark,
                        format!("Затемнение    ·    {}%", self.profiles.cfg.dark),
                    ),
                    (
                        1,
                        Blur,
                        format!("Размытие фона    ·    {}", self.profiles.cfg.blur),
                    ),
                ] {
                    self.button(d, r(x + i * 263, y + 240, 256, 39), a, None, &text, Quiet);
                }
                for (i, a, active, label) in [
                    (0, Shuffle, self.profiles.cfg.random, "Случайный порядок"),
                    (
                        1,
                        Recursive,
                        self.profiles.cfg.recursive,
                        "Включать подпапки",
                    ),
                ] {
                    self.button(
                        d,
                        r(x + i * 263, y + 291, 256, 39),
                        a,
                        Some(if active { Icon::Check } else { Icon::Plus }),
                        label,
                        state(active),
                    );
                }
                d.text(
                    r(x, y + 342, width, 28),
                    "Изменения сохраняются сразу. Время меняется под снимком.",
                    SMALL,
                    p.dim,
                    LEFT,
                );
                self.button(
                    d,
                    r(x, y + 393, 162, 45),
                    Personalize,
                    Some(Icon::Windows),
                    "Фон Windows",
                    Plain,
                );
                if self.gallery.files().len() > 1 {
                    self.button(
                        d,
                        r(q.right - 274, y + 393, 155, 45),
                        Try,
                        Some(Icon::Play),
                        "Попробовать",
                        Active,
                    );
                }
                self.button(
                    d,
                    r(q.right - 110, y + 393, 110, 45),
                    Close,
                    None,
                    "Готово",
                    Primary,
                );
            }
            Tab::Colors => {
                d.text(r(x, y + 41, width, 24), "Тема", STRONG, p.text, LEFT);
                for (i, label) in ["Системная", "Тёмная", "Бежевая", "AMOLED"]
                    .iter()
                    .enumerate()
                {
                    self.button(
                        d,
                        r(x + i as i32 * 107, y + 71, 102, 38),
                        SetTheme(i as u8),
                        None,
                        label,
                        segment(self.draft.theme == i as u8),
                    );
                }
                d.box_(r(x, y + 124, width, 150), 23, p.raised);
                d.text(
                    r(x + 20, y + 136, width - 40, 24),
                    "Выбрать цвет",
                    STRONG,
                    p.text,
                    LEFT,
                );
                let track = r(x + 20, y + 177, width - 40, 26);
                let tone = theme::tone;
                for k in 0..track.w() {
                    let hue = (k * 360 / track.w()) as u16;
                    d.box_(
                        r(track.left + k, track.top, 2, track.h()),
                        0,
                        tone(hue, 86, 64),
                    );
                }
                for (dx, hue) in [(-10, 0), (track.w() - 11, 360)] {
                    d.box_(r(track.left + dx, track.top, 22, 26), 12, tone(hue, 86, 64));
                }
                let marker = track.left + track.w() * self.draft.hue as i32 / 360;
                d.box_(r(marker - 6, track.top - 7, 12, 40), 6, p.layer);
                d.box_(r(marker - 3, track.top - 5, 6, 36), 3, p.primary);
                self.buttons
                    .push((track.pad(-9), Spectrum(track.left, track.w())));
                for (j, hue) in [9, 43, 147, 206, 260, 327].into_iter().enumerate() {
                    let xx = x + 31 + j as i32 * 65;
                    let yy = y + 220;
                    let swatch = r(xx, yy, 37, 37);
                    if self.draft.hue == hue || self.hover == Some(Hue(hue)) {
                        d.outline(swatch.pad(-4), 22, p.text);
                    }
                    d.dot(xx, yy, 37, tone(hue, 78, 76));
                    if self.draft.hue == hue {
                        d.icon(xx + 9, yy + 9, Icon::Check, 0x271c18);
                    }
                    self.buttons.push((swatch.pad(-6), Hue(hue)));
                }
                d.text(
                    r(x, y + 285, width, 23),
                    "Оттенки палитры",
                    STRONG,
                    p.text,
                    LEFT,
                );
                d.text(
                    r(x, y + 285, width, 23),
                    &format!("#{:06X}", p.primary),
                    SMALL,
                    p.dim,
                    RIGHT,
                );
                for (i, color) in [p.bg, p.raised, p.select, p.line, p.primary, p.warm]
                    .into_iter()
                    .enumerate()
                {
                    d.box_(r(x + i as i32 * 71, y + 317, 68, 31), 10, color);
                }
                self.button(
                    d,
                    r(x, y + 358, width, 34),
                    Reduce,
                    Some(if self.draft.reduce {
                        Icon::Check
                    } else {
                        Icon::Plus
                    }),
                    "Уменьшить движение",
                    state(self.draft.reduce),
                );
                self.button(
                    d,
                    r(q.right - 264, q.bottom - 38, 115, 40),
                    Close,
                    None,
                    "Отмена",
                    Quiet,
                );
                self.button(
                    d,
                    r(q.right - 141, q.bottom - 38, 141, 40),
                    ApplyLook,
                    None,
                    "Применить",
                    Primary,
                );
            }
            Tab::Log => {
                d.text(
                    r(x + 112, y + 1, width - 162, 30),
                    if width >= 740 {
                        "Тест проверит обои в 12 точках. Снимки экрана не сохраняются."
                    } else {
                        "Тест проверит цвет обоев в 12 точках."
                    },
                    SMALL,
                    p.dim,
                    RIGHT,
                );
                for (i, line) in self
                    .journal
                    .lines()
                    .rev()
                    .take(((q.h() - 95) / 24) as usize)
                    .enumerate()
                {
                    d.text(
                        r(x, y + 44 + i as i32 * 24, width, 24),
                        line,
                        SMALL,
                        if i == 0 { p.text } else { p.dim },
                        LEFT,
                    );
                }
                let row = q.bottom - 40;
                let compact = width < 665;
                let copy_w = if compact { 145 } else { 194 };
                let open_w = if compact { 99 } else { 150 };
                self.button(
                    d,
                    r(x, row, if compact { 98 } else { 118 }, 40),
                    Clear,
                    None,
                    "Очистить",
                    Warn,
                );
                self.button(
                    d,
                    r(
                        q.right - copy_w - open_w - 16 - if compact { 112 } else { 182 },
                        row,
                        if compact { 112 } else { 182 },
                        40,
                    ),
                    Probe,
                    (!compact).then_some(Icon::Monitor),
                    if compact {
                        "Тест обоев"
                    } else {
                        "Тест переходов"
                    },
                    Quiet,
                );
                self.button(
                    d,
                    r(q.right - copy_w - open_w - 8, row, open_w, 40),
                    Journal,
                    (!compact).then_some(Icon::Journal),
                    if compact {
                        "Открыть"
                    } else {
                        "Открыть лог"
                    },
                    Quiet,
                );
                self.button(
                    d,
                    r(q.right - copy_w, row, copy_w, 40),
                    CopyJournal,
                    Some(if self.copied {
                        Icon::Check
                    } else {
                        Icon::Duplicate
                    }),
                    if self.copied {
                        "Скопировано"
                    } else if compact {
                        "Копировать"
                    } else {
                        "Копировать файл"
                    },
                    Primary,
                );
            }
            Tab::Missing => {
                d.text(
                    r(x, y + 39, width, 25),
                    "Снимки пропускаются. Укажите новое расположение или уберите запись.",
                    SMALL,
                    p.dim,
                    LEFT,
                );
                let pages = self.missing.len().div_ceil(4).max(1);
                self.missing_page = self.missing_page.min(pages - 1);
                for j in 0..4 {
                    let Some(&i) = self.missing.get(self.missing_page * 4 + j) else {
                        break;
                    };
                    let path = &self.profiles.cfg.files[i];
                    let top = y + 75 + j as i32 * 56;
                    d.text(
                        r(x, top, width - 202, 24),
                        &name(path),
                        STRONG,
                        p.text,
                        LEFT,
                    );
                    d.text(
                        r(x, top + 25, width - 202, 21),
                        &path.to_string_lossy(),
                        SMALL,
                        p.dim,
                        LEFT,
                    );
                    self.button(
                        d,
                        r(q.right - 184, top + 4, 134, 38),
                        MissingFile(i),
                        None,
                        "Указать путь",
                        Active,
                    );
                    self.button(
                        d,
                        r(q.right - 42, top + 4, 40, 38),
                        Forget(i),
                        Some(Icon::Trash),
                        "",
                        Warn,
                    );
                }
                self.button(
                    d,
                    r(x, q.bottom - 41, 41, 41),
                    MissingPage(-1),
                    Some(Icon::Left),
                    "",
                    Quiet,
                );
                d.text(
                    r(x + 48, q.bottom - 41, 80, 41),
                    &format!("{} / {}", self.missing_page + 1, pages),
                    SMALL,
                    p.dim,
                    CENTER,
                );
                self.button(
                    d,
                    r(x + 136, q.bottom - 41, 41, 41),
                    MissingPage(1),
                    Some(Icon::Right),
                    "",
                    Quiet,
                );
                self.button(
                    d,
                    r(q.right - 115, q.bottom - 41, 115, 41),
                    Close,
                    None,
                    "Готово",
                    Primary,
                );
            }
        }
    }
}
