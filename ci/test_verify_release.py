#!/usr/bin/env python3
"""Standard-library-only regression tests for pre-publication archive validation."""
import pathlib
import tempfile
import unittest
import zipfile

import package
import verify_release as v

TAG = "v0.4.0"
SHA = "a" * 40
COMMITTED = {"README.md": b"docs\n", "src/lib.rs": b"code\n", "packages/math/a": b"math\n"}


def executable(platform):
    if platform == "Windows":
        data = bytearray(70)
        data[:2] = b"MZ"
        data[60:64] = (64).to_bytes(4, "little")
        data[64:70] = b"PE\0\0\x64\x86"
    elif platform.startswith("Linux"):
        data = bytearray(20)
        data[:6] = b"\x7fELF\x02\x01"
        data[18:20] = (183 if platform.endswith("arm64") else 62).to_bytes(2, "little")
    else:
        data = bytearray(8)
        data[:4] = b"\xcf\xfa\xed\xfe"
        data[4:8] = (0x0100000c if platform.endswith("arm64") else 0x01000007).to_bytes(4, "little")
    return bytes(data)


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        root = pathlib.Path(self.tmp.name)
        self.staged = root / "staged"
        self.staged.mkdir()
        self.out = root / "out"
        for p in v.PLATFORMS:
            self.make(p)
        self.make("Source")

    def location(self, platform):
        target = "Linux-x86_64" if platform == "Source" else platform
        ext = "zip" if platform == "Source" else v.PLATFORMS[platform][0]
        return self.staged / f"release-{target}-1" / f"SPL-{platform}-{TAG}.{ext}"

    def make(self, platform, modify=lambda f: None, checksum=True):
        path = self.location(platform)
        path.parent.mkdir(exist_ok=True)
        win = platform == "Windows"
        if platform == "Source":
            files = COMMITTED.copy()
        else:
            files = package.payload(COMMITTED, "windows" if win else "unix")
            for tool in v.TOOLS:
                name = f"{tool}.exe" if win else f"bin/{tool}"
                files[name] = executable(platform)
            files["BUILD.txt"] = f"commit {SHA}\nhost: {v.PLATFORMS[platform][1]}\n".encode()
            files["README_FIRST.md"] = b"read first\n"
        modify(files)
        if checksum:
            files[v.SUMS] = package.sums(files)
        if path.suffix == ".zip":
            package.write_zip(path, files, 1700000000)
        else:
            package.write_tar(path, path.name.removesuffix(".tar.gz"), files, 1700000000)
        return path

    def verify(self):
        v.verify(TAG, SHA, self.staged, self.out, COMMITTED, attempt="1")

    def reject(self):
        with self.assertRaises(ValueError):
            self.verify()
        self.assertFalse(self.out.exists(), "failure must precede release staging")

    def test_complete(self):
        self.verify()
        self.assertEqual(len(list(self.out.iterdir())), 7)
        files = {p.name: p.read_bytes() for p in self.out.iterdir()}
        self.assertEqual(files[v.SUMS], package.sums(files))

    def test_missing_platform(self):
        self.location("Windows").unlink()
        self.reject()

    def test_unexpected_file(self):
        self.location("Windows").with_name("unplanned.zip").write_bytes(b"extra")
        self.reject()

    def test_wrong_attempt(self):
        self.location("Windows").parent.rename(self.staged / "release-Windows-2")
        self.reject()

    def test_source_mismatch(self):
        self.make("Source", lambda f: f.update({"src/lib.rs": b"changed\n"}))
        self.reject()

    def test_native_payload_mismatch(self):
        self.make("Windows", lambda f: f.update({"README.md": b"changed\n"}))
        self.reject()

    def test_commit_mismatch(self):
        self.make("Linux-arm64", lambda f: f.update({"BUILD.txt": f"commit {'b'*40}\nhost: aarch64-unknown-linux-gnu\n".encode()}))
        self.reject()

    def test_host_mismatch(self):
        self.make("Linux-arm64", lambda f: f.update({"BUILD.txt": f"commit {SHA}\nhost: x86_64-unknown-linux-gnu\n".encode()}))
        self.reject()

    def test_architecture_mismatch(self):
        self.make("macOS-arm64", lambda f: f.update({"bin/spl": executable("macOS-x86_64")}))
        self.reject()

    def test_missing_internal_checksum(self):
        self.make("Source", checksum=False)
        self.reject()

    def test_traversal_member(self):
        self.make("Source", lambda f: f.update({"../escape": b"bad"}))
        self.reject()

    def test_duplicate_member(self):
        with zipfile.ZipFile(self.location("Source"), "a") as archive:
            import warnings
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", UserWarning)
                archive.writestr("README.md", b"docs\n")
        self.reject()

    def test_no_overwrite(self):
        self.out.mkdir()
        with self.assertRaises(FileExistsError):
            self.verify()


if __name__ == "__main__":
    unittest.main()
