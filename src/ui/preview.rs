use super::*;
use media::{Bitmap, Key, Kind};
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Preview {
    current: Option<Rc<Bitmap>>,
    previous: Option<Rc<Bitmap>>,
    started: Option<Instant>,
    pub playing: bool,
    pub loading: bool,
}
impl Preview {
    pub fn animating(&self) -> bool {
        self.started.is_some()
    }
    pub fn stop(&mut self) {
        self.previous = None;
        self.started = None;
    }
    pub fn draw(
        &mut self,
        d: &Canvas,
        q: R,
        img: Result<Rc<Bitmap>, &str>,
        effect: u8,
    ) -> Option<(u32, u32)> {
        self.loading = false;
        match img {
            Ok(b) => {
                if self.current.as_ref().is_none_or(|old| !Rc::ptr_eq(old, &b)) {
                    self.previous = self.current.replace(b);
                    self.started = self.previous.as_ref().map(|_| Instant::now());
                }
            }
            Err("Загрузка…") => self.loading = true,
            Err(message) => {
                self.stop();
                self.current = None;
                d.text(q, message, BODY, d.p.dim, CENTER);
                return None;
            }
        }
        if effect == 2 {
            self.stop();
        }
        if let (Some(old), Some(new), Some(start)) = (&self.previous, &self.current, self.started) {
            let duration = if effect == 0 { 0.43 } else { 0.28 };
            let t = start.elapsed().as_secs_f32() / duration;
            if t < 1. {
                let t = t * t * (3. - 2. * t);
                // Bound the temporary buffer even on a 4K display. Bilinear enlargement
                // softens the centre of the dissolve, then the full bitmap takes over.
                let blur = if effect == 0 { 4. * t * (1. - t) } else { 0. };
                let w = (new.w.min(960) as f32 / (1. + 10. * blur * blur))
                    .round()
                    .max(1.) as i32;
                let h = (new.h * w / new.w).max(1);
                let mix = (t * 256.) as u16;
                let mut pixels = Vec::with_capacity((w * h * 4) as usize);
                for y in 0..h {
                    let y0 = (y * old.h / h) * old.w;
                    let y1 = (y * new.h / h) * new.w;
                    for x in 0..w {
                        let a = ((y0 + x * old.w / w) * 4) as usize;
                        let b = ((y1 + x * new.w / w) * 4) as usize;
                        for k in 0..3 {
                            pixels.push(
                                ((old.pixels[a + k] as u16 * (256 - mix)
                                    + new.pixels[b + k] as u16 * mix)
                                    >> 8) as u8,
                            );
                        }
                        pixels.push(255);
                    }
                }
                d.image(
                    q,
                    &Bitmap {
                        w,
                        h,
                        pixels,
                        original: new.original,
                    },
                    26,
                );
                return Some(new.original);
            }
            self.stop();
        }
        if let Some(current) = &self.current {
            d.image(q, current, 26);
            if !self.loading {
                return Some(current.original);
            }
        } else {
            d.text(q, "Загрузка…", BODY, d.p.dim, CENTER);
        }
        None
    }
}
impl App {
    pub(super) fn frame(&mut self, d: &Canvas, q: R, i: usize) -> Option<(u32, u32)> {
        let cfg = &self.profiles.cfg;
        let key = Key(
            self.photos[i].path.clone(),
            Kind::Screen {
                w: self.screen.0,
                h: self.screen.1,
                mode: cfg.mode,
                dark: cfg.dark,
                blur: cfg.blur,
            },
        );
        let effect = if self.motion() { self.look.effect } else { 2 };
        self.preview.draw(d, q, self.media.get(key), effect)
    }
    pub(super) fn advance(&mut self, delta: isize, skip: bool) {
        let n = self.gallery.files().len();
        for _ in 0..n {
            self.gallery.selected =
                (self.gallery.selected as isize + delta).rem_euclid(n as isize) as usize;
            let i = self.gallery.files()[self.gallery.selected];
            if !skip || !self.profiles.cfg.exclude.contains(&self.photos[i].path) {
                self.gallery.reveal(self.rows);
                return;
            }
        }
        self.preview.playing = false;
    }
    pub(super) fn reset_clock(&self, h: HWND) {
        unsafe {
            if self.preview.playing && IsWindowVisible(h) != 0 {
                SetTimer(
                    h,
                    2,
                    (self.profiles.cfg.interval(self.supply) * 1000) as u32,
                    None,
                );
            } else {
                KillTimer(h, 2);
            }
        }
    }
}
