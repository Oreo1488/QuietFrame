use super::{
    job,
    layer::{surface, Effect, Images},
};
use gtk::{
    gdk::prelude::GdkContextExt,
    gdk_pixbuf::{Colorspace, Pixbuf},
    glib,
    prelude::*,
    DrawingArea,
};
use quietframe::{local, render, Settings};
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Sender},
        Arc, Mutex,
    },
    time::Instant,
};

type Thumb = (u64, PathBuf, glib::SendWeakRef<DrawingArea>);
pub struct Loader {
    tx: Sender<Option<Thumb>>,
    generation: Arc<AtomicU64>,
    preview: Rc<RefCell<Images>>,
    serial: Arc<Mutex<()>>,
}
fn rounded(cr: &gtk::cairo::Context, w: f64, h: f64, r: f64) {
    let q = std::f64::consts::FRAC_PI_2;
    let r = r.min(w / 2.).min(h / 2.);
    for (i, (x, y)) in [(w - r, h - r), (r, h - r), (r, r), (w - r, r)]
        .into_iter()
        .enumerate()
    {
        cr.arc(x, y, r, i as f64 * q, (i + 1) as f64 * q);
    }
    cr.close_path();
    cr.clip();
}
impl Loader {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<Option<Thumb>>();
        let generation = Arc::new(AtomicU64::new(0));
        let active = generation.clone();
        std::thread::spawn(move || {
            // One worker, at most two pages of thumbnails. Never cache originals.
            let mut cache = VecDeque::<(PathBuf, image::RgbImage)>::new();
            let cfg = Settings {
                mode: 1,
                ..Default::default()
            };
            while let Ok(req) = rx.recv() {
                let Some((id, path, area)) = req else {
                    cache.clear();
                    continue;
                };
                if active.load(Ordering::Relaxed) != id {
                    continue;
                }
                let rgb = if let Some(pos) = cache.iter().position(|(p, _)| *p == path) {
                    cache.remove(pos).unwrap().1
                } else {
                    if !local(&path) {
                        continue;
                    }
                    let Ok(img) = render(&path, 156, 198, &cfg) else {
                        continue;
                    };
                    img
                };
                cache.push_front((path, rgb.clone()));
                cache.truncate(super::PAGE * 2);
                if active.load(Ordering::Relaxed) != id {
                    continue;
                }
                glib::idle_add_once(move || {
                    let Some(widget) = area.upgrade() else { return };
                    let pb = Pixbuf::from_mut_slice(
                        rgb.into_raw(),
                        Colorspace::Rgb,
                        false,
                        8,
                        156,
                        198,
                        468,
                    );
                    widget.connect_draw(move |a, cr| {
                        let (w, h) = (a.allocated_width() as f64, a.allocated_height() as f64);
                        let scale = (w / 156.).max(h / 198.);
                        let _ = cr.save();
                        rounded(cr, w, h, 15.);
                        cr.translate((w - 156. * scale) / 2., (h - 198. * scale) / 2.);
                        cr.scale(scale, scale);
                        cr.set_source_pixbuf(&pb, 0., 0.);
                        let _ = cr.paint();
                        let _ = cr.restore();
                        glib::Propagation::Proceed
                    });
                    widget.queue_draw();
                });
            }
        });
        Self {
            tx,
            generation,
            preview: Rc::default(),
            serial: Arc::default(),
        }
    }
    pub fn cancel(&self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
    }
    pub fn reset(&self) {
        self.cancel();
        let _ = self.tx.send(None);
        self.preview.replace(Images::default());
    }
    pub fn thumb(&self, path: PathBuf) -> DrawingArea {
        let area = DrawingArea::new();
        area.set_size_request(68, 114);
        let _ = self.tx.send(Some((
            self.generation.load(Ordering::Relaxed),
            path,
            area.downgrade().into(),
        )));
        area
    }
    pub fn preview(
        &self,
        path: PathBuf,
        cfg: &Settings,
        aspect: f64,
        effect: Effect,
    ) -> DrawingArea {
        let area = DrawingArea::new();
        let (width, height) = (1100, (1100. / aspect.clamp(0.5, 4.0)) as u32);
        let state = self.preview.clone();
        area.connect_draw(move |a, cr| {
            let (aw, ah) = (a.allocated_width() as f64, a.allocated_height() as f64);
            let scale = (aw / width as f64).min(ah / height as f64);
            let (w, h) = (width as f64 * scale, height as f64 * scale);
            let _ = cr.save();
            cr.translate((aw - w) * 0.5, (ah - h) * 0.5);
            rounded(cr, w, h, 22.);
            state.borrow().paint(cr, w, h);
            let _ = cr.restore();
            glib::Propagation::Proceed
        });
        let settings = Settings {
            mode: cfg.mode,
            dark: cfg.dark,
            blur: cfg.blur,
            ..Default::default()
        };
        let generation = self.generation.clone();
        let active = generation.clone();
        let id = active.load(Ordering::Relaxed);
        let serial = self.serial.clone();
        let weak = area.downgrade();
        let state = self.preview.clone();
        job(
            move || {
                let _guard = serial.lock().ok()?;
                if active.load(Ordering::Relaxed) != id || !local(&path) {
                    return None;
                }
                let rgb = render(&path, width, height, &settings).ok()?;
                let mut data = image::DynamicImage::ImageRgb8(rgb).into_rgba8().into_raw();
                for px in data.chunks_exact_mut(4) {
                    px.swap(0, 2)
                }
                Some(data)
            },
            move |result| {
                let Some(area) = weak.upgrade() else { return };
                if generation.load(Ordering::Relaxed) != id {
                    return;
                }
                let Some(img) = result.and_then(|v| surface(v, width as i32, height as i32).ok())
                else {
                    state.replace(Images::default());
                    area.set_tooltip_text(Some("Не удалось открыть фото"));
                    area.connect_draw(|_, cr| {
                        cr.set_source_rgb(0.7, 0.48, 0.39);
                        cr.move_to(18., 40.);
                        cr.set_font_size(15.);
                        let _ = cr.show_text("Не удалось открыть фото");
                        glib::Propagation::Proceed
                    });
                    area.queue_draw();
                    return;
                };
                if state.borrow_mut().start(img, effect) {
                    let start = Instant::now();
                    area.add_tick_callback(move |a, _| {
                        if generation.load(Ordering::Relaxed) != id {
                            return glib::ControlFlow::Break;
                        }
                        let more = state.borrow_mut().tick(start);
                        a.queue_draw();
                        more.into()
                    });
                }
                area.queue_draw();
            },
        );
        area
    }
}
