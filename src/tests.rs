use super::*;
mod feeds;
mod state;
mod timing;
use crate::model::*;
#[test]
#[ignore = "fetches public RSS and artwork for private local visual testing"]
fn live_gallery() {
    let root = std::path::PathBuf::from("build/preview");
    std::fs::create_dir_all(&root).unwrap();
    let store = storage::Store(root);
    let picks: Vec<Listing> = serde_json::from_str(include_str!("../assets/picks.json")).unwrap();
    let mut covers = 0;
    let mut parsed = 0;
    let mut chapters = 0;
    let mut transcripts = 0;
    for (i, p) in picks.iter().enumerate() {
        if art::fetch(&store, &p.art, art::THUMB).is_ok() {
            covers += 1;
        } else {
            println!("{} no cover", p.title)
        }
        if i > 11 {
            continue;
        }
        let Ok(Some(s)) = net::fetch_feed(&p.url, "", "") else {
            println!("{} not available", p.title);
            continue;
        };
        assert!(s.latest().next().is_some());
        parsed += 1;
        store.cache(&s).unwrap();
        if i < 2 {
            for person in &s.details.people {
                if !person.image.is_empty() {
                    let _ = art::fetch(&store, &person.image, art::THUMB);
                }
            }
        }
        if let Some(e) = s
            .episodes
            .iter()
            .filter(|e| !e.chapter_url.is_empty())
            .min_by_key(|e| e.title != "Coca-Cola")
        {
            if !e.art.is_empty() {
                let _ = art::fetch(&store, &e.art, art::THUMB);
            }
            if let Ok(ch) = net::bytes(&e.chapter_url, 2 << 20).and_then(|b| timeline::chapters(&b))
            {
                storage::save(
                    &store.path(&format!("ch.{:016x}", id(&e.chapter_url))),
                    &ch,
                    2 << 20,
                )
                .unwrap();
                if let Some(c) = ch.get(2).filter(|c| !c.art.is_empty()) {
                    let _ = art::fetch(&store, &c.art, art::FULL);
                }
                chapters += ch.len();
            }
        }
        if let Some((ep, resource)) = s
            .episodes
            .iter()
            .filter_map(|e| {
                e.transcripts
                    .iter()
                    .find(|r| r.kind == "text/vtt")
                    .map(|r| (e, r))
            })
            .min_by_key(|(e, _)| e.title != "LEGO")
        {
            if !ep.art.is_empty() {
                let _ = art::fetch(&store, &ep.art, art::THUMB);
            }
            if let Ok(cues) = net::bytes(&resource.url, 6 << 20)
                .and_then(|b| timeline::transcript(&b, &resource.kind))
            {
                transcripts += cues.len();
                storage::save(
                    &store.path(&format!("tx.{:016x}", id(&resource.url))),
                    &cues,
                    8 << 20,
                )
                .unwrap();
            }
        }
        for e in s.latest().take(if i < 2 { 3 } else { 1 }) {
            if !e.art.is_empty() {
                let _ = art::fetch(&store, &e.art, art::THUMB);
            }
        }
        println!("{} cached {} items", s.info.title, s.episodes.len());
    }
    println!("{covers} covers, {parsed} archives, {chapters} chapter markers, {transcripts} cues");
    assert!(covers >= 12 && parsed >= 10 && chapters > 0 && transcripts > 0)
}

#[test]
fn keyless_directory_has_no_secret_or_promo_assets() {
    let url = net::search_url("C++ & co", "US");
    assert!(url.contains("term=C%2B%2B+%26+co"));
    assert!(!url.contains("key="));
    let result=net::parse_search(br#"{"results":[{"collectionName":"Upgrade","feedUrl":"http://relay.fm/upgrade/feed","artworkUrl600":"https://example.com/apple.png"},{"trackName":"Other","feedUrl":"https://relay.fm/upgrade/feed"},{"collectionName":"Hidden"}]}"#).unwrap();
    assert_eq!(result.len(), 1);
    assert!(result[0].art.is_empty());
}
#[test]
#[ignore = "live public network"]
fn live_search_and_publishers() {
    let rows = net::search("Acquired", "US").unwrap();
    assert!(rows.iter().any(|r| r.title == "Acquired"));
    for slug in [
        "https://relay.fm/upgrade/feed",
        "https://feeds.transistor.fm/acquired",
    ] {
        let show = net::fetch_feed(slug, "", "").unwrap().unwrap();
        println!(
            "{} {} episodes, chapters {}, transcripts {}, people {}",
            show.info.title,
            show.episodes.len(),
            show.episodes
                .iter()
                .filter(|e| !e.chapter_url.is_empty())
                .count(),
            show.episodes
                .iter()
                .filter(|e| !e.transcripts.is_empty())
                .count(),
            show.details.people.len()
        );
        assert!(show.episodes.len() > 100);
        assert!(show.info.art.starts_with("https://"));
        assert!(show.latest().next().unwrap().duration > 0);
    }
}
#[test]
fn relative_time() {
    assert_eq!(timeline::ms("1:02:23.200"), Some(3743200));
    assert_eq!(timeline::ms("3:05,12"), Some(185120));
    assert_eq!(timeline::ms("NaN"), None);
    assert_eq!(clock(3723400), "1:02:03");
}
