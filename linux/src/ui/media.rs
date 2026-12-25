use gtk::{
    gdk::prelude::GdkContextExt,
    gdk_pixbuf::{Colorspace, Pixbuf},
    glib,
    prelude::*,
    DrawingArea,
};
use quietframe::{local, render, Settings};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Sender},
        Arc,
    },
};
pub struct Loader {
    tx: Sender<Request>,
    generation: Arc<AtomicU64>,
}
struct Request {
    id: u64,
    path: PathBuf,
    mode: usize,
    dark: u8,
    blur: u8,
    width: u32,
    height: u32,
    cover: bool,
    area: glib::SendWeakRef<DrawingArea>,
}
impl Loader {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<Request>();
        let generation = Arc::new(AtomicU64::new(0));
        let active = generation.clone();
        std::thread::spawn(move || {
            while let Ok(req) = rx.recv() {
                let Request {
                    id,
                    path,
                    mode,
                    dark,
                    blur,
                    width,
                    height,
                    cover,
                    area,
                } = req;
                if active.load(Ordering::Relaxed) != id || !local(&path) {
                    continue;
                }
                let cfg = Settings {
                    mode,
                    dark,
                    blur,
                    ..Default::default()
                };
                let img = render(&path, width, height, &cfg);
                if active.load(Ordering::Relaxed) != id {
                    continue;
                }
                glib::idle_add_once(move || {
                    let Some(widget) = area.upgrade() else {
                        return;
                    };
                    let Ok(rgb) = img else {
                        widget.set_tooltip_text(Some("Не удалось открыть фото"));
                        return;
                    };
                    let pb = Pixbuf::from_mut_slice(
                        rgb.into_raw(),
                        Colorspace::Rgb,
                        false,
                        8,
                        width as i32,
                        height as i32,
                        (width * 3) as i32,
                    );
                    widget.connect_draw(move |area, cr| {
                        let (w, h) = (
                            area.allocated_width() as f64,
                            area.allocated_height() as f64,
                        );
                        let (x, y) = (w / width as f64, h / height as f64);
                        let s = if cover { x.max(y) } else { x.min(y) };
                        let _ = cr.save();
                        cr.translate((w - width as f64 * s) / 2., (h - height as f64 * s) / 2.);
                        cr.scale(s, s);
                        cr.set_source_pixbuf(&pb, 0., 0.);
                        let _ = cr.paint();
                        let _ = cr.restore();
                        glib::Propagation::Proceed
                    });
                    widget.queue_draw();
                });
            }
        });
        Self { tx, generation }
    }
    pub fn cancel(&self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
    }
    pub fn image(&self, path: PathBuf, cfg: &Settings, cover: bool, aspect: f64) -> DrawingArea {
        let area = DrawingArea::new();
        area.style_context().add_class("frame");
        let (width, height) = if cover {
            (520, 224)
        } else {
            (960, (960. / aspect.clamp(0.5, 4.0)) as u32)
        };
        let _ = self.tx.send(Request {
            id: self.generation.load(Ordering::Relaxed),
            path,
            mode: if cover { 1 } else { cfg.mode },
            dark: if cover { 0 } else { cfg.dark },
            blur: cfg.blur,
            width,
            height,
            cover,
            area: area.downgrade().into(),
        });
        area
    }
}
