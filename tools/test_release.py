"""Offline tests for the release packaging checks. No emulator or SDK needed."""

import contextlib
import hashlib
import io
import struct
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import release

import build


class StoreRelease(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.enterContext(patch.object(build, "BUILD", self.root))
        self.enterContext(patch.object(release, "ROOT", self.root))
        header = bytearray(64)
        header[:6] = b"\x7fELF\x02\x01"
        struct.pack_into("<HH", header, 16, 3, 183)
        self.header = bytes(header)
        self.trailer = build.manifest()
        self.program = self.header + self.trailer
        self.source = b"sample decoder"
        (self.root / "Cargo.lock").write_text(
            '[[package]]\nname="symphonia"\nversion="1"\n'
            f'checksum="{hashlib.sha256(self.source).hexdigest()}"\n',
            encoding="ascii",
        )

    def stage(self, source=True):
        (self.root / build.STORE_ASSET).write_bytes(self.program)
        with zipfile.ZipFile(self.root / release.ARCHIVE, "w") as archive:
            release.write_entry(archive, "NOTICES.txt", "notices")
            release.write_entry(archive, "rust/COPYRIGHT-library.html", "Rust")
            if source:
                release.write_entry(archive, "source/symphonia-1.crate", self.source)
        (self.root / release.SUMS).write_text(release.checksums(self.root), encoding="ascii")

    def test_valid_package_and_repeatable_notices(self):
        self.stage()
        with contextlib.redirect_stdout(io.StringIO()):
            release.verify(self.root)
        first = release.checksums(self.root)
        self.stage()
        self.assertEqual(first, release.checksums(self.root))

    def test_wrong_cpu_and_missing_or_modified_permissions(self):
        for bad in (
            self.header[:18] + b"\x3e\x00" + self.program[20:],
            self.header,
            self.program.replace(b"net", b"cam", 1),
        ):
            with self.assertRaises(ValueError):
                build.check_store(bad)

    def test_whole_file_including_manifest_counts_toward_limit(self):
        extra = bytes(build.STORE_LIMIT - len(self.program))
        build.check_store(self.header + extra + self.trailer)
        with self.assertRaisesRegex(ValueError, "8 MiB"):
            build.check_store(self.header + extra + b"x" + self.trailer)

    def test_builder_paths_and_private_cover_cache(self):
        cache = b"example private thumbnail pack"
        (self.root / "picks.dat").write_bytes(cache)
        build.check_store(self.program)
        for data in (cache, str(build.ROOT).encode(), build.ROOT.as_posix().encode()):
            with self.assertRaises(ValueError):
                build.check_store(self.header + data + self.trailer)

    def test_changed_download(self):
        self.stage()
        (self.root / build.STORE_ASSET).write_bytes(self.header + b"change" + self.trailer)
        with self.assertRaisesRegex(ValueError, "checksum"):
            release.verify(self.root)

    def test_sources_must_match_lockfile_even_if_zip_checksum_matches(self):
        self.stage(source=False)
        with self.assertRaisesRegex(ValueError, "decoder source"):
            release.verify(self.root)
        self.source = b"modified"
        self.stage()
        with self.assertRaisesRegex(ValueError, "decoder source"):
            release.verify(self.root)
