use super::media::Bitmap;
use crate::win::wide;
use std::{cell::RefCell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::{Gdi::*, GdiPlus as gp},
};

#[derive(Copy, Clone)]
pub struct Palette {
    pub bg: u32,
    pub layer: u32,
    pub raised: u32,
    pub line: u32,
    pub text: u32,
    pub dim: u32,
    pub accent: u32,
    pub select: u32,
    pub primary: u32,
    pub on_primary: u32,
    pub success: u32,
    pub danger: u32,
    pub warm: u32,
    pub hover: u32,
    pub stage: u32,
}
pub fn bgr(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
pub const SMALL: usize = 0;
pub const BODY: usize = 1;
pub const STRONG: usize = 2;
pub const NAME: usize = 3;
pub const TITLE: usize = 4;
pub const BRAND: usize = 5;
pub const TINY: usize = 6;
pub const LEFT: u32 = DT_LEFT;
pub const CENTER: u32 = DT_CENTER;
pub const RIGHT: u32 = DT_RIGHT;
pub type R = RECT;
pub fn r(x: i32, y: i32, w: i32, h: i32) -> R {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
pub trait RectExt {
    fn w(self) -> i32;
    fn h(self) -> i32;
    fn pad(self, p: i32) -> Self;
    fn contains(self, x: i32, y: i32) -> bool;
}
impl RectExt for R {
    fn w(self) -> i32 {
        self.right - self.left
    }
    fn h(self) -> i32 {
        self.bottom - self.top
    }
    fn pad(self, p: i32) -> Self {
        r(
            self.left + p,
            self.top + p,
            self.w() - 2 * p,
            self.h() - 2 * p,
        )
    }
    fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}
pub struct Fonts([HFONT; 8]);
impl Fonts {
    pub fn new(scale: f32) -> Self {
        let sizes = [
            (13, 400),
            (14, 400),
            (14, 600),
            (16, 600),
            (23, 600),
            (20, 650),
            (12, 400),
            (32, 600),
        ];
        Self(sizes.map(|(size, weight)| unsafe {
            CreateFontW(
                -(size as f32 * scale).round() as i32,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                wide("Segoe UI").as_ptr(),
            )
        }))
    }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        for f in self.0 {
            unsafe {
                DeleteObject(f);
            }
        }
    }
}

pub struct Session(usize);
impl Session {
    pub fn init() -> anyhow::Result<Self> {
        let mut token = 0;
        let input = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 1,
        };
        anyhow::ensure!(
            unsafe { gp::GdiplusStartup(&mut token, &input, null_mut()) } == 0,
            "Не удалось запустить GDI+"
        );
        Ok(Self(token))
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe { gp::GdiplusShutdown(self.0) }
    }
}

struct Label {
    bounds: R,
    text: Vec<u16>,
    color: u32,
    font: HFONT,
    align: u32,
}
pub struct Canvas<'a> {
    dc: HDC,
    g: *mut gp::GpGraphics,
    fonts: &'a Fonts,
    scale: f32,
    labels: RefCell<Vec<Label>>,
    pub p: Palette,
}
impl Drop for Canvas<'_> {
    fn drop(&mut self) {
        // Finish all vector drawing before touching the underlying DC. Text is rendered
        // at the monitor's native resolution rather than resampled with the photos.
        unsafe {
            gp::GdipDeleteGraphics(self.g);
            SetBkMode(self.dc, TRANSPARENT as i32);
            for mut l in self.labels.get_mut().drain(..) {
                let old = SelectObject(self.dc, l.font);
                SetTextColor(self.dc, bgr(l.color));
                DrawTextW(
                    self.dc,
                    l.text.as_mut_ptr(),
                    -1,
                    &mut l.bounds,
                    DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | l.align,
                );
                SelectObject(self.dc, old);
            }
        }
    }
}
impl<'a> Canvas<'a> {
    pub fn new(dc: HDC, fonts: &'a Fonts, scale: f32, p: Palette) -> Self {
        unsafe {
            let mut g = null_mut();
            gp::GdipCreateFromHDC(dc, &mut g);
            gp::GdipSetPageUnit(g, gp::UnitPixel);
            gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias);
            gp::GdipScaleWorldTransform(g, scale, scale, gp::MatrixOrderAppend);
            Self {
                dc,
                g,
                fonts,
                scale,
                p,
                labels: RefCell::new(vec![]),
            }
        }
    }
    pub fn text(&self, q: R, s: &str, font: usize, c: u32, align: u32) {
        if q.w() < 5 || q.h() < 1 {
            return;
        }
        let f = |x: i32| (x as f32 * self.scale).round() as i32;
        self.labels.borrow_mut().push(Label {
            bounds: RECT {
                left: f(q.left),
                top: f(q.top),
                right: f(q.right),
                bottom: f(q.bottom),
            },
            text: wide(s),
            font: self.fonts.0[font],
            color: c,
            align,
        });
    }
    fn brush(&self, c: u32, draw: impl FnOnce(*mut gp::GpBrush)) {
        unsafe {
            let mut b = null_mut();
            gp::GdipCreateSolidFill(0xff000000 | c, &mut b);
            draw(b.cast());
            gp::GdipDeleteBrush(b.cast());
        }
    }
    fn pen(&self, c: u32, width: f32, draw: impl FnOnce(*mut gp::GpPen)) {
        unsafe {
            let mut p = null_mut();
            gp::GdipCreatePen1(0xff000000 | c, width, gp::UnitWorld, &mut p);
            gp::GdipSetPenStartCap(p, gp::LineCapRound);
            gp::GdipSetPenEndCap(p, gp::LineCapRound);
            gp::GdipSetPenLineJoin(p, gp::LineJoinRound);
            draw(p);
            gp::GdipDeletePen(p);
        }
    }
    fn path(&self, q: R, rad: i32, draw: impl FnOnce(*mut gp::GpPath)) {
        unsafe {
            let mut path = null_mut();
            gp::GdipCreatePath(gp::FillModeWinding, &mut path);
            let d = (rad * 2).min(q.w()).min(q.h()).max(1);
            for (x, y, start) in [
                (q.left, q.top, 180.),
                (q.right - d, q.top, 270.),
                (q.right - d, q.bottom - d, 0.),
                (q.left, q.bottom - d, 90.),
            ] {
                gp::GdipAddPathArcI(path, x, y, d, d, start, 90.);
            }
            gp::GdipClosePathFigure(path);
            draw(path);
            gp::GdipDeletePath(path);
        }
    }
    pub fn box_(&self, q: R, rad: i32, c: u32) {
        if q.w() <= 0 || q.h() <= 0 {
            return;
        }
        self.brush(c, |b| unsafe {
            if rad > 0 {
                self.path(q, rad, |path| {
                    gp::GdipFillPath(self.g, b, path);
                });
            } else {
                gp::GdipFillRectangleI(self.g, b, q.left, q.top, q.w(), q.h());
            }
        })
    }
    pub fn panel(&self, q: R, rad: i32, c: u32, border: u32) {
        self.box_(q, rad, border);
        self.box_(q.pad(1), rad - 1, c)
    }
    pub fn dot(&self, x: i32, y: i32, d: i32, c: u32) {
        self.brush(c, |b| unsafe {
            gp::GdipFillEllipseI(self.g, b, x, y, d, d);
        })
    }
    pub fn outline(&self, q: R, rad: i32, c: u32) {
        self.pen(c, 1.65, |p| {
            self.path(q, rad, |path| unsafe {
                gp::GdipDrawPath(self.g, p, path);
            })
        });
    }
    pub fn image(&self, q: R, b: &Bitmap, rad: i32) {
        if q.w() <= 0 || q.h() <= 0 {
            return;
        }
        unsafe {
            let mut bmp = null_mut();
            // PixelFormat32bppARGB. The Vec storage stays alive until GdipDisposeImage.
            if gp::GdipCreateBitmapFromScan0(
                b.w,
                b.h,
                4 * b.w,
                0x26200a,
                b.pixels.as_ptr(),
                &mut bmp,
            ) != 0
            {
                return;
            }
            let k = (q.w() as f32 / b.w as f32).max(q.h() as f32 / b.h as f32);
            let (w, h) = (
                (k * b.w as f32).ceil() as i32,
                (k * b.h as f32).ceil() as i32,
            );
            self.path(q, rad, |path| {
                gp::GdipSetClipPath(self.g, path, gp::CombineModeReplace);
                gp::GdipSetInterpolationMode(self.g, gp::InterpolationModeBilinear);
                gp::GdipSetPixelOffsetMode(self.g, gp::PixelOffsetModeHalf);
                gp::GdipDrawImageRectI(
                    self.g,
                    bmp.cast(),
                    q.left + (q.w() - w) / 2,
                    q.top + (q.h() - h) / 2,
                    w,
                    h,
                );
                gp::GdipSetPixelOffsetMode(self.g, gp::PixelOffsetModeDefault);
                gp::GdipResetClip(self.g);
            });
            gp::GdipDisposeImage(bmp.cast());
        }
    }
    pub fn shade(&self, q: R, rad: i32, alpha: u32) {
        unsafe {
            let mut b = null_mut();
            gp::GdipCreateSolidFill(alpha << 24, &mut b);
            self.path(q, rad, |path| {
                gp::GdipFillPath(self.g, b.cast(), path);
            });
            gp::GdipDeleteBrush(b.cast());
        }
    }
    pub fn logo(&self, x: i32, y: i32) {
        let p = self.p;
        self.box_(r(x, y, 42, 42), 18, p.primary);
        for i in [0, 1] {
            self.box_(r(x + 4 + i * 5, y + 15 - i * 2, 3, 13 + i * 4), 2, p.select);
        }
        self.box_(r(x + 14, y + 9, 23, 25), 6, p.on_primary);
        self.lines(
            x,
            y,
            &[(17, 28), (22, 23), (26, 26), (31, 21), (34, 24)],
            p.primary,
            2.4,
        );
        self.lines(x, y, &[(20, 14), (24, 17), (20, 19), (20, 14)], p.warm, 2.);
    }
    pub fn lines(&self, x: i32, y: i32, data: &[(i32, i32)], c: u32, width: f32) {
        let points: Vec<_> = data
            .iter()
            .map(|(a, b)| gp::Point { X: x + a, Y: y + b })
            .collect();
        self.pen(c, width, |p| unsafe {
            gp::GdipDrawLinesI(self.g, p, points.as_ptr(), points.len() as i32);
        })
    }
    pub fn icon(&self, x: i32, y: i32, s: Icon, c: u32) {
        use Icon::*;
        let line = |data: &[(i32, i32)]| self.lines(x, y, data, c, 1.7);
        let draw = |a, b, w, h, rad| self.outline(r(x + a, y + b, w, h), rad, c);
        let arc = |a, b, w, start, sweep| {
            self.pen(c, 1.7, |p| unsafe {
                gp::GdipDrawArcI(self.g, p, x + a, y + b, w, w, start, sweep);
            })
        };
        match s {
            Folder | Add | Remove => {
                line(&[
                    (2, 15),
                    (2, 5),
                    (3, 4),
                    (8, 4),
                    (10, 6),
                    (17, 6),
                    (18, 7),
                    (18, 15),
                    (17, 16),
                    (3, 16),
                    (2, 15),
                ]);
                if s == Add || s == Remove {
                    line(&[(7, 11), (13, 11)]);
                    if s == Add {
                        line(&[(10, 8), (10, 14)]);
                    }
                }
            }
            Windows => {
                for a in [2, 11] {
                    for b in [2, 11] {
                        self.box_(r(x + a, y + b, 7, 7), 1, c);
                    }
                }
            }
            Next => {
                line(&[(4, 3), (13, 10), (4, 17), (4, 3)]);
                line(&[(16, 3), (16, 17)]);
            }
            Sync => {
                arc(3, 3, 14, -155., 120.);
                arc(3, 3, 14, 25., 120.);
                line(&[(16, 2), (16, 6), (12, 6)]);
                line(&[(4, 18), (4, 14), (8, 14)]);
            }
            Lock => {
                draw(3, 8, 14, 10, 2);
                arc(6, 2, 8, 180., 180.);
                line(&[(6, 6), (6, 8)]);
                line(&[(14, 6), (14, 8)]);
                line(&[(10, 12), (10, 14)]);
            }
            Paint => {
                arc(2, 2, 16, 67., 301.);
                line(&[(18, 11), (15, 12), (12, 12), (12, 14), (14, 16), (13, 17)]);
                for (a, b) in [(5, 9), (8, 5), (12, 6), (7, 12)] {
                    self.dot(x + a, y + b, 2, c);
                }
            }
            List => {
                for k in [5, 10, 15] {
                    line(&[(7, k), (17, k)]);
                    self.dot(x + 2, y + k - 1, 2, c);
                }
            }
            Grid => {
                for a in [3, 11] {
                    for b in [3, 11] {
                        draw(a, b, 6, 6, 2);
                    }
                }
            }
            Movie => {
                draw(2, 3, 16, 14, 3);
                line(&[(8, 7), (13, 10), (8, 13), (8, 7)]);
            }
            Trash => {
                line(&[(5, 6), (6, 17), (14, 17), (15, 6)]);
                line(&[(3, 5), (17, 5)]);
                line(&[(8, 2), (12, 2)]);
                for a in [9, 11] {
                    line(&[(a, 8), (a, 14)]);
                }
            }
            Pause => {
                for a in [5, 12] {
                    self.box_(r(x + a, y + 3, 4, 14), 2, c);
                }
            }
            Play => {
                let pts = [
                    gp::Point { X: x + 5, Y: y + 3 },
                    gp::Point {
                        X: x + 17,
                        Y: y + 10,
                    },
                    gp::Point {
                        X: x + 5,
                        Y: y + 17,
                    },
                ];
                self.brush(c, |b| unsafe {
                    gp::GdipFillPolygonI(self.g, b, pts.as_ptr(), 3, gp::FillModeWinding);
                });
            }
            Stop => self.box_(r(x + 4, y + 4, 12, 12), 2, c),
            Monitor => {
                draw(2, 3, 16, 11, 2);
                line(&[(10, 15), (10, 17)]);
                line(&[(6, 17), (14, 17)]);
            }
            Power => {
                draw(1, 5, 16, 10, 2);
                line(&[(19, 9), (19, 11)]);
                self.box_(r(x + 4, y + 8, 8, 4), 1, c);
            }
            Duplicate => {
                draw(6, 6, 11, 12, 2);
                line(&[(3, 13), (3, 3), (13, 3)]);
            }
            Journal => {
                draw(3, 2, 14, 16, 2);
                for b in [6, 10, 14] {
                    line(&[(7, b), (if b == 14 { 10 } else { 13 }, b)]);
                }
            }
            Left => line(&[(12, 5), (7, 10), (12, 15)]),
            Right => line(&[(8, 5), (13, 10), (8, 15)]),

            Up => line(&[(5, 12), (10, 7), (15, 12)]),
            Down => line(&[(5, 8), (10, 13), (15, 8)]),
            Close => {
                line(&[(5, 5), (15, 15)]);
                line(&[(5, 15), (15, 5)]);
            }
            Check => line(&[(5, 10), (9, 14), (15, 6)]),
            Zoom => {
                for (a, b) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                    line(&[
                        (10 + a * 3, 10 + b * 7),
                        (10 + a * 7, 10 + b * 7),
                        (10 + a * 7, 10 + b * 3),
                    ]);
                }
            }
            Photo => {
                draw(2, 3, 16, 14, 2);
                line(&[(3, 14), (7, 10), (10, 13), (14, 9), (18, 13)]);
                self.dot(x + 6, y + 6, 3, c);
            }
            Plus => {
                line(&[(4, 10), (16, 10)]);
                line(&[(10, 4), (10, 16)]);
            }
            Clock => {
                arc(2, 2, 16, 0., 360.);
                line(&[(10, 5), (10, 10), (13, 12)]);
            }
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Windows,
    Next,
    Add,
    Folder,
    Remove,
    Sync,
    Lock,
    Paint,
    List,
    Grid,
    Movie,
    Trash,
    Pause,
    Play,
    Stop,
    Monitor,
    Power,
    Journal,
    Duplicate,
    Left,
    Right,
    Up,
    Down,

    Close,
    Check,
    Zoom,
    Photo,
    Plus,
    Clock,
}
