use quietframe::{local, render_with_size, Settings};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::mpsc::{channel, Receiver, Sender},
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};
pub const READY: u32 = WM_APP + 20;

#[derive(Clone, PartialEq)]
pub enum Kind {
    Cover,
    Mini,
    Screen {
        w: u32,
        h: u32,
        mode: usize,
        dark: u8,
        blur: u8,
    },
}
#[derive(Clone, PartialEq)]
pub struct Key(pub PathBuf, pub Kind);
pub struct Bitmap {
    pub w: i32,
    pub h: i32,
    pub original: (u32, u32),
    pub pixels: Vec<u8>,
}
fn decode(key: &Key) -> anyhow::Result<Bitmap> {
    anyhow::ensure!(local(&key.0), "Файл недоступен");
    let mut cfg = Settings {
        mode: 1,
        ..Settings::default()
    };
    let (w, h) = match key.1 {
        Kind::Mini => (116, 80),
        Kind::Cover => (560, 260),
        Kind::Screen {
            w,
            h,
            mode,
            dark,
            blur,
        } => {
            cfg.mode = mode;
            cfg.dark = dark;
            cfg.blur = blur;
            (w, h)
        }
    };
    let (img, original) = render_with_size(&key.0, w, h, &cfg)?;
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for p in img.pixels() {
        pixels.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    Ok(Bitmap {
        w: w as i32,
        h: h as i32,
        original,
        pixels,
    })
}
type Reply = (u64, Key, Option<Bitmap>);
// At most one image is being decoded. On completion the next paint requests only
// what is still visible, with the selected photo getting priority over thumbnails.
pub struct Media {
    generation: u64,
    busy: bool,
    next: Option<Key>,
    cache: VecDeque<(Key, Option<Bitmap>)>,
    request: Sender<(u64, Key)>,
    results: Receiver<Reply>,
}
impl Media {
    pub fn new(hwnd: HWND) -> Self {
        let (request, inbox) = channel::<(u64, Key)>();
        let (send, results) = channel();
        let handle = hwnd as usize;
        std::thread::spawn(move || {
            while let Ok((generation, key)) = inbox.recv() {
                let image = decode(&key).ok();
                if send.send((generation, key, image)).is_err() {
                    break;
                }
                unsafe {
                    PostMessageW(handle as HWND, READY, 0, 0);
                }
            }
        });
        Self {
            generation: 0,
            busy: false,
            next: None,
            cache: VecDeque::new(),
            request,
            results,
        }
    }
    pub fn clear(&mut self) {
        self.cache.clear();
        self.generation += 1;
    }
    pub fn receive(&mut self) {
        if let Ok((generation, key, img)) = self.results.try_recv() {
            self.busy = false;
            if self.generation != generation {
                return;
            }
            let quota = match key.1 {
                Kind::Screen { .. } => 1,
                Kind::Cover => 28,
                Kind::Mini => 64,
            };
            let mut n = 0;
            self.cache.retain(|(k, _)| {
                if std::mem::discriminant(&k.1) == std::mem::discriminant(&key.1) {
                    n += 1;
                    n < quota
                } else {
                    true
                }
            });
            self.cache.push_front((key, img));
        }
    }
    pub fn get(&mut self, key: Key) -> Result<&Bitmap, &'static str> {
        if let Some(i) = self.cache.iter().position(|(k, _)| *k == key) {
            let item = self.cache.remove(i).unwrap();
            self.cache.push_front(item);
            return self
                .cache
                .front()
                .unwrap()
                .1
                .as_ref()
                .ok_or("Не удалось открыть фото");
        }
        if !self.busy && self.next.is_none() {
            self.next = Some(key)
        }
        Err("Загрузка…")
    }
    pub fn load_next(&mut self) {
        if let Some(key) = self.next.take() {
            self.busy = self.request.send((self.generation, key)).is_ok();
        }
    }
}
