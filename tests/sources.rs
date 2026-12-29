use quietframe::{gallery::Gallery, scan, Settings};

#[test]
fn a_file_with_multiple_sources_is_shown_once_and_keeps_its_exclusion() {
    let root = std::env::temp_dir().join(format!("qf-mix-{}", fastrand::u64(..)));
    let album = root.join("Природа");
    let other = root.join("Фото");
    std::fs::create_dir_all(&album).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let a = album.join("Кадр.PNG");
    let b = other.join("Кадр.PNG");
    let c = album.join("Другой.WebP");
    let missing = root.join("нет.png");
    let txt = album.join("текст.txt");
    for p in [&a, &b, &c, &txt] {
        std::fs::write(p, [1, 2]).unwrap();
    }
    let mut s = Settings::default();
    assert_eq!(
        s.add_sources(vec![
            album.clone(),
            a.clone(),
            b.clone(),
            a.clone(),
            txt,
            missing.clone()
        ]),
        3
    );
    s.files.push(missing.clone());
    let items = scan(&s);
    assert_eq!(items.len(), 3);
    let mut g = Gallery::default();
    g.reload(&s, &items);
    let count = |g: &Gallery| g.albums.iter().map(|a| a.included).collect::<Vec<_>>();
    assert_eq!(count(&g), vec![2, 2, 3]);
    let i = items.iter().position(|item| item.path == a).unwrap();
    g.set_included(i, &items, &mut s, false);
    assert_eq!(count(&g), vec![1, 1, 2]);
    s.folders.clear();
    s.prune_exclusions();
    let mut s: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    assert!(s.exclude.contains(&a));
    g.reload(&s, &scan(&s));
    assert_eq!(count(&g), vec![1, 1]);
    std::fs::write(&missing, [0]).unwrap();
    assert_eq!(scan(&s).len(), 3);
    s.files.retain(|p| p != &a);
    s.prune_exclusions();
    assert!(s.exclude.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn switching_source_keeps_case_insensitive_exclusions() {
    let root = std::env::temp_dir().join(format!("qf-case-{}", fastrand::u64(..)));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("Лес.PNG");
    let excluded = root.join("лес.png");
    std::fs::write(&path, [1]).unwrap();
    let mut s = Settings::default();
    s.files.push(path);
    s.exclude.insert(excluded);
    s.prune_exclusions();
    let photos = scan(&s);
    assert_eq!(photos.len(), 1);
    assert!(s.exclude.contains(&photos[0].path));
    std::fs::remove_dir_all(root).unwrap();
}
