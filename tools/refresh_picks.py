"""Refresh the small set of publisher links used for optional starter picks.
This is a maintainer task. Building or opening the app does not run it.
"""
import json
from pathlib import Path
from urllib.request import Request, urlopen
from urllib.parse import urlsplit
from concurrent.futures import ThreadPoolExecutor
from xml.etree import ElementTree as ET

# Topic names are shared with src/app.rs. Order is intentional.
PICKS = [
    ("upgrade", "Tech,Design"),
    ("https://feeds.transistor.fm/acquired", "Business,History,Tech"),
    ("connected", "Tech,News"),
    ("cortex", "Creativity,Business"),
    ("mpu", "Tech,Creativity"),
    ("penaddict", "Design,Creativity"),
    ("clockwise", "News,Tech"),
    ("analogue", "Culture,Tech"),
    ("focused", "Business,Creativity"),
    ("material", "Tech,News"),
    ("rd", "Culture,Comedy"),
    ("tc", "Design,Business"),
    ("backmarkers", "Sports"),
    ("https://feeds.fireside.fm/linuxunplugged/rss", "Tech"),
    ("https://feeds.podcastindex.org/pc20.xml", "Tech,News"),
    ("https://feeds.npr.org/510298/podcast.xml", "Culture,History"),
    ("https://feeds.npr.org/510351/podcast.xml", "Science"),
    ("https://feeds.npr.org/510310/podcast.xml", "News"),
]

def pick(pair):
    slug, tags = pair
    url = slug if slug.startswith("https:") else f"https://relay.fm/{slug}/feed"
    try:
        with urlopen(Request(url, headers={"User-Agent": "FlowerPod/0.1 (VioletOS)"}), timeout=25) as response:
            # A partial read avoids pulling full archives just to find cover art.
            parser = ET.XMLPullParser(("start", "end"))
            name, art, author = "", "", ""
            for _ in range(24):
                parser.feed(response.read(8192))
                for event, elt in parser.read_events():
                    if event == "start" and elt.tag.split("}")[-1].lower() in {"item", "liveitem"}:
                        if not name or not art:
                            raise ValueError("Missing show metadata")
                        print(name, flush=True)
                        return dict(title=name, url=url, art=art, author=author, topics=tags.split(","))
                    if event == "end" and elt.tag == "title" and not name:
                        name = elt.text or ""
                    if elt.tag.endswith("}author") and event == "end" and elt.text:
                        author = elt.text
                    if not art and elt.tag.endswith("}image") and elt.get("href"):
                        v = elt.get("href")
                        if urlsplit(v).scheme in ("http", "https"):
                            art = v.replace("http://", "https://", 1)
    except Exception as e:
        print(slug, e)

if __name__ == "__main__":
    with ThreadPoolExecutor(max_workers=3) as pool:
        items = [p for p in pool.map(pick, PICKS) if p]
    out = Path(__file__).resolve().parents[1] / "assets/picks.json"
    if len(items) != len(PICKS):
        raise SystemExit("Too few results. Leaving picks alone.")
    out.write_text(json.dumps(items, ensure_ascii=False, indent=2) + "\n", encoding="utf8", newline="\n")
