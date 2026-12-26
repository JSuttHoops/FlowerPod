//! No FlowerPod server. Search is a single explicit request to Apple.
//! All feed, media and artwork requests go to the URLs the publisher supplies.
use crate::{feed, model::*};
use std::{
    io::{self, BufReader, Read},
    sync::OnceLock,
    time::Duration,
};
use ureq::{http::Response, Agent, Body};
use url::{Host, Url};

pub type Stream = Box<dyn Read + Send + Sync>;

/// Upgrade legacy HTTP links without ever sending a cleartext request.
pub fn secure(s: &str) -> Option<String> {
    let s = s.trim();
    if s.len() > 8192 || s.chars().any(char::is_control) {
        return None;
    }
    let mut u = Url::parse(s).ok()?;
    if u.scheme() == "http" {
        u.set_scheme("https").ok()?;
    }
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() {
        return None;
    }
    match u.host()? {
        Host::Domain(d)
            if !d.contains('.') || d.ends_with(".localhost") || d.ends_with(".local") =>
        {
            return None
        }
        Host::Ipv4(ip)
            if ip.is_private()
                || ip.is_link_local()
                || ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast() =>
        {
            return None
        }
        Host::Ipv6(ip)
            if ip.is_loopback()
                || ip.is_unicast_link_local()
                || ip.is_unique_local()
                || ip.is_unspecified()
                || ip.to_ipv4().is_some() =>
        {
            return None
        }
        _ => {}
    }
    u.set_fragment(None);
    Some(u.to_string())
}
/// A pasted address or token-bearing feed must never become a search query.
pub fn looks_like_feed(s: &str) -> bool {
    let s = s.trim();
    s.contains("://")
        || s.contains('/')
        || s.contains('@')
        || s.contains('?') && s.contains('=')
        || !s.contains(char::is_whitespace)
            && s.split_once('.')
                .is_some_and(|(a, b)| !a.is_empty() && b.chars().any(char::is_alphabetic))
}
pub fn entered(s: &str) -> Option<String> {
    let s = s.trim();
    if s.contains(char::is_whitespace) {
        return None;
    }
    if s.contains("://") {
        secure(s)
    } else {
        secure(&format!("https://{s}"))
    }
}
fn client() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        // Match the VioletOS SDK provider available on the static ARM64 target.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        Agent::config_builder()
            .user_agent(concat!(
                "FlowerPod/",
                env!("CARGO_PKG_VERSION"),
                " (VioletOS)"
            ))
            .https_only(true)
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .proxy(None)
            .max_response_header_size(96 * 1024)
            .max_idle_connections(5)
            .max_idle_connections_per_host(2)
            .timeout_connect(Some(Duration::from_secs(12)))
            .timeout_per_read(Some(Duration::from_secs(18)))
            .timeout_per_write(Some(Duration::from_secs(12)))
            .timeout_recv_response(Some(Duration::from_secs(24)))
            .build()
            .into()
    })
}
fn bad_address() -> io::Error {
    io::Error::other("Use a public HTTPS feed address.")
}
fn error_code(code: u16) -> io::Error {
    io::Error::other(match code {
        401 | 403 => "The publisher refused this request.".to_owned(),
        404 => "The publisher could not find that file.".to_owned(),
        429 => "Too many requests. Try again in a minute.".to_owned(),
        _ => format!("The server returned HTTP {code}."),
    })
}
fn get(address: &str, headers: &[(&str, &str)]) -> io::Result<(String, Response<Body>)> {
    request(address, headers, false)
}
pub fn file_size(address: &str) -> Option<u64> {
    let (_, r) = request(address, &[("Accept-Encoding", "identity")], true).ok()?;
    let bytes = header(&r, "content-length").parse().ok()?;
    (r.status() == 200 && bytes > 0).then_some(bytes)
}
fn request(
    address: &str,
    headers: &[(&str, &str)],
    head: bool,
) -> io::Result<(String, Response<Body>)> {
    let mut url = secure(address).ok_or_else(bad_address)?;
    for _ in 0..=12 {
        let mut req = if head {
            client().head(&url)
        } else {
            client().get(&url)
        };
        for &(name, v) in headers {
            if !v.is_empty() && v.len() <= 1024 && v.bytes().all(|b| (32..=126).contains(&b)) {
                req = req.header(name, v)
            }
        }
        // Never log URLs or private query strings.
        let r = req
            .call()
            .map_err(|_| io::Error::other("Cannot reach the server. Check network access."))?;
        match r.status().as_u16() {
            200 | 206 | 304 => return Ok((url, r)),
            301 | 302 | 303 | 307 | 308 => {
                let dest = r
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(bad_address)?;
                let next = Url::parse(&url)
                    .and_then(|u| u.join(dest))
                    .map_err(|_| bad_address())?;
                url = secure(next.as_str()).ok_or_else(bad_address)?;
            }
            n => return Err(error_code(n)),
        }
    }
    Err(io::Error::other("The publisher redirected too many times."))
}
fn header<'a>(r: &'a Response<Body>, name: &str) -> &'a str {
    r.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}
pub fn bounded(read: impl Read, n: usize) -> io::Result<Vec<u8>> {
    let mut v = Vec::new();
    read.take(n as u64 + 1).read_to_end(&mut v)?;
    if v.len() > n {
        return Err(io::Error::other("This file exceeds the memory limit."));
    }
    Ok(v)
}
pub fn bytes(url: &str, n: usize) -> io::Result<Vec<u8>> {
    let (_, r) = get(url, &[])?;
    if r.status() != 200 {
        return Err(error_code(r.status().as_u16()));
    }
    bounded(r.into_body().into_reader(), n)
}
pub fn fetch_feed(addr: &str, etag: &str, last: &str) -> io::Result<Option<Show>> {
    let (_, r) = get(
        addr,
        &[
            ("If-None-Match", etag),
            ("If-Modified-Since", last),
            (
                "Accept",
                "application/rss+xml, application/atom+xml, application/xml, text/xml, */*",
            ),
        ],
    )?;
    if r.status() == 304 {
        return Ok(None);
    }
    if r.status() != 200 {
        return Err(error_code(r.status().as_u16()));
    }
    let validator = limit(header(&r, "etag"), 512);
    let modified = limit(header(&r, "last-modified"), 128);
    let body = r.into_body().into_reader().take(20 << 20);
    let mut show = feed::parse(BufReader::with_capacity(32768, body), addr)?;
    show.etag = validator;
    show.modified = modified;
    Ok(Some(show))
}
pub fn search_url(term: &str, region: &str) -> String {
    let mut u = Url::parse("https://itunes.apple.com/search").unwrap();
    u.query_pairs_mut()
        .append_pair("term", term.trim())
        .append_pair("media", "podcast")
        .append_pair("entity", "podcast")
        .append_pair("country", region)
        .append_pair("limit", "25");
    u.into()
}
pub fn parse_search(data: &[u8]) -> io::Result<Vec<Listing>> {
    let mut out = vec![];
    let v: serde_json::Value = serde_json::from_slice(data)?;
    let rows = v["results"]
        .as_array()
        .ok_or_else(|| io::Error::other("Unknown directory response."))?;
    for item in rows.iter().take(50) {
        let Some(url) = item["feedUrl"].as_str().and_then(secure) else {
            continue;
        };
        let s = |field: &str| item[field].as_str().unwrap_or_default();
        let title = if s("collectionName").is_empty() {
            s("trackName")
        } else {
            s("collectionName")
        };
        if title.is_empty() || out.iter().any(|a: &Listing| a.url == url) {
            continue;
        }
        out.push(Listing {
            title: limit(title, 320),
            url,
            author: limit(s("artistName"), 224),
            topics: vec![s("primaryGenreName").into()],
            art: String::new(),
        })
    }
    Ok(out)
}
pub fn search(term: &str, region: &str) -> io::Result<Vec<Listing>> {
    parse_search(&bytes(&search_url(term, region), 2 << 20)?)
}

pub struct OpenMedia {
    pub body: Stream,
    pub total: Option<u64>,
    pub validator: String,
    pub final_url: String,
    pub seekable: bool,
}
pub fn parse_range(s: &str, offset: u64) -> Option<u64> {
    let (r, n) = s.strip_prefix("bytes ")?.split_once('/')?;
    let (first, last) = r.split_once('-')?;
    let n = n.parse::<u64>().ok()?;
    let last = last.parse::<u64>().ok()?;
    (first.parse::<u64>().ok()? == offset && offset <= last && last < n).then_some(n)
}
pub fn open_media(
    addr: &str,
    offset: u64,
    validator: &str,
    expected: Option<u64>,
) -> io::Result<OpenMedia> {
    let range = if offset == 0 {
        String::new()
    } else {
        format!("bytes={offset}-")
    };
    let (final_url, r) = get(
        addr,
        &[
            ("Accept-Encoding", "identity"),
            ("Range", &range),
            ("If-Range", if offset > 0 { validator } else { "" }),
        ],
    )?;
    let fail = || io::Error::other("This stream changed or does not support seeking.");
    let total = match r.status().as_u16() {
        200 if offset == 0 => header(&r, "content-length").parse().ok(),
        206 => Some(parse_range(header(&r, "content-range"), offset).ok_or_else(fail)?),
        _ => return Err(fail()),
    };
    if total == Some(0) || expected.is_some_and(|_| expected != total) {
        return Err(fail());
    }
    let etag = header(&r, "etag");
    let current = if etag.starts_with('"') {
        etag
    } else {
        header(&r, "last-modified")
    };
    if !validator.is_empty() && !current.is_empty() && validator != current {
        return Err(fail());
    }
    let seekable = total.is_some() && !header(&r, "accept-ranges").eq_ignore_ascii_case("none");
    Ok(OpenMedia {
        final_url,
        validator: limit(current, 500),
        total,
        seekable,
        body: Box::new(r.into_body().into_reader()),
    })
}
