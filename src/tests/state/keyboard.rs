use super::*;

#[test]
fn word_replacement_invalidates_old_results_without_querying_the_directory() {
    let mut a = App::open(store("words")).unwrap();
    a.act(A::Skip);
    a.act(A::Search);
    a.search.query = "tech pod".into();
    a.search.submitted = a.search.query.clone();
    a.search.error = "Previous error".into();
    a.search
        .results
        .push(Listing::at("https://example.org", "Old result"));
    a.search.busy = true;
    a.nav.y = 124;
    a.edit_input(|text, max| {
        assert_eq!(max, 320);
        assert_eq!(text, "tech pod");
        text.replace_range(5.., "podcasts ");
        true
    });
    assert_eq!(a.input(), "tech podcasts ");
    assert_eq!(a.nav.y, 0);
    assert!(!a.search.busy && a.search.submitted.is_empty());
    assert!(a.search.error.is_empty() && a.search.results.is_empty());
    assert!(a.keyboard);
    a.act(A::Go(Page::SearchFeed));
    a.edit_input(|text, max| {
        assert_eq!(max, 4096);
        assert!(text.is_empty());
        text.push_str("https://example.org/a+b?key=A%20B&x=1");
        true
    });
    assert_eq!(a.input(), "https://example.org/a+b?key=A%20B&x=1");
    assert!(!a.search.busy && a.search.submitted.is_empty());
    assert!(!a.startup_pending());
}

#[test]
fn search_filters_keep_separate_text_and_count_utf8_bytes() {
    let mut a = App::open(store("input")).unwrap();
    a.act(A::Skip);
    a.act(A::Search);
    a.search.query = "a".repeat(319);
    a.act(A::Key('é'));
    assert_eq!(a.input().len(), 319);
    a.act(A::Erase);
    a.act(A::Key('é'));
    assert_eq!(a.input().len(), 320);
    let show = archive("filters", 1);
    let key = show.key(&show.episodes[0]);
    a.catalog.shows.insert(show.id(), show.into());
    a.go(Page::Show(key.show));
    a.edit_input(|text, _| {
        text.push_str("Århus");
        true
    });
    a.reading = Some(app::Reading {
        key,
        source: String::new(),
        cues: vec![],
        heights: Default::default(),
        busy: false,
        follow: false,
        find: true,
        query: String::new(),
        error: String::new(),
    });
    a.go(Page::Reader(key));
    a.edit_input(|text, _| {
        text.push_str("chapter");
        true
    });
    assert_eq!(a.input(), "chapter");
    assert_eq!(a.archive.filter, "Århus");
    assert_eq!(a.search.query.len(), 320);
    a.blocked = true;
    a.edit_input(|_, _| panic!("Cannot edit while restoring storage"));
}
