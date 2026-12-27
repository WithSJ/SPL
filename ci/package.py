#!/usr/bin/env python3
"""Build and check the release archives. Python 3.12+, standard library only.

  python ci/package.py source  VERSION OUT   SPL-Source-VERSION.zip from the committed files
  python ci/package.py windows VERSION OUT   SPL-Windows-VERSION.zip from target/x86_64-pc-windows-gnu/release
  python ci/package.py linux   VERSION OUT   SPL-Linux-x86_64-VERSION.tar.gz from target/HOST/release; on ARM Linux
                                             and macOS the archive for that system (`unix` is the same command)
  python ci/package.py sums OUT              OUT/SHA256SUMS.txt for the archives in OUT
  python ci/package.py checksums             rewrite SHA256SUMS.txt in the checkout

Archives hold committed files plus the two compiled tools, never build output or
untracked files. `windows` and `linux` unpack their archive again, check every
hash and compile, run and package-install with the unpacked tools.
"""
import hashlib
import io
import os
import pathlib
import re
import subprocess
import sys
import tarfile
import tempfile
import time
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
SUMS = "SHA256SUMS.txt"
DOCS = """CHANGELOG.md LICENSE SPL.md PRIMER_SPL20.txt PRIMER_SPL21.txt README.md RELEASE_NOTES.md ROADMAP.md
SPEC_SPL11.md SPEC_SPL12_PROJECT.md SPEC_SPL14.md SPEC_SPL15.md SPEC_SPL16.md SPEC_SPL17.md SPEC_SPL18.md
SPEC_SPL19.md SPEC_SPL20.md SPEC_SPL21_COMPACT.md SPEC_SPL22.md SPEC_SPL23.md SPM.md STDLIB.md STDLIB_QUICK.txt""".split()
SHARED = ("benchmarks/", "docs/", "examples/", "fixtures/", "notices/Rust-", "notices/GCC-", "packages/", "skills/", "stdlib")
WINDOWS_ONLY = ("notices/MinGW-",)

GCC = "Rust (edition 2024) and gcc"
XCODE = "Rust (edition 2024) and the Xcode command line tools"
ELF, MACH_O = b"\x7fELF", b"\xcf\xfa\xed\xfe"
# Host of rustc: archive name, system, first bytes of a program, tools for `compile`
UNIX = {
    "x86_64-unknown-linux-gnu": ("Linux-x86_64", "Linux x86-64 (built on Ubuntu 24.04, glibc 2.39)", ELF, GCC),
    "aarch64-unknown-linux-gnu": ("Linux-arm64", "Linux ARM64 (built on Ubuntu 24.04, glibc 2.39)", ELF, GCC),
    "aarch64-apple-darwin": ("macOS-arm64", "macOS on Apple silicon (built on macOS 15)", MACH_O, XCODE),
    "x86_64-apple-darwin": ("macOS-x86_64", "macOS on Intel (built on macOS 15)", MACH_O, XCODE),
}

READ_FIRST = """# SPL {version} for {system}

Experimental prerelease. What changed: RELEASE_NOTES.md. Language: SPEC_SPL20.md
(recommended), SPEC_SPL23.md (let, floats, bits, bytes). Packages: SPM.md.

{verify}

Try it from this folder:

    {spl} --refine --dialect spl20 --version
    {spm} --registry packages index
    {spm} --registry packages doc csv

`check`, `expand`, `deps` and all of `spm` need nothing else. `compile`, project
`build` and project `test` need {toolchain} on PATH.

Run a project from its own folder (projects in SPL11 to SPL19 take no `--refine`):

    cd {example}
    {up} --refine project test
"""


def git(*args):
    return subprocess.run(["git", "-c", "core.autocrlf=false", *args], cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout


def committed():
    """{path: bytes} of HEAD, exactly as committed, links refused."""
    files = {}
    with tarfile.open(fileobj=io.BytesIO(git("archive", "--format=tar", "HEAD"))) as tar:
        for item in tar:
            if item.isfile():
                files[item.name] = tar.extractfile(item).read()
            elif not item.isdir():
                sys.exit(f"package: `{item.name}` is a link or special file")
    return files


def sums(files):
    lines = (f"{hashlib.sha256(files[n]).hexdigest()}  {n}\n" for n in sorted(files) if n != SUMS)
    return "".join(lines).encode()


def payload(files, system):
    keep = SHARED + (WINDOWS_ONLY if system == "windows" else ())
    return {n: b for n, b in files.items() if n in DOCS or n.startswith(keep)}


def tools(target, suffix, magic):
    found = {}
    for name in ("spl", "spm", "spl-mcp"):
        path = ROOT / "target" / target / "release" / (name + suffix)
        found[name + suffix] = path.read_bytes()
        if not found[name + suffix].startswith(magic):
            sys.exit(f"package: {path} is not a {target} program")
    return found


def write_zip(path, files, stamp):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name in sorted(files):
            info = zipfile.ZipInfo(name, time.gmtime(stamp)[:6])
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            z.writestr(info, files[name])


def write_tar(path, folder, files, stamp):
    with tarfile.open(path, "w:gz", format=tarfile.PAX_FORMAT, compresslevel=9) as tar:
        for name in sorted(files):
            info = tarfile.TarInfo(f"{folder}/{name}")
            info.size, info.mtime = len(files[name]), stamp
            info.mode = 0o755 if name.startswith("bin/") else 0o644
            tar.addfile(info, io.BytesIO(files[name]))


def smoke(folder, spl, spm):
    """Use only the unpacked archive: hashes, versions, compile, run, spm install."""
    listed = dict(reversed(line.split("  ", 1)) for line in (folder / SUMS).read_text().splitlines())
    actual = {p.relative_to(folder).as_posix() for p in folder.rglob("*") if p.is_file()} - {SUMS}
    if actual != set(listed):
        sys.exit(f"package: files and {SUMS} differ: {sorted(actual ^ set(listed))[:5]}")
    for name, digest in listed.items():
        if hashlib.sha256((folder / name).read_bytes()).hexdigest() != digest:
            sys.exit(f"package: wrong hash for {name}")

    def run(cwd, *args):
        done = subprocess.run([str(a) for a in args], cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        text = done.stdout.decode()
        if done.returncode:
            sys.exit(f"package: {args[1:]} failed:\n{text}")
        return text.strip()

    spl, spm, registry = folder / spl, folder / spm, folder / "packages"
    work = folder.parent / "smoke"
    work.mkdir()
    (work / "main.s20").write_bytes(b"module app\nmain = + 20 22\n")
    (work / "float.s23").write_bytes(b"module app\nmain = let x 1.5 *. x x\n")
    run(work, spl, "--refine", "--dialect", "spl20", "compile", "main.s20")
    answer = run(work, work / "build" / "app.exe")
    run(work, spl, "--refine", "--dialect", "spl23", "check", "float.s23")
    run(work, spm, "--registry", registry, "add", "csv")
    run(work, spm, "--registry", registry, "install")
    run(work, spm, "verify")
    run(folder / "examples" / "projects" / "finite-mean", spl, "--refine", "project", "test")
    if answer != "42":
        sys.exit(f"package: sample printed {answer!r}, expected '42'")
    print(f"checked {len(listed)} files; compile, run, project test and spm install work from the archive")


def build(system, version, out):
    files, stamp = committed(), int(git("log", "-1", "--format=%ct"))
    if "RELEASE_NOTES.md" not in files or not re.match(rf"# SPL {re.escape(version)}(?![\d.])", files["RELEASE_NOTES.md"].decode()):
        sys.exit(f"package: the first line of the committed RELEASE_NOTES.md must start with `# SPL {version}`")
    out.mkdir(parents=True, exist_ok=True)
    if system == "source":
        files[SUMS] = sums(files)
        path = out / f"SPL-Source-{version}.zip"
        write_zip(path, files, stamp)
        print(path)
        return
    files = payload(files, system)
    commit = git("rev-parse", "HEAD").decode().strip()
    rustc = subprocess.run(["rustc", "-vV"], check=True, stdout=subprocess.PIPE).stdout.decode()
    if system == "windows":
        name = f"SPL-Windows-{version}"
        files.update(tools("x86_64-pc-windows-gnu", ".exe", b"MZ"))
        first = dict(system="Windows x86-64", spl=".\\spl.exe", spm=".\\spm.exe", example="examples\\projects\\finite-mean", up="..\\..\\..\\spl.exe", toolchain="Rust (edition 2024) and MinGW-w64 gcc",
                     verify="Check the download with `Get-FileHash` against SHA256SUMS.txt on the release page.")
        spl, spm = "spl.exe", "spm.exe"
    else:
        host = re.search(r"^host: (.*)$", rustc, re.M)[1]
        if host not in UNIX:
            sys.exit(f"package: no archive for {host}")
        short, full, magic, toolchain = UNIX[host]
        name = f"SPL-{short}-{version}"
        files.update({f"bin/{n}": b for n, b in tools(host, "", magic).items()})
        verify = "Compiled programs are named `.exe` here too, so one project file works on every\nsystem; they are ordinary programs of this one."
        if magic == ELF:
            verify = "Check this folder: `sha256sum -c SHA256SUMS.txt`. " + verify
        else:
            verify = "Check this folder: `shasum -a 256 -c SHA256SUMS.txt`. The tools are not signed: if macOS\nrefuses them, run `xattr -dr com.apple.quarantine .` here. " + verify
        first = dict(system=full, spl="bin/spl", spm="bin/spm", example="examples/projects/finite-mean", up="../../../bin/spl", toolchain=toolchain, verify=verify)
        spl, spm = "bin/spl", "bin/spm"
    files["README_FIRST.md"] = READ_FIRST.format(version=version, **first).encode()
    files["BUILD.txt"] = f"commit {commit}\n{rustc}".encode()
    files[SUMS] = sums(files)
    with tempfile.TemporaryDirectory() as temp:
        temp = pathlib.Path(temp).resolve()
        folder = temp / name
        if system == "windows":
            path = out / f"{name}.zip"
            write_zip(path, files, stamp)
            with zipfile.ZipFile(path) as z:
                z.extractall(folder)
        else:
            path = out / f"{name}.tar.gz"
            write_tar(path, name, files, stamp)
            with tarfile.open(path) as tar:
                tar.extractall(temp, filter="data")
        smoke(folder, spl, spm)
    print(path)


def main(args):
    if len(args) == 3 and args[0] in ("source", "windows", "linux", "unix") and re.fullmatch(r"v\d+\.\d+\.\d+", args[1]):
        build(args[0], args[1], pathlib.Path(args[2]).resolve())
    elif len(args) == 2 and args[0] == "sums":
        out = pathlib.Path(args[1])
        archives = {p.name: p.read_bytes() for p in out.iterdir() if p.is_file()}
        (out / SUMS).write_bytes(sums(archives))
        print((out / SUMS).read_text(), end="")
    elif args == ["checksums"]:
        names = git("ls-files", "-z").decode().split("\0")[:-1]
        (ROOT / SUMS).write_bytes(sums({n: (ROOT / n).read_bytes() for n in names}))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    os.environ["CARGO_NET_OFFLINE"] = "true"
    main(sys.argv[1:])
