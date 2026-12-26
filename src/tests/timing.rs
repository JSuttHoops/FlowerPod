use super::*;
use crate::timeline::{active, cue_at, transcript};

#[test]
fn external_chapters_handle_art_only_markers_without_false_toc_entries() {
    let data = br#"{"chapters":[
      {"startTime":7,"title":"After","endTime":20},
      {"startTime":0,"title":"Before","url":"https://example.org/before"},
      {"startTime":2.15,"toc":false,"img":"https://example.org/different.png"},
      {"startTime":0,"img":"https://example.org/first.png"},
      {"startTime":-1,"title":"bad"},{"startTime":4,"endTime":2}
    ]}"#;
    let chapters = timeline::chapters(data).unwrap();
    assert_eq!(chapters.len(), 3);
    assert_eq!(chapters[0].title, "Before");
    assert!(chapters[0].art.ends_with("first.png"));
    assert_eq!(active(&chapters, 2150, false), Some(0));
    assert_eq!(active(&chapters, 2150, true), Some(1));
    assert_eq!(active(&chapters, 7020, false), Some(2));
    assert_eq!(active(&chapters, 20000, false), None);
}
#[test]
fn a_caption_stops_highlighting_in_gaps() {
    let c=transcript(b"WEBVTT\r\n\r\nIntro\r\n00:00.400 --> 00:03.200 align:start\r\n<v Jae>First &amp; second.</v>\r\n\r\n00:05.000 --> 00:07.000\r\nSam: Last line","text/vtt").unwrap();
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].person, "Jae");
    assert_eq!(c[0].words, "First & second.");
    assert_eq!(c[1].person, "Sam");
    assert_eq!(cue_at(&c, 399), None);
    assert_eq!(cue_at(&c, 400), Some(0));
    assert_eq!(cue_at(&c, 3200), None);
    assert_eq!(cue_at(&c, 6000), Some(1));
    assert_eq!(cue_at(&c, 7000), None);
}
#[test]
fn supports_timed_json_srt_and_untimed_fallback() {
    let c=transcript(br#"{"segments":[{"startTime":9.9,"endTime":13.5,"body":"Later","speaker":"A"},{"start":0,"text":"First","speakerName":"B"}]}"#,"application/json").unwrap();
    assert_eq!(c[0].words, "First");
    assert_eq!(c[1].start, Some(9900));
    let c = transcript(
        b"1\n00:00:00,320 --> 00:00:02,800\nLine one\nline two",
        "application/x-subrip",
    )
    .unwrap();
    assert_eq!(c[0].start, Some(320));
    assert_eq!(c[0].words, "Line one line two");
    let c = transcript(b"<p>Word</p><p>Next</p>", "text/html").unwrap();
    assert_eq!(c.len(), 2);
    assert_eq!(cue_at(&c, 400), None);
    let c = transcript(b"[00:15] After a break\n[01:15] Returns", "text/plain").unwrap();
    assert_eq!(c[0].start, Some(15000));
    assert_eq!(c[1].words, "Returns");
    assert!(transcript(b"{bad}", "application/json").is_err());
    let long = "word ".repeat(600);
    let c = transcript(long.as_bytes(), "text/plain").unwrap();
    assert_eq!(
        c.iter()
            .map(|r| r.words.split_whitespace().count())
            .sum::<usize>(),
        600
    )
}
#[test]
fn embedded_id3v23_and_v24_chapters_are_bounded() {
    let frame = |name: &[u8], body: &[u8]| {
        assert!(body.len() < 128);
        [name, &(body.len() as u32).to_be_bytes(), &[0, 0], body].concat()
    };
    let mut payload = b"one\0".to_vec();
    payload.extend(1234u32.to_be_bytes());
    payload.extend(8765u32.to_be_bytes());
    payload.extend([255; 8]);
    payload.extend(frame(b"TIT2", b"\x03An opening"));
    payload.extend(frame(b"WXXX", b"\x03\0https://example.org/extra\0"));
    let data = frame(b"CHAP", &payload);
    for version in [3, 4] {
        let mut bytes = b"ID3".to_vec();
        bytes.extend([version, 0, 0, 0, 0, 0, data.len() as u8]);
        bytes.extend(&data);
        let v = timeline::id3(&bytes);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].title, "An opening");
        assert_eq!(v[0].start, 1234);
        assert_eq!(v[0].end, Some(8765));
        assert!(v[0].link.ends_with("extra"));
        for n in 0..bytes.len() {
            assert!(timeline::id3(&bytes[..n]).is_empty())
        }
    }
}
#[test]
fn reject_bad_ranges_and_overlong_responses() {
    assert_eq!(net::parse_range("bytes 3-4/5", 3), Some(5));
    for s in [
        "items 3-4/5",
        "bytes 0-4/5",
        "bytes 3-5/5",
        "bytes 3-2/5",
        "bytes 3-4/*",
    ] {
        assert!(net::parse_range(s, 3).is_none())
    }
    assert!(net::bounded(&b"1234"[..], 3).is_err());
    assert_eq!(net::bounded(&b"1234"[..], 4).unwrap(), b"1234");
}
#[test]
fn invalid_artwork_is_nonfatal() {
    for b in [
        &b"GIF89a"[..],
        b"\xff\xd8",
        b"not image data",
        b"RIFF",
        b"\x89PNG",
    ] {
        assert!(art::decode(b, 200).is_err())
    }
}
