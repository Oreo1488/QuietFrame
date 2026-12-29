// One reader per UI instance. A fresh request supersedes pending and running
// work. The lock-screen worker keeps its independent synchronous scan.
use crate::{
    gallery::{Album, Gallery},
    scan_while, Photo, Settings,
};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    time::{Duration, Instant},
};

pub struct Catalog {
    pub photos: Vec<Photo>,
    pub albums: Vec<Album>,
    pub elapsed: Duration,
}

pub struct Scanner {
    generation: Arc<AtomicU64>,
    requests: Sender<(u64, Settings)>,
    results: Receiver<(u64, Catalog)>,
}

impl Scanner {
    pub fn new(wake: impl Fn() + Send + 'static) -> Self {
        let generation = Arc::new(AtomicU64::new(0));
        let active = generation.clone();
        let (requests, inbox) = mpsc::channel::<(u64, Settings)>();
        let (sender, results) = mpsc::channel();
        std::thread::spawn(move || {
            while let Ok((id, cfg)) = inbox.recv() {
                let valid = || active.load(Ordering::Acquire) == id;
                if !valid() {
                    continue;
                }
                let start = Instant::now();
                let Some(photos) = scan_while(&cfg, valid) else {
                    continue;
                };
                let mut gallery = Gallery::default();
                gallery.reload(&cfg, &photos);
                let catalog = Catalog {
                    photos,
                    albums: gallery.albums,
                    elapsed: start.elapsed(),
                };
                if valid() {
                    if sender.send((id, catalog)).is_err() {
                        break;
                    }
                    wake();
                }
            }
        });
        Self {
            generation,
            requests,
            results,
        }
    }
    pub fn start(&self, cfg: &Settings) {
        let id = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let _ = self.requests.send((id, cfg.clone()));
    }
    pub fn take_latest(&self) -> Option<Catalog> {
        let id = self.generation.load(Ordering::Acquire);
        self.results
            .try_iter()
            .find_map(|(n, catalog)| (n == id).then_some(catalog))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_results_cannot_replace_new_folders() {
        let root = std::env::temp_dir().join(format!("qf-scan-{}", fastrand::u64(..)));
        std::fs::create_dir_all(&root).unwrap();
        let photo = root.join("test.jpg");
        std::fs::write(&photo, [0; 10]).unwrap();
        let mut cfg = Settings {
            folders: vec![root.clone()],
            ..Settings::default()
        };
        let (tx, rx) = mpsc::channel();
        let scanner = Scanner::new(move || {
            let _ = tx.send(());
        });
        scanner.start(&cfg);
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        cfg.exclude.insert(photo);
        scanner.start(&cfg);
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let latest = scanner.take_latest().unwrap();
        assert_eq!(latest.albums[0].included, 0);
        assert_eq!(latest.photos.len(), 1);
        assert!(scanner.take_latest().is_none());
        for _ in 0..20 {
            scanner.start(&cfg)
        }
        scanner.start(&Settings::default());
        loop {
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
            if let Some(new) = scanner.take_latest() {
                assert!(
                    new.albums.iter().all(|album| album.files.is_empty()) && new.photos.is_empty()
                );
                break;
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
