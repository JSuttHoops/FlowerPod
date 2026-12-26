use super::*;
use crate::offline::{estimate_label, size, Choice, Quality, MAX};

pub fn draw(p: &mut Paint, a: &mut App, k: Key, bottom: i32) {
    let Some((show, e)) = a.catalog.pair(k) else {
        return;
    };
    let Some(selected) = e.media.get(a.choice.source) else {
        return;
    };
    let ms = a.offline_duration(k);
    let limit = bottom - 147;
    let mut y = 217 - a.nav.y;
    p.clip(185, limit);
    p.episode_cover(&mut a.art, show, e, 38, y, 135, 22);
    p.label(&show.info.title, 201, y + 32, 471, 28, MED, LILAC);
    p.paragraph(&e.title, 201, y + 80, 476, 33, BOLD, INK, 2);
    y += 182;
    let main = a.selected_source(k).unwrap_or_default();
    let primary = &e.media[main];
    let original = Quality::Original.estimate(primary, ms);
    for quality in [Quality::Original, Quality::Balanced, Quality::Efficiency] {
        let subtitle = match quality {
            Quality::Original => primary.label_for_download(ms),
            Quality::Balanced => "Opus  ·  64 kbps  ·  Stereo".to_string(),
            Quality::Efficiency => "Opus  ·  32 kbps  ·  Mono".to_string(),
        };
        let subtitle = if quality != Quality::Original
            && quality
                .estimate(primary, ms)
                .zip(original)
                .is_some_and(|(n, o)| n >= o)
        {
            format!(
                "{} kbps  ·  Original takes less space",
                quality.rate() / 1000
            )
        } else {
            subtitle
        };
        let opt = Choice {
            source: main,
            quality,
        };
        let label = if quality == Quality::Original && a.sizing.contains(&id(&primary.url)) {
            "Checking…".to_owned()
        } else {
            estimate_label(quality, primary, ms)
        };
        option(
            p,
            y,
            quality.name(),
            &subtitle,
            &label,
            opt,
            a.choice == opt,
        );
        y += 141;
    }
    if e.media.iter().filter(|m| m.playable()).count() > 1 {
        p.text("Other publisher files", 39, y + 57, 32, BOLD, INK);
        y += 89;
        for (i, m) in e
            .media
            .iter()
            .enumerate()
            .filter(|(i, m)| *i != main && m.playable())
        {
            let name = if m.label.is_empty() {
                "Alternate source"
            } else {
                &m.label
            };
            let opt = Choice {
                source: i,
                quality: Quality::Original,
            };
            option(
                p,
                y,
                name,
                &m.label_for_download(ms),
                &estimate_label(Quality::Original, m, ms),
                opt,
                a.choice == opt,
            );
            y += 141;
        }
    }
    let bytes = a.choice.quality.estimate(selected, ms);
    let too_big = bytes.is_some_and(|b| b > MAX);
    let note = if too_big {
        "This file exceeds the 512 MB limit. Choose a smaller option.".to_owned()
    } else if a.choice.quality == Quality::Original {
        "Keeps the publisher’s file unchanged. Sizes come from the publisher and can vary."
            .to_owned()
    } else {
        match original.zip(bytes){
            Some((o,n)) if o>n=>format!("Saves about {} on this phone. FlowerPod still transfers the full {} during conversion.",size(o-n),size(o)),
            Some(_)=>"The original file is smaller. Choose Original to keep the best available quality.".to_owned(),
            None=>"Your phone converts the audio as it arrives. It still transfers the publisher’s full file.".to_owned()
        }
    };
    y = p.paragraph(
        &note,
        43,
        y + 45,
        627,
        28,
        REG,
        if too_big { WARN } else { SOFT },
        6,
    );
    if ms == 0 {
        y = p.paragraph(
            "The publisher did not provide a duration. Final size will appear in Downloads.",
            43,
            y + 44,
            622,
            26,
            REG,
            DIM,
            4,
        )
    }
    p.c.reset_clip();
    p.c.fill(rect(0, limit, 720, 140), BG);
    p.rule(41, limit);
    if !too_big {
        let mut label = String::from("Download");
        if bytes.is_some() {
            label.push_str("  ·  ");
            label.push_str(&estimate_label(a.choice.quality, selected, ms))
        }
        p.pill(
            rect(38, limit + 26, 644, 94),
            &label,
            true,
            A::ConfirmDownload(k),
        );
    } else {
        p.center("Choose a smaller file", 360, limit + 67, 29, MED, WARN)
    }
    end(a, y + 8, limit);
}

fn option(
    p: &mut Paint,
    y: i32,
    name: &str,
    description: &str,
    label: &str,
    opt: Choice,
    on: bool,
) {
    if y + 140 <= p.c.clip().y0 || y >= p.c.clip().y1 {
        return;
    }
    let act = A::SelectDownload(opt);
    let r = rect(38, y, 644, 126);
    let b = if p.pressed == Some(act.clone()) {
        r.inset(3)
    } else {
        r
    };
    p.round(b, 26, if on { LILAC } else { TILE });
    p.round(b.inset(2), 24, if on { 0xff30273c } else { TILE });
    let color = if on { LILAC } else { INK };
    p.c.ring(86., (y + 63) as f32, 20., 3., if on { LILAC } else { DIM });
    if on {
        p.disk(86, y + 63, 20, LILAC);
        p.icon(I::Check, 86, y + 63, 27, DARK);
    }
    p.label(name, 132, y + 55, 294, 32, BOLD, INK);
    p.label(description, 132, y + 96, 510, 24, REG, SOFT);
    p.right(label, 655, y + 55, 27, MED, color);
    p.hit(r, act)
}
