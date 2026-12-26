"""Stage the Store executable, notices and checksums. No publishing credentials needed."""

import hashlib
import json
import subprocess
import zipfile
from pathlib import Path

import tomllib
from prepare import prepare

from build import BUILD, ROOT, SDK, STORE_ASSET, TARGET, build, check_store

RELEASE = BUILD / "release"
ARCHIVE = "FlowerPod-notices.zip"
SUMS = "SHA256SUMS"
NOTICE_PREFIXES = ("license", "licence", "copying", "copyright", "notice", "authors", "unlicense")


def read(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True, encoding="utf-8").strip()


def dependencies():
    metadata = json.loads(
        read("cargo", "metadata", "--frozen", "--format-version", "1", "--filter-platform", TARGET)
    )
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    checksums = {(p["name"], p["version"]): p.get("checksum") for p in lock["package"]}
    packages = {p["id"]: p for p in metadata["packages"]}
    for identifier in sorted(node["id"] for node in metadata["resolve"]["nodes"]):
        p = packages[identifier]
        if p["source"] is None:
            if p["name"] not in ("flowerpod", "violet"):
                raise ValueError(f"Review unlisted local dependency {p['name']}")
            continue
        yield p, checksums[p["name"], p["version"]]


def write_entry(archive, name, data):
    # ZipInfo's fixed epoch keeps local cache timestamps out of the checksum.
    archive.writestr(zipfile.ZipInfo(name), data, compress_type=zipfile.ZIP_DEFLATED)


def notices(archive):
    texts = {}

    def add(label, path):
        body = path.read_text(encoding="utf-8-sig").strip()
        if not body:
            raise ValueError(f"Empty notice for {label}")
        texts.setdefault(body, []).append(label)

    add("FlowerPod", ROOT / "LICENSE")
    add("VioletOS SDK", SDK / "LICENSE")
    add("Inter", ROOT / "vendor/Inter-OFL.txt")
    add("musl", BUILD / "toolchain/ziglang/lib/libc/musl/COPYRIGHT")
    fonts = SDK / "apps/lib/violet/fonts"
    add("Go fonts", fonts / "LICENSE")
    for path in sorted(fonts.rglob("*-OFL.txt")) + [fonts / "emoji/Unicode-LICENSE.txt"]:
        add(path.name, path)
    docs = Path(read("rustc", "--print", "sysroot")) / "share/doc/rust"
    write_entry(archive, "rust/COPYRIGHT-library.html", (docs / "COPYRIGHT-library.html").read_bytes())
    for path in sorted((docs / "licenses").glob("*.txt")):
        write_entry(archive, "rust/licenses/" + path.name, path.read_bytes())

    entries = []
    for p, checksum in dependencies():
        name = p["name"]
        label = f"{name} {p['version']}"
        folder = Path(p["manifest_path"]).parent
        entries.append(f"{label}  {p['license']}")
        if p["license"] == "MPL-2.0":
            # Ship the exact unmodified Cargo sources for the audio decoder.
            source = folder.parents[2] / "cache" / folder.parent.name / (folder.name + ".crate")
            data = source.read_bytes()
            if hashlib.sha256(data).hexdigest() != checksum:
                raise ValueError(f"Source differs from Cargo.lock for {label}")
            write_entry(archive, "source/" + source.name, data)
            add(label, ROOT / "vendor/MPL-2.0.txt")
            continue
        files = sorted(
            path
            for path in folder.rglob("*")
            if path.is_file()
            and (
                path.name.lower().startswith(NOTICE_PREFIXES) or path.parent.name.lower() == "licenses"
            )
        )
        if not p["license"] or not files:
            raise ValueError(f"Missing license for {label}")
        for path in files:
            add(f"{label} ({path.relative_to(folder).as_posix()})", path)

    intro = (
        "FlowerPod for VioletOS\nhttps://github.com/JSuttHoops/FlowerPod\n\n"
        "Rust dependencies for ARM64, including build tools\n"
        "Unmodified MPL 2.0 decoder sources are in source/ as gzip-compressed tar archives.\n"
        "See rust/COPYRIGHT-library.html for standard library notices.\n\n"
    )
    body = intro + "\n".join(sorted(entries))
    for notice, labels in texts.items():
        body += "\n\n=== " + ", ".join(labels) + " ===\n\n" + notice
    write_entry(archive, "NOTICES.txt", body + "\n")
    return len(entries)


def checksums(folder):
    return "".join(
        f"{hashlib.sha256((folder / name).read_bytes()).hexdigest()}  {name}\n"
        for name in (STORE_ASSET, ARCHIVE)
    )


def verify(folder):
    """Validate the files staged locally or downloaded from GitHub."""
    program = (folder / STORE_ASSET).read_bytes()
    check_store(program)
    expected = checksums(folder)
    if (folder / SUMS).read_text(encoding="ascii") != expected:
        raise ValueError("Release checksum mismatch")
    with zipfile.ZipFile(folder / ARCHIVE) as archive:
        required = {"NOTICES.txt", "rust/COPYRIGHT-library.html"}
        if archive.testzip() or not required.issubset(archive.namelist()):
            raise ValueError("Invalid notices archive")
        lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
        for p in lock["package"]:
            if p["name"] == "symphonia" or p["name"].startswith("symphonia-"):
                name = f"source/{p['name']}-{p['version']}.crate"
                if (
                    name not in archive.namelist()
                    or hashlib.sha256(archive.read(name)).hexdigest() != p["checksum"]
                ):
                    raise ValueError(f"Missing or changed decoder source: {name}")
    print(expected, end="")


def main():
    prepare()
    build(store=True)
    temp = RELEASE / (ARCHIVE + ".tmp")
    with zipfile.ZipFile(temp, "w", zipfile.ZIP_DEFLATED) as archive:
        n = notices(archive)
    temp.replace(RELEASE / ARCHIVE)
    print(f"Included notices for {n} Rust dependencies")
    (RELEASE / SUMS).write_text(checksums(RELEASE), encoding="ascii", newline="\n")
    verify(RELEASE)


if __name__ == "__main__":
    main()
