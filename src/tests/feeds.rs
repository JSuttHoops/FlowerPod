use super::*;

fn rss(xml: &str) -> std::io::Result<Show> {
    let feed = format!(
        r#"<rss xmlns:p="https://podcastindex.org/namespace/1.0"
        xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"
        xmlns:chap="http://podlove.org/simple-chapters"><channel>
        <title>Test &amp; Stories</title>{xml}</channel></rss>"#
    );
    feed::parse(feed.as_bytes(), "https://example.org/audio.xml")
}

#[test]
fn reads_publisher_credits_artwork_and_recommendations_from_namespaced_rss() {
    let s=rss(r#"<p:guid>42</p:guid>
        <p:person role="host" group="cast" img="https://example.org/person.jpg">Lin</p:person>
        <p:publisher><p:remoteItem feedGuid="pub" feedUrl="https://example.org/network.xml" title="A network"/></p:publisher>
        <p:podroll><p:remoteItem feedGuid="friend" feedUrl="https://example.org/friend.xml" itemGuid="bonus"/></p:podroll>
        <p:image href="https://example.org/wide" aspect-ratio="16/9" purpose="social"/>
        <p:image href="https://example.org/scene.mp4" type="video/mp4" purpose="canvas" aspect-ratio="9/16"/>
        <p:image href="https://example.org/square.webp" aspect-ratio="1/1" purpose="artwork"/>
        <p:image href="https://example.org/tall.jpg" aspect-ratio="9/16" purpose="artwork canvas"/>
        <p:medium>podcast</p:medium><p:updateFrequency rrule="FREQ=WEEKLY">Friday</p:updateFrequency>
        <p:location geo="geo:0,0">Near here</p:location><p:license>CC-BY</p:license>
        <p:locked>yes</p:locked><p:txt purpose="ai-content">true</p:txt>
        <p:txt purpose="verify">hidden-code</p:txt><p:podping usesPodping="true"/>
        <p:block id="example">yes</p:block>
        <p:funding url="https://example.org/pay">Donate</p:funding>
        <p:chat server="example.org"/><p:value type="lightning"/>
        <p:trailer url="https://example.org/welcome.mp3" type="audio/mpeg">Preview</p:trailer>"#).unwrap();
    assert_eq!(s.info.title, "Test & Stories");
    assert!(s.info.art.ends_with("square.webp"));
    assert!(s.details.portrait.ends_with("tall.jpg"));
    assert_eq!(s.details.people[0].role, "host");
    assert_eq!(s.details.related.len(), 2);
    assert_eq!(s.details.related[1].item_guid, "bonus");
    for key in [
        "Location",
        "Coordinates",
        "License",
        "Transfer lock",
        "AI content",
        "Schedule",
        "Recurrence",
        "Updates",
        "Listing block",
    ] {
        assert!(
            s.details.fields.iter().any(|(name, _)| name == key),
            "{key}"
        )
    }
    assert!(!s.details.fields.iter().any(|(_, v)| v == "hidden-code"));
    assert!(s.details.links.is_empty());
    assert_eq!(s.episodes[0].kind, "Trailer");
    assert_eq!(s.latest().count(), 0);
}

#[test]
fn chooses_playable_alternative_and_normalizes_chapters() {
    let s=rss(r#"<item><guid>episode-one</guid><title>A &amp; B</title>
        <description><![CDATA[<p>Hello &amp; welcome</p>]]></description>
        <pubDate>Fri, 06 Nov 2020 12:00:00 GMT</pubDate><itunes:duration>1:06:05</itunes:duration>
        <enclosure type="video/mp4" url="https://example.org/video.mp4"/>
        <p:alternateEnclosure type="audio/ogg" title="Small" lang="en" bitrate="32000" default="true">
        <p:source uri="https://example.org/sample.opus"/><p:source uri="https://example.org/backup.opus"/>
        <p:integrity type="sri" value="sha256-test"/></p:alternateEnclosure>
        <p:episode display="First">1</p:episode><p:season name="Winter">2</p:season>
        <p:transcript url="https://example.org/tx.html" type="text/html" language="de"/>
        <p:transcript url="https://example.org/tx.vtt" type="text/vtt" language="en"/>
        <p:chapters url="https://example.org/chapters.json" type="application/json+chapters"/>
        <chap:chapters><chap:chapter start="00:43" title="Second" image="https://example.org/second.jpg"/>
        <chap:chapter start="0" title="Start"/></chap:chapters>
        <p:soundbite startTime="32.4" duration="3.6">Listen</p:soundbite>
        <p:person role="guest">Dee</p:person></item>
        <item><title>Repeat</title><guid>episode-one</guid></item>"#).unwrap();
    assert_eq!(s.episodes.len(), 1);
    let e = s.latest().next().unwrap();
    assert_eq!(e.duration, 3_965_000);
    assert_eq!(e.notes(), "Hello & welcome");
    assert_eq!(e.season, "2");
    assert_eq!(e.number, "1");
    assert!(e.playable().unwrap().url.ends_with("sample.opus"));
    assert_eq!(e.media.len(), 3);
    assert!(e.media[0].integrity.is_some());
    assert_eq!(e.credits(&s)[0].name, "Dee");
    assert_eq!(e.transcripts[0].lang, "en");
    assert!(e.chapter_url.ends_with("chapters.json"));
    assert_eq!(e.chapters[0].start, 0);
    assert_eq!(e.chapters[1].start, 43000);
    assert_eq!(e.soundbites[0].end, Some(36000));
}

#[test]
fn live_status_and_trailer_do_not_displace_recordings() {
    let s=rss(r#"<p:liveItem status="pending" start="2026-12-31T14:00:00Z"><guid>1</guid><enclosure url="https://example.net/live.mp3"/></p:liveItem>
        <p:liveItem status="live" start="2026-10-02T14:00:00Z"><guid>2</guid><enclosure url="https://example.net/now.mp3"/></p:liveItem>
        <item><guid>3</guid><itunes:episodeType>trailer</itunes:episodeType><enclosure url="https://example.net/trailer.mp3"/></item>"#).unwrap();
    assert_eq!(s.episodes.len(), 3);
    assert_eq!(s.latest().count(), 1);
    assert_eq!(s.latest().next().unwrap().kind, "Live");
}
#[test]
fn atom_accepts_nested_authors_and_https_enclosures() {
    let raw = br#"<feed xmlns="http://www.w3.org/2005/Atom">
        <title>Audio</title><author><name>Host</name></author><entry>
        <title>Item</title><id>urn:uuid:123</id><updated>2026-01-01T00:00:00Z</updated>
        <link href="https://example.org/a.mp3" rel="enclosure" type="audio/mpeg"/>
        <summary>Summary</summary></entry></feed>"#;
    let s = feed::parse(&raw[..], "https://example.org/feed").unwrap();
    assert_eq!(s.info.author, "Host");
    let e = s.latest().next().unwrap();
    assert_eq!(e.title, "Item");
    assert_eq!(e.notes(), "Summary");
    assert!(e.published > 0);
}
#[test]
fn invalid_feeds_never_replace_a_valid_archive() {
    assert!(rss("<item>").is_err());
    assert!(rss(&"<tag>".repeat(52)).is_err());
    assert!(feed::parse(
        &b"<html><title>Oops</title></html>"[..],
        "https://example.com"
    )
    .is_err());
    assert!(feed::parse(
        &b"<!DOCTYPE rss><rss><channel><title>A</title></channel></rss>"[..],
        "https://example.org"
    )
    .is_err());
    let s = rss(r#"<item><guid>blocked</guid><enclosure url="file:///bad.mp3"/></item>"#).unwrap();
    assert_eq!(s.latest().count(), 0);
}
#[test]
fn hand_entered_urls_stay_out_of_directory_searches() {
    for q in [
        "https://example.org/private?t=x",
        "example.com",
        "www.example.net/p/ab",
        "host.domain?t=1",
        "local/file",
        "email@example.org",
    ] {
        assert!(net::looks_like_feed(q))
    }
    for q in ["Acquired", "news quiz", "podcast 2.0"] {
        assert!(!net::looks_like_feed(q))
    }
    assert_eq!(
        net::entered("example.net/a#t=1").unwrap(),
        "https://example.net/a"
    );
    for addr in [
        "https://127.0.0.1/x",
        "http://[::1]/y",
        "https://10.0.0.1",
        "https://user:pass@example.org/a",
        "javascript:alert(1)",
        "file:///data/test",
    ] {
        assert!(net::secure(addr).is_none())
    }
}
