"""Capture the local gallery in Chrome and encode the native demos with FFmpeg."""
import json
import shutil
import subprocess
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
FRAMES = ROOT / "build" / "screens"
MEDIA = ROOT / "docs" / "media"
GALLERY = (ROOT / "tools" / "gallery.html").as_uri()
CLIPS = {"intro": "welcome", "navigate": "chapters", "download": "efficiency"}


def render(page, source, dest):
    page.locator("figure img").first.evaluate(
        """async (img, path) => {
            img.src = path;
            await img.decode();
            if (img.naturalWidth !== 720 || img.naturalHeight !== 1600)
                throw Error('Expected a VioletOS screen at ' + path);
        }""",
        (FRAMES / (source + ".png")).as_uri(),
    )
    page.screenshot(path=dest, omit_background=True, animations="disabled")


def record(page, name):
    holds = json.loads((FRAMES / name / "frames.json").read_text())
    work = ROOT / "build" / "walkthrough" / name
    work.mkdir(parents=True, exist_ok=True)
    # The native demo samples movement at 25 Hz and pauses on each action.
    timeline = ["ffconcat version 1.0"]
    for i, ms in enumerate(holds):
        frame = f"f{i:04d}"
        render(page, f"{name}/{frame}", work / (frame + ".png"))
        timeline.extend([f"file {frame}.png", f"duration {ms / 1000:.3f}"])
    (work / "frames.ffconcat").write_text("\n".join(timeline) + "\n", encoding="ascii")
    filters = (
        "[0:v]split[a][b];[a]palettegen=stats_mode=diff:reserve_transparent=1[p];"
        "[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle:alpha_threshold=128"
    )
    subprocess.run([
        "ffmpeg", "-v", "error", "-y", "-f", "concat", "-i", "frames.ffconcat",
        "-filter_complex", filters, "-fps_mode", "vfr", "-final_delay", str(holds[-1] // 10),
        "-loop", "0", str(MEDIA / (name + ".gif")),
    ], check=True, cwd=work)
    if optimizer := shutil.which("gifsicle"):
        subprocess.run([optimizer, "-O3", "--batch", str(MEDIA / (name + ".gif"))], check=True)
    print(f"{name}: {len(holds)} frames, {sum(holds) / 1000:.2f} seconds", flush=True)


def main():
    MEDIA.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="chrome", headless=True)
        page = browser.new_page(viewport={"width": 1536, "height": 1024})
        page.goto(GALLERY + "?still#relay")
        page.evaluate("Promise.all([...document.images].filter(i => i.src).map(i => i.decode()))")
        page.screenshot(path=MEDIA / "listening.png")
        page.close()
        for scale in [2, 1]:
            page = browser.new_page(viewport={"width": 400, "height": 860}, device_scale_factor=scale)
            page.goto(GALLERY + "?still&handset")
            for name, poster in CLIPS.items():
                if scale == 2:
                    render(page, poster, MEDIA / (poster + ".png"))
                else:
                    record(page, name)
            page.close()
        browser.close()


if __name__ == "__main__":
    main()
