"""Build an installable ARM64 FlowerPod executable with a VioletOS manifest."""
import argparse
import hashlib
import os
from pathlib import Path
import struct
import subprocess
import sys

from prepare import BUILD, ROOT, SDK, prepare

TARGET = "aarch64-unknown-linux-musl"


def manifest():
    lines = (ROOT / "manifest.txt").read_text(encoding="ascii").splitlines()
    entries = [s.strip() for s in lines if s.strip() and not s.startswith("#")]
    if len(entries) != 2 or entries[0] != "caps: net audio-out":
        raise SystemExit("Review FlowerPod's capabilities before changing the manifest.")
    reason = entries[1].removeprefix("why: ")
    if reason == entries[1] or not 1 <= len(reason) <= 96 or not reason.isprintable():
        raise SystemExit("Invalid permission explanation.")
    text = ("\n".join(entries) + "\n").encode("ascii")
    return text + struct.pack("<H", len(text)) + b"VMF1"


def build():
    sys.path.insert(0, str(SDK / "tools"))
    import elf_check

    crt = Path(subprocess.check_output(
        ["rustc", "--print", "target-libdir", "--target", TARGET], text=True
    ).strip()) / "self-contained"
    if not (crt / "rcrt1.o").exists():
        raise SystemExit(f"Install the Rust standard library with rustup target add {TARGET}")
    seal = BUILD / "relro.o"
    subprocess.run([
        "rustc", "--edition=2021", "--crate-type=lib", "--emit=obj", "-Copt-level=2",
        "-Cpanic=abort", "-Crelocation-model=pic", "-Ccodegen-units=1", "--target", TARGET,
        SDK / "tools/relro_seal.rs", "-o", seal,
    ], check=True)
    # Follow the VioletOS static PIE startup order and seal RELRO after relocation.
    link = [
        "-pie", "--no-dynamic-linker", "-static", "-z", "text", "-z", "relro",
        crt / "rcrt1.o", crt / "crti.o", crt / "crtbeginS.o", f"-L{crt}",
        seal, crt / "crtendS.o", crt / "crtn.o",
    ]
    target = BUILD / "target"
    subprocess.run([
        "cargo", "rustc", "--locked", "--release", "--target", TARGET, "--target-dir", target,
        "--bin", "flowerpod", "--", "-Ctarget-cpu=cortex-a53",
        "-Crelocation-model=pic", "-Clink-self-contained=no",
        *(f"-Clink-arg={s}" for s in link),
    ], cwd=ROOT, check=True,
        env=dict(os.environ, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER="rust-lld"))
    elf = (target / TARGET / "release/flowerpod").read_bytes()
    if not elf_check.inspect(elf, "aarch64"):
        raise SystemExit("Expected an ARM64 ELF.")
    elf_check.check({"flowerpod": elf}, arch="aarch64")
    program = elf + manifest()
    if len(program) > 32 << 20:
        raise SystemExit("Exceeded the 32 MiB single-app limit of the emulator CLI.")
    output = BUILD / "flowerpod"
    temp = BUILD / "flowerpod.tmp"
    temp.write_bytes(program)
    temp.replace(output)
    print(f"{output} ({len(program):,} bytes)")
    print(f"SHA-256 {hashlib.sha256(program).hexdigest()}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tour", action="store_true", help="Cache publisher thumbnails locally")
    prepare(parser.parse_args().tour)
    build()
