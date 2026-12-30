// View selection never changes the set of photos shown by the lock worker.
use crate::{Photo, Settings};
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
        self.albums = (0..cfg.folders.len() + usize::from(!cfg.files.is_empty()))
            .map(|_| Album::default())
            .collect();
        for (i, photo) in photos.iter().enumerate() {
            let album = &mut self.albums[photo.group];
            album.files.push(i);
            if !cfg.exclude.contains(&photo.path) {
                album.included += 1;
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
        if on && cfg.exclude.remove(&photo.path) {
            self.albums[photo.group].included += 1;
        } else if !on && cfg.exclude.insert(photo.path.clone()) {
            self.albums[photo.group].included -= 1;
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
