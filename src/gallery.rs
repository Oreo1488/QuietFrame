// View selection never changes the set of photos shown by the lock worker.
use crate::{path_key, Photo, Settings};
use std::collections::HashSet;
#[derive(Default)]
pub struct Album {
    pub files: Vec<usize>,
    pub included: usize,
}
#[derive(Default)]
pub struct Gallery {
    pub albums: Vec<Album>,
    pub folder: Option<usize>,
    pub selected: usize,
    pub offset: usize,
    pub page: usize,
    pub expanded: bool,
}
impl Gallery {
    pub fn reload(&mut self, cfg: &Settings, photos: &[Photo]) {
        // Folder albums, then explicit files, then a deduplicated combined album.
        let loose = cfg.folders.len();
        let all = loose + 1;
        self.albums = (0..=all).map(|_| Album::default()).collect();
        let explicit: HashSet<_> = cfg.files.iter().map(|path| path_key(path)).collect();
        for (i, photo) in photos.iter().enumerate() {
            let mut insert = |group: usize| {
                let album = &mut self.albums[group];
                album.files.push(i);
                album.included += usize::from(!cfg.exclude.contains(&photo.path));
            };
            insert(all);
            if photo.group < loose {
                insert(photo.group);
                for (j, root) in cfg.folders.iter().enumerate() {
                    if j != photo.group
                        && (photo.path.parent() == Some(root)
                            || cfg.recursive && photo.path.starts_with(root))
                    {
                        insert(j);
                    }
                }
            }
            if explicit.contains(&path_key(&photo.path)) {
                insert(loose);
            }
        }
        let folder = self.folder.filter(|&f| f < self.albums.len());
        self.open(folder);
    }
    pub fn open(&mut self, folder: Option<usize>) {
        self.folder = folder.filter(|&f| f < self.albums.len());
        self.offset = 0;
        self.selected = 0;
        self.expanded = false;
    }
    pub fn files(&self) -> &[usize] {
        self.folder
            .map(|f| self.albums[f].files.as_slice())
            .unwrap_or_default()
    }
    pub fn current(&self) -> Option<usize> {
        self.files().get(self.selected).copied()
    }
    pub fn step(&mut self, delta: isize, rows: usize) {
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(self.files().len().saturating_sub(1));
        self.reveal(rows);
    }
    pub fn reveal(&mut self, rows: usize) {
        self.offset = self
            .offset
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(rows.max(1)));
    }
    pub fn set_included(&mut self, idx: usize, photos: &[Photo], cfg: &mut Settings, on: bool) {
        let photo = &photos[idx];
        let changed = if on {
            cfg.exclude.remove(&photo.path)
        } else {
            cfg.exclude.insert(photo.path.clone())
        };
        if changed {
            for album in &mut self.albums {
                if album.files.binary_search(&idx).is_ok() {
                    if on {
                        album.included += 1;
                    } else {
                        album.included -= 1;
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders_are_opt_in() {
        let mut cfg: Settings =
            serde_json::from_str(r#"{"folders":["first","second","empty"],"ac":45}"#).unwrap();
        assert!(!cfg.beige);
        let photos: Vec<_> = (0..20)
            .map(|i| Photo {
                path: format!("img{i}").into(),
                size: 1,
                group: i % 2,
            })
            .collect();
        let mut gallery = Gallery::default();
        gallery.reload(&cfg, &photos);
        assert!(gallery.current().is_none() && gallery.files().is_empty());
        gallery.open(Some(1));
        assert_eq!(gallery.current(), Some(1));
        gallery.step(9, 4);
        assert_eq!((gallery.current(), gallery.offset), (Some(19), 6));
        gallery.set_included(19, &photos, &mut cfg, false);
        assert_eq!(gallery.albums[1].included, 9);
        gallery.expanded = true;
        gallery.open(None);
        assert!(gallery.files().is_empty() && !gallery.expanded);
        gallery.open(Some(2));
        gallery.step(1, 2);
        assert!(gallery.current().is_none());
        gallery.open(Some(0));
        assert_eq!(gallery.current(), Some(0));
        cfg.beige = true;
        let restored: Settings =
            serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
        assert!(restored.beige && restored.ac == 45 && restored.exclude == cfg.exclude);
    }
}
