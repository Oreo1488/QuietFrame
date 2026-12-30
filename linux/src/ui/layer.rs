//! Wayland background layer. Leave swaybg, the theme symlink, panels,
//! usable screen area and all input routing under the compositor's control.
use anyhow::{ensure, Context, Result};
use gtk::{cairo, gdk, glib, prelude::*};
use std::{
    cell::{OnceCell, RefCell},
    ffi::{c_char, c_int, c_void},
    rc::Rc,
    time::{Duration, Instant},
};

type Window = *mut gtk::ffi::GtkWindow;
type SetInt = unsafe extern "C" fn(Window, c_int);

struct Shell {
    supported: unsafe extern "C" fn() -> c_int,
    init: unsafe extern "C" fn(Window),
    namespace: unsafe extern "C" fn(Window, *const c_char),
    monitor: unsafe extern "C" fn(Window, *mut gdk::ffi::GdkMonitor),
    layer: SetInt,
    keyboard: SetInt,
    zone: SetInt,
    anchor: unsafe extern "C" fn(Window, c_int, c_int),
}

thread_local! {static SHELL: OnceCell<Shell> = const {OnceCell::new()};}

pub fn check() -> Result<()> {
    // Optional at runtime: a missing layer-shell library must not prevent
    // disabling/restoring the user's existing Hyprlock configuration.
    SHELL.with(|slot| unsafe {
        if slot.get().is_none() {
            let lib=libc::dlopen(c"libgtk-layer-shell.so.0".as_ptr(),libc::RTLD_NOW|libc::RTLD_LOCAL);
            ensure!(!lib.is_null(),"Установите пакет gtk-layer-shell для рабочего стола.");
            macro_rules! symbol {
                ($name:literal,$ty:ty)=>{{
                    let ptr=libc::dlsym(lib,$name.as_ptr());
                    ensure!(!ptr.is_null(),"Обновите gtk-layer-shell.");
                    std::mem::transmute::<*mut c_void,$ty>(ptr)
                }};
            }
            // Keep the library loaded as it registers permanent GTypes.
            let _=slot.set(Shell {
                supported:symbol!(c"gtk_layer_is_supported",unsafe extern "C" fn()->c_int),
                init:symbol!(c"gtk_layer_init_for_window",unsafe extern "C" fn(Window)),
                namespace:symbol!(c"gtk_layer_set_namespace",unsafe extern "C" fn(Window,*const c_char)),
                monitor:symbol!(c"gtk_layer_set_monitor",unsafe extern "C" fn(Window,*mut gdk::ffi::GdkMonitor)),
                layer:symbol!(c"gtk_layer_set_layer",SetInt),
                keyboard:symbol!(c"gtk_layer_set_keyboard_mode",SetInt),
                zone:symbol!(c"gtk_layer_set_exclusive_zone",SetInt),
                anchor:symbol!(c"gtk_layer_set_anchor",unsafe extern "C" fn(Window,c_int,c_int)),
            });
        }
        ensure!((slot.get().unwrap().supported)()!=0,"Для обоев нужен Wayland с поддержкой layer-shell. Откройте QuietFrame в сеансе Omarchy.");
        Ok(())
    })
}

struct Output {
    monitor: gdk::Monitor,
    window: gtk::Window,
}

impl Drop for Output {
    fn drop(&mut self) {
        self.window.hide();
        self.window.close();
    }
}

#[derive(Default)]
pub(super) struct Images {
    soft: Option<(cairo::ImageSurface, cairo::ImageSurface)>,
    previous: Option<cairo::ImageSurface>,
    current: Option<cairo::ImageSurface>,
    opacity: f64,
}

fn draw(ctx: &cairo::Context, img: &cairo::ImageSurface, w: f64, h: f64, alpha: f64) {
    let (iw, ih) = (f64::from(img.width()), f64::from(img.height()));
    let scale = (w / iw).max(h / ih);
    let _ = ctx.save();
    ctx.translate((w - iw * scale) * 0.5, (h - ih * scale) * 0.5);
    ctx.scale(scale, scale);
    if ctx.set_source_surface(img, 0., 0.).is_ok() {
        ctx.source().set_extend(cairo::Extend::Pad);
        let _ = ctx.paint_with_alpha(alpha);
    }
    let _ = ctx.restore();
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Effect {
    Instant,
    Fade,
    Blur,
}

impl Effect {
    pub(super) fn new(smooth: bool, blur: bool, reduced: bool) -> Self {
        if reduced
            || !smooth
            || gtk::Settings::default().is_some_and(|v| !v.is_gtk_enable_animations())
        {
            Self::Instant
        } else if blur {
            Self::Blur
        } else {
            Self::Fade
        }
    }
}

// Resample only twice per transition. Cairo interpolates the small surfaces
// when drawing, avoiding a full-screen convolution on each animation tick.
fn soften(img: &cairo::ImageSurface) -> Option<cairo::ImageSurface> {
    let factor = (img.width().max(img.height()) / 112).max(2);
    let (w, h) = (
        (img.width() / factor).max(1),
        (img.height() / factor).max(1),
    );
    let out = cairo::ImageSurface::create(cairo::Format::Rgb24, w, h).ok()?;
    let cr = cairo::Context::new(&out).ok()?;
    cr.scale(
        w as f64 / img.width() as f64,
        h as f64 / img.height() as f64,
    );
    cr.set_source_surface(img, 0., 0.).ok()?;
    cr.source().set_filter(cairo::Filter::Good);
    cr.paint().ok()?;
    Some(out)
}

impl Images {
    pub(super) fn start(&mut self, img: cairo::ImageSurface, effect: Effect) -> bool {
        let old = self.current.replace(img);
        self.previous = old.filter(|_| effect != Effect::Instant);
        self.soft = if effect == Effect::Blur {
            self.previous
                .as_ref()
                .and_then(|prev| Some((soften(prev)?, soften(self.current.as_ref()?)?)))
        } else {
            None
        };
        let animate = self.previous.is_some();
        self.opacity = if animate { 0. } else { 1. };
        animate
    }
    pub(super) fn tick(&mut self, start: Instant) -> bool {
        let t =
            (start.elapsed().as_secs_f64() / if self.soft.is_some() { 0.48 } else { 0.36 }).min(1.);
        self.opacity = t * t * (3. - 2. * t);
        if t >= 1. {
            self.previous = None;
            self.soft = None;
        }
        t < 1.
    }
    pub(super) fn paint(&self, ctx: &cairo::Context, w: f64, h: f64) {
        let Some(cur) = &self.current else { return };
        if let Some(prev) = &self.previous {
            let a = self.opacity;
            if let Some((p, c)) = &self.soft {
                if a < 0.5 {
                    draw(ctx, prev, w, h, 1.);
                    draw(ctx, p, w, h, 2. * a);
                } else {
                    draw(ctx, c, w, h, 1.);
                    draw(ctx, cur, w, h, 2. * a - 1.);
                }
                // Composite both softened frames at the midpoint.
                if a < 0.5 {
                    draw(ctx, c, w, h, a * 2. * a);
                } else {
                    draw(ctx, p, w, h, (1. - a) * 2. * (1. - a));
                }
                return;
            }
            draw(ctx, prev, w, h, 1.);
        }
        draw(ctx, cur, w, h, self.opacity);
    }
}

impl Output {
    fn new(monitor: gdk::Monitor, images: Rc<RefCell<Images>>) -> Self {
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_decorated(false);
        window.set_app_paintable(true);
        window.set_accept_focus(false);
        window.set_focus_on_map(false);
        window.set_skip_taskbar_hint(true);
        window.set_skip_pager_hint(true);
        SHELL.with(|slot| unsafe {
            let shell = slot
                .get()
                .expect("layer-shell checked before creating a background");
            let w = window.as_ptr();
            (shell.init)(w);
            (shell.namespace)(w, c"quietframe-wallpaper".as_ptr());
            (shell.monitor)(w, monitor.as_ptr());
            // Ordering between two BACKGROUND surfaces varies by compositor.
            // BOTTOM is above swaybg, below ordinary windows and Omarchy's
            // TOP Waybar, even if a theme switch launches swaybg again.
            (shell.layer)(w, 1); // GTK_LAYER_SHELL_LAYER_BOTTOM
            (shell.keyboard)(w, 0); // GTK_LAYER_SHELL_KEYBOARD_MODE_NONE
            (shell.zone)(w, -1); // also paint underneath Waybar
            for edge in 0..4 {
                (shell.anchor)(w, edge, 1);
            }
        });
        window.connect_realize(|w| {
            w.input_shape_combine_region(Some(&cairo::Region::create()));
            if let Some(gdk) = w.window() {
                gdk.set_pass_through(true);
            }
        });
        window.connect_draw(move |w, ctx| {
            let (width, height) = (
                f64::from(w.allocated_width()),
                f64::from(w.allocated_height()),
            );
            images.borrow().paint(ctx, width, height);
            glib::Propagation::Stop
        });
        window.show_all();
        Self { monitor, window }
    }
}

#[derive(Default)]
pub struct Background {
    outputs: Vec<Output>,
    images: Rc<RefCell<Images>>,
    fade: Option<glib::JoinHandle<()>>,
}

impl Background {
    pub fn clear(&mut self) {
        if let Some(task) = self.fade.take() {
            task.abort();
        }
        self.outputs.clear();
        self.images.replace(Images::default());
    }

    pub fn sync(&mut self) {
        if self.images.borrow().current.is_none() {
            return;
        }
        let Some(display) = gdk::Display::default() else {
            return;
        };
        let monitors: Vec<_> = (0..display.n_monitors())
            .filter_map(|idx| display.monitor(idx))
            .collect();
        self.outputs.retain(|o| monitors.contains(&o.monitor));
        for monitor in monitors {
            if !self.outputs.iter().any(|o| o.monitor == monitor) {
                self.outputs.push(Output::new(monitor, self.images.clone()));
            }
        }
    }

    pub fn show(&mut self, surface: cairo::ImageSurface, effect: Effect) {
        if let Some(task) = self.fade.take() {
            task.abort();
        }
        let fade = self.images.borrow_mut().start(surface, effect);
        self.sync();
        for output in &self.outputs {
            output.window.queue_draw();
        }
        if fade {
            let imgs = self.images.clone();
            let windows: Vec<_> = self.outputs.iter().map(|o| o.window.downgrade()).collect();
            self.fade = Some(glib::spawn_future_local(async move {
                let start = Instant::now();
                loop {
                    glib::timeout_future(Duration::from_millis(33)).await;
                    let running = imgs.borrow_mut().tick(start);
                    for w in windows.iter().filter_map(glib::WeakRef::upgrade) {
                        w.queue_draw();
                    }
                    if !running {
                        break;
                    }
                }
            }));
        }
    }
}

pub fn surface(pixels: Vec<u8>, width: i32, height: i32) -> Result<cairo::ImageSurface> {
    cairo::ImageSurface::create_for_data(pixels, cairo::Format::Rgb24, width, height, width * 4)
        .context("Не удалось подготовить фон рабочего стола")
}

pub fn size() -> (u32, u32) {
    let Some(display) = gdk::Display::default() else {
        return (1920, 1080);
    };
    let Some(monitor) = display.primary_monitor().or_else(|| display.monitor(0)) else {
        return (1920, 1080);
    };
    let rect = monitor.geometry();
    let (w, h) = (rect.width().max(1) as u32, rect.height().max(1) as u32);
    let scale = (monitor.scale_factor() as f64).min(3840. / w.max(h) as f64);
    (
        (w as f64 * scale).max(1.) as u32,
        (h as f64 * scale).max(1.) as u32,
    )
}
