//! RSS 2.0, Atom and Podcasting 2.0. Only one item's XML tree is live at
//! any time. Resolve by namespace URI, including feeds with a custom prefix.
use crate::{
    model::*,
    net::secure,
    timeline::{ms, normalize},
};
use quick_xml::{
    events::{BytesStart, Event},
    name::ResolveResult,
    NsReader,
};
use std::collections::HashSet;
use std::io::{self, BufRead};

#[derive(Default)]
struct Node {
    tag: String,
    text: String,
    attrs: Vec<(String, String)>,
    children: Vec<Node>,
}
impl Node {
    fn read(tag: String, b: &BytesStart<'_>, decoder: quick_xml::encoding::Decoder) -> Self {
        let mut n = Node {
            tag,
            ..Default::default()
        };
        for a in b.attributes().take(64).flatten() {
            let name = String::from_utf8_lossy(a.key.as_ref()).to_ascii_lowercase();
            if let Ok(v) = a.decode_and_unescape_value(decoder) {
                n.attrs.push((name, limit(&v, 8192)))
            }
        }
        n
    }
    fn a(&self, k: &str) -> &str {
        self.attrs
            .iter()
            .find(|(name, _)| name == k)
            .map(|(_, v)| v.trim())
            .unwrap_or("")
    }
    fn t(&self) -> &str {
        self.text.trim()
    }
    fn named<'a>(&'a self, k: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |v| v.tag == k)
    }
    fn first(&self, keys: &[&str]) -> &str {
        keys.iter()
            .find_map(|k| {
                self.children
                    .iter()
                    .find(|v| v.tag == *k && !v.t().is_empty())
                    .map(Node::t)
            })
            .unwrap_or("")
    }
    fn child(&self, k: &str) -> Option<&Node> {
        self.children.iter().find(|v| v.tag == k)
    }
    fn push(&mut self, s: &str) {
        if self.text.len() < 65536 {
            self.text
                .push_str(&s[..s.floor_char_boundary((65536 - self.text.len()).min(s.len()))]);
        }
    }
}

fn tag(ns: ResolveResult<'_>, raw: &[u8]) -> String {
    let name = String::from_utf8_lossy(raw).to_ascii_lowercase();
    let local = name.rsplit(':').next().unwrap_or("");
    let ResolveResult::Bound(uri) = ns else {
        return name;
    };
    let uri = String::from_utf8_lossy(uri.as_ref()).to_ascii_lowercase();
    let p = if uri.contains("podcastindex.org/namespace")
        || uri.contains("podcast-namespace")
        || uri.contains("podcasting2.org/namespace")
    {
        "podcast"
    } else if uri.contains("itunes.com/dtds/podcast") {
        "itunes"
    } else if uri.contains("w3.org/2005/atom") {
        "atom"
    } else if uri.contains("podlove.org/simple-chapters") {
        "psc"
    } else if uri.contains("modules/content") {
        "content"
    } else if uri.contains("search.yahoo.com/mrss") {
        "media"
    } else {
        return name;
    };
    format!("{p}:{local}")
}
pub fn plain(s: &str, n: usize) -> String {
    let mut stripped = String::new();
    let mut inside = false;
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '<' if chars
                .peek()
                .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) =>
            {
                inside = true
            }
            '>' if inside => {
                inside = false;
                stripped.push(' ')
            }
            _ if !inside => stripped.push(ch),
            _ => (),
        }
        if stripped.len() > n * 3 {
            break;
        }
    }
    let decoded = html_escape::decode_html_entities(&stripped);
    limit(&decoded.split_whitespace().collect::<Vec<_>>().join(" "), n)
}
fn safe(s: &str) -> String {
    secure(s).unwrap_or_default()
}
fn url(n: &Node) -> String {
    safe(choose(n.a("url"), n.a("href")))
}
fn choose<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.is_empty() {
        b
    } else {
        a
    }
}
fn time(s: &str) -> i64 {
    use chrono::DateTime;
    DateTime::parse_from_rfc2822(s)
        .or_else(|_| DateTime::parse_from_rfc3339(s))
        .map(|t| t.timestamp())
        .unwrap_or_default()
}
fn resource(n: &Node) -> Resource {
    Resource {
        url: url(n),
        kind: n.a("type").to_ascii_lowercase(),
        lang: n.a("language").into(),
        label: limit(choose(n.a("title"), choose(n.a("rel"), n.t())), 320),
    }
}
fn related(n: &Node, source: &str) -> Related {
    Related {
        url: safe(n.a("feedurl")),
        feed_guid: limit(n.a("feedguid"), 128),
        title: limit(choose(n.a("title"), n.t()), 240),
        item_guid: limit(n.a("itemguid"), 512),
        medium: limit(n.a("medium"), 50),
        source: source.into(),
    }
}
fn for_art(n: &Node) -> bool {
    let purposes = n.a("purpose");
    (purposes.is_empty()
        || purposes.split_ascii_whitespace().any(|p| {
            ["artwork", "canvas", "portrait", "cover", "album"]
                .iter()
                .any(|k| p.eq_ignore_ascii_case(k))
        }))
        && !n.a("type").to_ascii_lowercase().starts_with("video/")
}
fn portrait(n: &Node) -> bool {
    let aspect = n.a("aspect-ratio");
    aspect
        .split_once(['/', ':'])
        .and_then(|(x, y)| Some((x.parse::<u32>().ok()?, y.parse::<u32>().ok()?)))
        .is_some_and(|(x, y)| y > x && x > 0)
        || n.a("purpose").eq_ignore_ascii_case("portrait")
}
fn image(n: &Node) -> String {
    let mut choice = String::new();
    for el in &n.children {
        let src = match el.tag.as_str() {
            "podcast:image"
                if for_art(el)
                    && !portrait(el)
                    && matches!(el.a("aspect-ratio"), "" | "1/1" | "1:1") =>
            {
                url(el)
            }
            "itunes:image" | "media:thumbnail" => url(el),
            "atom:logo" | "atom:icon" => safe(el.t()),
            "image" => safe(el.first(&["url"])),
            "podcast:images" => el
                .a("srcset")
                .split(',')
                .filter_map(|s| s.split_whitespace().next().and_then(secure))
                .next()
                .unwrap_or_default(),
            _ => String::new(),
        };
        if !src.is_empty() {
            if el.tag == "itunes:image" {
                return src;
            }
            if choice.is_empty() {
                choice = src
            }
        }
    }
    choice
}
fn details(n: &Node, show: bool) -> Details {
    let mut d = Details {
        site: safe(n.first(&["link"])),
        ..Default::default()
    };
    let desc = n.first(&[
        "content:encoded",
        "atom:content",
        "description",
        "itunes:summary",
        "atom:summary",
        "atom:subtitle",
    ]);
    d.description = plain(desc, if show { 8192 } else { 12288 });
    for c in &n.children {
        let t = c.t();
        match c.tag.as_str() {
            "atom:link" if matches!(c.a("rel"), "" | "alternate") => d.site = url(c),
            "podcast:person" => d.credit(Person {
                name: plain(t, 200),
                role: limit(c.a("role"), 100),
                group: limit(c.a("group"), 100),
                image: safe(c.a("img")),
                href: safe(c.a("href")),
            }),
            "podcast:image" if for_art(c) && portrait(c) && d.portrait.is_empty() => {
                d.portrait = url(c)
            }
            "podcast:publisher" | "podcast:podroll" => {
                let label = if c.tag == "podcast:publisher" {
                    "Publisher"
                } else {
                    "Podroll"
                };
                for r in c
                    .named("podcast:remoteitem")
                    .take(200usize.saturating_sub(d.related.len()).min(80))
                {
                    d.related.push(related(r, label))
                }
            }
            "podcast:remoteitem" if d.related.len() < 200 => d.related.push(related(c, "Catalog")),
            "podcast:license" => {
                d.field("License", t);
                if !url(c).is_empty() {
                    d.links.push(resource(c))
                }
            }
            "podcast:contentlink" | "podcast:socialinteract" if d.links.len() < 64 => {
                let mut r = resource(c);
                if r.label.is_empty() {
                    r.label = choose(c.a("protocol"), "Related link").into()
                }
                if r.url.is_empty() {
                    r.url = safe(c.a("uri"))
                }
                if !r.url.is_empty() {
                    d.links.push(r)
                }
            }
            "podcast:location" => {
                d.field("Location", t);
                d.field("Coordinates", c.a("geo"));
                d.field("Place", c.a("osm"));
            }
            "podcast:medium" => d.field("Medium", t),
            "podcast:txt" if c.a("purpose") == "ai-content" => d.field("AI content", t),
            "podcast:txt" if c.a("purpose") == "release" => d.field("Release", t),
            "podcast:txt" if c.a("purpose").is_empty() => d.field("Publisher note", t),
            "podcast:block" => d.field(
                "Listing block",
                &format!("{} · {}", choose(c.a("id"), "All platforms"), t),
            ),
            "podcast:podping" if c.a("usespodping") == "true" => {
                d.field("Updates", "Podping announced")
            }
            "podcast:updatefrequency" => {
                d.field("Schedule", t);
                d.field("Next release", c.a("dtstart"));
                d.field("Recurrence", c.a("rrule"))
            }
            "podcast:locked" => d.field("Transfer lock", t),
            "language" => d.field("Language", t),
            "copyright" | "atom:rights" => d.field("Copyright", t),
            "itunes:author" if !show => d.field("By", t),
            "itunes:explicit" if matches!(t, "true" | "yes" | "explicit") => {
                d.field("Content", "Explicit")
            }
            _ => (),
        }
    }
    d
}
fn media(n: &Node, source: &str) -> Media {
    let integrity = n
        .child("podcast:integrity")
        .map(|hash| (hash.a("type").to_owned(), hash.a("value").to_owned()));
    Media {
        url: source.into(),
        mime: n.a("type").to_ascii_lowercase(),
        bytes: n.a("length").parse().unwrap_or_default(),
        label: limit(n.a("title"), 128),
        bitrate: n.a("bitrate").parse().unwrap_or_default(),
        language: limit(n.a("lang"), 64),
        integrity,
    }
}
fn process_media(n: &Node, e: &mut Episode) {
    let mut alternate = vec![];
    for c in &n.children {
        match c.tag.as_str() {
            "enclosure" | "media:content" | "atom:link"
                if c.tag != "atom:link" || c.a("rel") == "enclosure" =>
            {
                let m = media(c, &url(c));
                if !m.url.is_empty() && e.media.len() < 16 {
                    e.media.push(m)
                }
            }
            "podcast:alternateenclosure" => {
                let mut preferred = c.a("default").eq_ignore_ascii_case("true");
                for source in c.named("podcast:source").take(16) {
                    if alternate.len() >= 32 || e.media.len() >= 16 {
                        break;
                    }
                    if let Some(s) = secure(source.a("uri")) {
                        let mut m = media(c, &s);
                        if !source.a("contenttype").is_empty() {
                            m.mime = source.a("contenttype").to_ascii_lowercase()
                        }
                        if preferred && m.playable() {
                            e.media.insert(0, m);
                            preferred = false
                        } else {
                            alternate.push(m)
                        }
                    }
                }
            }
            "podcast:chapters" => e.chapter_url = url(c),
            "podcast:transcript" if e.transcripts.len() < 32 => {
                let t = resource(c);
                if !t.url.is_empty() {
                    e.transcripts.push(t)
                }
            }
            "psc:chapters" => {
                for marker in c.named("psc:chapter").take(2000) {
                    if let Some(start) = ms(marker.a("start")) {
                        e.chapters.push(Chapter {
                            start,
                            title: limit(marker.a("title"), 512),
                            link: safe(marker.a("href")),
                            art: safe(marker.a("image")),
                            ..Default::default()
                        })
                    }
                }
            }
            "podcast:soundbite" if e.soundbites.len() < 64 => {
                if let (Some(start), Some(duration)) = (ms(c.a("starttime")), ms(c.a("duration"))) {
                    if duration > 0 {
                        e.soundbites.push(Chapter {
                            start,
                            end: Some(start + duration),
                            title: plain(t_or(c, "Soundbite"), 240),
                            ..Default::default()
                        })
                    }
                }
            }
            _ => (),
        }
    }
    e.media.extend(alternate);
    let mut seen = HashSet::new();
    e.media.retain(|m| seen.insert(m.url.clone()));
    normalize(&mut e.chapters);
    e.transcripts.sort_by_key(|t| match t.kind.as_str() {
        "text/vtt" => 0,
        "application/json" => 1,
        "application/srt" | "application/x-subrip" => 2,
        "text/plain" => 3,
        _ => 4,
    });
}
fn t_or<'a>(n: &'a Node, other: &'a str) -> &'a str {
    choose(n.t(), other)
}
fn episode(n: &Node) -> Option<Episode> {
    let mut e = Episode {
        title: plain(n.first(&["title", "itunes:title", "atom:title"]), 640),
        summary: plain(
            n.first(&[
                "itunes:summary",
                "description",
                "itunes:subtitle",
                "atom:summary",
            ]),
            1500,
        ),
        guid: limit(n.first(&["guid", "atom:id"]), 2048),
        published: time(n.first(&["pubdate", "atom:published", "atom:updated", "dc:date"])),
        duration: ms(n.first(&["itunes:duration", "duration"])).unwrap_or(0),
        art: image(n),
        details: details(n, false),
        season: limit(n.first(&["podcast:season", "itunes:season"]), 32),
        number: limit(n.first(&["podcast:episode", "itunes:episode"]), 40),
        explicit: matches!(n.first(&["itunes:explicit"]), "yes" | "true" | "explicit"),
        ..Default::default()
    };
    if e.summary == e.details.description {
        e.details.description.clear()
    }
    if let Some(season) = n.child("podcast:season") {
        e.details.field("Season", season.a("name"))
    }
    if let Some(number) = n.child("podcast:episode") {
        e.details.field("Episode", number.a("display"))
    }
    let kind = n.first(&["itunes:episodetype"]);
    e.kind = match kind {
        "trailer" => "Trailer",
        "bonus" => "Bonus",
        _ => "",
    }
    .into();
    if n.tag == "podcast:liveitem" {
        e.published = time(n.a("start"));
        e.kind = match n.a("status") {
            "live" => "Live",
            "pending" => "Scheduled",
            _ => "Replay",
        }
        .into();
        e.details.field("Starts", n.a("start"));
        e.details.field("Ends", n.a("end"));
    }
    process_media(n, &mut e);
    if e.guid.is_empty() {
        e.guid = choose(
            &e.details.site,
            e.media.first().map(|m| m.url.as_str()).unwrap_or_default(),
        )
        .into()
    }
    if e.guid.is_empty() {
        return None;
    }
    if e.title.is_empty() {
        e.title = choose(&e.summary, "Episode").chars().take(100).collect()
    }
    e.id = id(&e.guid);
    Some(e)
}
fn channel(n: &Node, s: &mut Show) {
    s.info.title = plain(n.first(&["title", "atom:title"]), 384);
    s.info.author = plain(n.first(&["itunes:author", "author", "dc:creator"]), 256);
    if s.info.author.is_empty() {
        s.info.author = n
            .child("atom:author")
            .map(|a| plain(a.first(&["atom:name"]), 192))
            .unwrap_or_default()
    }
    s.info.art = image(n);
    s.info.topics = n
        .named("itunes:category")
        .take(10)
        .map(|n| limit(n.a("text"), 80))
        .collect();
    s.guid = limit(n.first(&["podcast:guid"]), 128);
    s.medium = limit(n.first(&["podcast:medium"]), 64);
    s.details = details(n, true);
    for trailer in n.named("podcast:trailer").take(16) {
        let source = url(trailer);
        if !source.is_empty() {
            s.episodes.push(Episode {
                id: id(&source),
                guid: source.clone(),
                title: plain(t_or(trailer, "Trailer"), 240),
                kind: "Trailer".into(),
                published: time(trailer.a("pubdate")),
                media: vec![media(trailer, &source)],
                ..Default::default()
            });
        }
    }
}

fn bad() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "This address did not return a readable podcast feed.",
    )
}
pub fn parse(input: impl BufRead, address: &str) -> io::Result<Show> {
    let mut reader = NsReader::from_reader(input);
    reader.config_mut().expand_empty_elements = true;
    let mut buf = Vec::with_capacity(4096);
    let mut s = Show {
        info: Listing::at(address, ""),
        checked: now(),
        ..Default::default()
    };
    let mut stack: Vec<Node> = Vec::new();
    let mut seen = HashSet::new();
    let mut count = 0;
    let mut root = false;
    let mut channel_found = false;
    loop {
        buf.clear();
        let decoder = reader.decoder();
        let (ns, event) = reader
            .read_resolved_event_into(&mut buf)
            .map_err(|_| bad())?;
        match event {
            Event::Start(b) => {
                count += 1;
                if stack.len() > 48 || count > 320_000 {
                    return Err(bad());
                }
                let name = tag(ns, b.name().as_ref());
                if stack.is_empty() {
                    if root || !matches!(name.as_str(), "rss" | "atom:feed" | "feed" | "rdf:rdf") {
                        return Err(bad());
                    }
                    root = true;
                }
                stack.push(Node::read(name, &b, decoder));
            }
            Event::Text(b) => {
                if let Some(n) = stack.last_mut() {
                    n.push(&b.decode().map_err(|_| bad())?)
                }
            }
            Event::CData(b) => {
                if let Some(n) = stack.last_mut() {
                    n.push(&b.decode().map_err(|_| bad())?)
                }
            }
            Event::GeneralRef(b) => {
                if let Some(n) = stack.last_mut() {
                    n.push(&html_escape::decode_html_entities(&format!(
                        "&{};",
                        String::from_utf8_lossy(&b)
                    )))
                }
            }
            Event::End(_) => {
                let n = stack.pop().ok_or_else(bad)?;
                if matches!(n.tag.as_str(), "item" | "atom:entry" | "podcast:liveitem")
                    && stack.len() <= 2
                {
                    if s.episodes.len() < 5000 {
                        if let Some(e) = episode(&n) {
                            if seen.insert(e.id) {
                                s.episodes.push(e)
                            }
                        }
                    }
                } else if matches!(n.tag.as_str(), "channel" | "atom:feed" | "feed")
                    && stack.len() <= 1
                {
                    if channel_found {
                        return Err(bad());
                    }
                    channel_found = true;
                    channel(&n, &mut s);
                } else if let Some(parent) = stack.last_mut() {
                    if !n.text.is_empty()
                        && matches!(
                            parent.tag.as_str(),
                            "description"
                                | "atom:content"
                                | "atom:summary"
                                | "atom:title"
                                | "content:encoded"
                                | "title"
                        )
                    {
                        parent.push(" ");
                        parent.push(&n.text);
                    }
                    if parent.children.len() < 4096 {
                        parent.children.push(n)
                    }
                }
            }
            Event::DocType(_) => return Err(bad()),
            Event::Eof => break,
            _ => (),
        }
    }
    if !stack.is_empty() || !channel_found || s.info.title.is_empty() {
        return Err(bad());
    }
    let mut distinct = HashSet::new();
    s.episodes.retain(|episode| distinct.insert(episode.id));
    s.episodes.sort_by_key(|e| std::cmp::Reverse(e.published));
    Ok(s)
}
