//! Render the native views using public metadata saved by live_gallery.
//! This harness never plays, embeds or downloads an episode.
use crate::{
    app::*,
    art,
    model::*,
    paint::Paint,
    storage::{self, Store},
    ui,
};
use std::{fs, path::PathBuf};
mod record;
/// Optional local build input. Encode just the small covers used in the
/// tour. Store a sequence of URL id, byte length, PNG. Never bundle audio.
#[test]
#[ignore = "fetch public starter artwork for a local build"]
fn prepare_tour() {
    let store = Store("build/preview".into());
    fs::create_dir_all(&store.0).unwrap();
    let picks: Vec<Listing> = serde_json::from_str(include_str!("../assets/picks.json")).unwrap();
    let mut pack = Vec::new();
    let mut n = 0;
    for item in &picks {
        let Ok(img) = art::fetch(&store, &item.art, art::THUMB) else {
            eprintln!("{} will load on demand", item.title);
            continue;
        };
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, img.w as u32, img.h as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(
                &img.px
                    .iter()
                    .flat_map(|v| v.to_be_bytes().into_iter().skip(1))
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        pack.extend_from_slice(&id(&item.art).to_le_bytes());
        pack.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        pack.extend_from_slice(&bytes);
        n += 1;
    }
    assert!(
        n > 0,
        "No covers available. Existing tour artwork left untouched."
    );
    println!("{n} starter covers, {} bytes", pack.len());
    fs::write("build/picks.new", pack).unwrap();
    fs::rename("build/picks.new", "build/picks.dat").unwrap();
}
pub fn save(p: &Paint, name: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build/screens");
    fs::create_dir_all(&dir).unwrap();
    let mut png = png::Encoder::new(
        std::io::BufWriter::new(fs::File::create(dir.join(format!("{name}.png"))).unwrap()),
        720,
        1600,
    );
    png.set_color(png::ColorType::Rgb);
    png.set_compression(png::Compression::Fast);
    let mut out = png.write_header().unwrap();
    let rgb =
        p.c.px
            .iter()
            .flat_map(|v| {
                let [_, r, g, b] = v.to_be_bytes();
                [r, g, b]
            })
            .collect::<Vec<_>>();
    out.write_image_data(&rgb).unwrap();
}
fn render(p: &mut Paint, a: &mut App, page: Page, name: &str) {
    a.nav = Nav {
        page,
        ..Default::default()
    };
    a.stack.clear();
    hydrate(p, a);
    save(p, name);
    for (r, _) in &p.hits {
        assert!(
            r.x0 >= 0 && r.x1 <= 720 && r.y0 >= 0 && r.y1 <= 1600 && !r.is_empty(),
            "invalid hit rect on {name}"
        );
    }
}
fn hydrate(p: &mut Paint, a: &mut App) {
    ui::draw(p, a);
    for (url, size) in a.art.requests.clone() {
        let path = a.store.path(&format!("art.{:016x}", id(&url)));
        if let Ok(b) = fs::read(&path) {
            a.art.put((url, size), art::decode(&b, size));
        }
    }
    ui::draw(p, a);
}
#[test]
#[ignore = "run live_gallery first to populate the private preview cache"]
fn render_catalog() {
    let root = PathBuf::from("build/preview");
    let store = Store(root);
    let mut a = App::open(store.clone()).unwrap();
    let clips = std::env::var_os("FLOWERPOD_RECORD").is_some();
    a.now = 1000;
    let mut p = Paint::new();
    render(&mut p, &mut a, Page::Welcome, "welcome");
    if clips {
        record::introduction(&mut p, &mut a);
        a.now = 5500;
        a.changed = 0;
    }
    a.lib.interests = vec!["Tech".into(), "Business".into(), "Design".into()];
    render(&mut p, &mut a, Page::Topics, "topics");
    for info in a.picks.iter().take(9) {
        if let Ok(s) = store.read_show(info.id()) {
            a.known.insert(info.id(), info.clone());
            a.lib.follow(s.info.clone());
            a.lib.enqueue(s.key(s.latest().next().unwrap()), false);
            a.catalog.shows.insert(info.id(), s.into());
        }
    }
    assert!(a.lib.follows.len() > 3);
    render(&mut p, &mut a, Page::Picks, "tour");
    let upgrade = a.picks[0].id();
    let acquired = a.picks[1].id();
    let mut keys = vec![];
    for id in [upgrade, acquired] {
        let s = &a.catalog.shows[&id];
        keys.push(s.key(s.latest().next().unwrap()));
    }
    let s = &a.catalog.shows[&acquired];
    let (k, ch) = s
        .episodes
        .iter()
        .filter(|e| !e.chapter_url.is_empty())
        .find_map(|e| {
            let ch: Vec<Chapter> = storage::load(
                &store.path(&format!("ch.{:016x}", id(&e.chapter_url))),
                2 << 20,
            )
            .ok()?;
            (ch.iter().filter(|c| !c.hidden).count() >= 3).then(|| (s.key(e), ch))
        })
        .expect("Run live_gallery to cache a chaptered episode of Acquired.");
    let (key, url, cues) = s
        .episodes
        .iter()
        .find_map(|e| {
            e.transcripts.iter().find_map(|resource| {
                let url = resource.url.clone();
                let cues: Vec<crate::timeline::Cue> =
                    storage::load(&store.path(&format!("tx.{:016x}", id(&url))), 8 << 20).ok()?;
                (cues.get(7)?.start.is_some()).then(|| (s.key(e), url, cues))
            })
        })
        .expect("Run live_gallery to cache a timed transcript.");
    keys[1] = key;
    let ep = a
        .catalog
        .show_mut(acquired)
        .unwrap()
        .episodes
        .iter_mut()
        .find(|e| e.id == k.ep)
        .unwrap();
    ep.chapters = ch;
    a.lib.onboarded = true;
    a.lib.current = Some(keys[0]);
    a.lib.queue.retain(|q| *q != keys[0]);
    a.lib.edit(keys[0]).position = 1242000;
    for (page, name) in [
        (Page::Home, "home"),
        (Page::Queue, "queue"),
        (Page::Library, "library"),
        (Page::Show(upgrade), "upgrade"),
        (Page::Show(acquired), "acquired"),
        (Page::About(upgrade), "relay"),
        (Page::About(acquired), "hosts"),
        (Page::Episode(keys[1]), "episode"),
        (Page::Download(keys[1]), "quality"),
        (Page::Search, "search"),
        (Page::Settings, "settings"),
        (Page::Player, "player"),
    ] {
        render(&mut p, &mut a, page, name)
    }
    for (quality, name) in [
        (crate::offline::Quality::Original, "original"),
        (crate::offline::Quality::Balanced, "balanced"),
        (crate::offline::Quality::Efficiency, "efficiency"),
    ] {
        a.choice.quality = quality;
        render(&mut p, &mut a, Page::Download(keys[0]), name);
    }
    a.choice.quality = crate::offline::Quality::Efficiency;
    render(&mut p, &mut a, Page::Download(key), "compressed");
    if clips {
        record::download(&mut p, &mut a, keys[0]);
    }
    a.lib.current = Some(k);
    let e = a.catalog.episode(k).unwrap();
    a.lib.edit(k).position = e.chapters[2].start + 22000;
    render(&mut p, &mut a, Page::Sheet(Sheet::Chapters), "chapters");
    render(&mut p, &mut a, Page::Player, "longform");
    if clips {
        record::chapters(&mut p, &mut a, k);
    }
    a.lib.current = Some(key);
    a.lib.edit(key).position = cues[7].start.unwrap() + 100;
    a.reading = Some(Reading {
        key,
        source: url,
        cues,
        heights: Default::default(),
        follow: true,
        busy: false,
        find: false,
        query: String::new(),
        error: String::new(),
    });
    render(&mut p, &mut a, Page::Reader(key), "transcript");
}
