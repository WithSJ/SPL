#!/usr/bin/env python3
"""Check a complete five-platform build before any release can be created.

Use only Python standard library; never extract or execute downloaded content.
Source and each native archive must match the exact committed payload, contain
an exact internal SHA256 manifest, and declare the expected build commit/host.
"""
import hashlib
import pathlib
import re
import shutil
import stat
import struct
import sys
import tarfile
import zipfile

import package

PLATFORMS = {
    "Windows": ("zip", "x86_64-pc-windows-gnu"),
    "Linux-x86_64": ("tar.gz", "x86_64-unknown-linux-gnu"),
    "Linux-arm64": ("tar.gz", "aarch64-unknown-linux-gnu"),
    "macOS-arm64": ("tar.gz", "aarch64-apple-darwin"),
    "macOS-x86_64": ("tar.gz", "x86_64-apple-darwin"),
}
TOOLS = ("spl", "spm", "spl-mcp")
SUMS = "SHA256SUMS.txt"


def fail(message):
    raise ValueError(message)


def add(files, name, data):
    parts = name.split("/")
    if "\\" in name or ":" in name or any(x in ("", ".", "..") for x in parts):
        fail(f"unsafe member name: {name!r}")
    if name in files:
        fail(f"duplicate archive member: {name}")
    files[name] = data


def members(path):
    files = {}
    if path.suffix == ".zip":
        with zipfile.ZipFile(path) as archive:
            for item in archive.infolist():
                mode = item.external_attr >> 16
                if stat.S_IFMT(mode) not in (0, stat.S_IFREG):
                    fail(f"non-regular zip member: {item.filename}")
                add(files, item.filename, archive.read(item))
    else:
        prefix = path.name.removesuffix(".tar.gz") + "/"
        with tarfile.open(path, "r:gz") as archive:
            for item in archive:
                if not item.isfile() or not item.name.startswith(prefix):
                    fail(f"invalid tar member: {item.name}")
                if item.name.startswith(prefix + "bin/") and not item.mode & 0o111:
                    fail(f"non-executable tool: {item.name}")
                add(files, item.name[len(prefix):], archive.extractfile(item).read())
    checksum = files.pop(SUMS, None)
    if checksum != package.sums(files):
        fail(f"missing or incorrect internal checksums: {path.name}")
    return files


def binary(blob, platform):
    """Validate executable magic and architecture, not just an archive name."""
    if platform == "Windows":
        if blob[:2] != b"MZ" or len(blob) < 64:
            fail("not a PE binary")
        pe = struct.unpack_from("<I", blob, 0x3c)[0]
        if blob[pe:pe + 6] != b"PE\0\0\x64\x86":
            fail("not an x86-64 PE binary")
    elif platform.startswith("Linux"):
        machine = 183 if platform.endswith("arm64") else 62
        if blob[:6] != b"\x7fELF\x02\x01" or len(blob) < 20:
            fail("not a 64-bit little-endian ELF binary")
        if struct.unpack_from("<H", blob, 18)[0] != machine:
            fail("ELF architecture differs from platform")
    else:
        cpu = 0x0100000c if platform.endswith("arm64") else 0x01000007
        if blob[:4] != b"\xcf\xfa\xed\xfe" or len(blob) < 8:
            fail("not a 64-bit little-endian Mach-O binary")
        if struct.unpack_from("<I", blob, 4)[0] != cpu:
            fail("Mach-O architecture differs from platform")


def check(path, platform, sha, committed):
    actual = members(path)
    if platform == "Source":
        expected = {k: v for k, v in committed.items() if k != SUMS}
        if actual != expected:
            fail("source archive differs from exact committed source")
        return
    win = platform == "Windows"
    expected = package.payload(committed, "windows" if win else "unix")
    binaries = [f"{name}.exe" if win else f"bin/{name}" for name in TOOLS]
    names = set(expected) | set(binaries) | {"BUILD.txt", "README_FIRST.md"}
    if names != set(actual):
        fail(f"unexpected native payload: {sorted(names ^ set(actual))[:10]}")
    if any(actual[k] != v for k, v in expected.items()):
        fail("native archive contains mismatched committed files")
    build = actual["BUILD.txt"].decode().splitlines()
    if not build or build[0] != f"commit {sha}":
        fail("native build commit mismatch")
    host = PLATFORMS[platform][1]
    # Windows runs a host compiler that can be MSVC or GNU; the actual target
    # is x86_64-pc-windows-gnu and we check every PE binary architecture.
    host_lines = [line for line in build if line.startswith("host: ")]
    allowed = {f"host: {host}"}
    if win:
        allowed.add("host: x86_64-pc-windows-msvc")
    if len(host_lines) != 1 or host_lines[0] not in allowed:
        fail("native build host mismatch")
    for name in binaries:
        binary(actual[name], platform)


def verify(tag, sha, staged, out, committed, attempt=None):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag) or not re.fullmatch(r"[0-9a-f]{40}", sha):
        fail("invalid version or commit")
    if attempt is None:
        # Workflow sets this; tests can inject an explicit attempt.
        import os
        attempt = os.environ.get("GITHUB_RUN_ATTEMPT")
    if not attempt or not re.fullmatch(r"[1-9][0-9]*", attempt):
        fail("invalid run attempt")
    expected_dirs = {f"release-{p}-{attempt}" for p in PLATFORMS}
    if {p.name for p in staged.iterdir()} != expected_dirs:
        fail("incomplete or unexpected artifact directories")
    paths = {}
    for platform, (ext, _) in PLATFORMS.items():
        folder = staged / f"release-{platform}-{attempt}"
        name = f"SPL-{platform}-{tag}.{ext}"
        expected = {name}
        if platform == "Linux-x86_64":
            expected.add(f"SPL-Source-{tag}.zip")
        if not folder.is_dir() or {p.name for p in folder.iterdir()} != expected:
            fail(f"incomplete or unexpected archives for {platform}")
        for item in folder.iterdir():
            if not item.is_file() or item.is_symlink():
                fail(f"not an ordinary archive: {item.name}")
            check(item, platform if item.name == name else "Source", sha, committed)
            paths[item.name] = item
    # All checks above precede publication staging; never overwrite files.
    out.mkdir(exist_ok=False)
    digests = []
    for name, src in sorted(paths.items()):
        dst = out / name
        shutil.copyfile(src, dst)
        digest = hashlib.sha256(dst.read_bytes()).hexdigest()
        digests.append(f"{digest}  {name}\n")
    (out / SUMS).write_text("".join(digests), encoding="ascii", newline="\n")
    print(f"Verified {len(paths)} complete archives for {sha}; checksums ready")


def main():
    if len(sys.argv) != 5:
        fail("usage: verify_release.py TAG SHA STAGED OUT")
    tag, sha, staged, out = sys.argv[1:]
    if package.git("rev-parse", "HEAD").decode().strip() != sha:
        fail("verification checkout differs from requested commit")
    verify(tag, sha, pathlib.Path(staged), pathlib.Path(out), package.committed())


if __name__ == "__main__":
    main()
