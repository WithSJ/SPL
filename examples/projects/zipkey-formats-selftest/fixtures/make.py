"""Makes locked.zip and the expected answers (needs pyzipper 0.4 or later)."""
import io
import random
import struct
import zipfile
import zlib
from pathlib import Path

import pyzipper

here = Path(__file__).parent
R = random.Random(7)
KEY = "गुप्त 123"
TABLE = [0] * 256
for i in range(256):
    c = i
    for _ in range(8):
        c = c >> 1 ^ 0xEDB88320 if c & 1 else c >> 1
    TABLE[i] = c


def crypt(data, password):
    """The old PKWARE cipher; Python's zipfile checks it below."""
    k = [305419896, 591751049, 878082192]

    def feed(b):
        k[0] = TABLE[(k[0] ^ b) & 255] ^ k[0] >> 8
        k[1] = ((k[1] + (k[0] & 255)) * 134775813 + 1) & 0xFFFFFFFF
        k[2] = TABLE[(k[2] ^ k[1] >> 24) & 255] ^ k[2] >> 8
    for b in password:
        feed(b)
    out = bytearray()
    for b in data:
        w = k[2] & 0xFFFF | 2
        out.append(b ^ (w * (w ^ 1) >> 8 & 255))
        feed(b)
    return bytes(out)


text = "".join(f"{i:07d}\tनाम {R.randrange(500)}\n" for i in range(300)).encode()
data = {name: text for name in ("aes128", "aes192", "aes256", "old", "stream", "stored", "open")} | {"empty": b""}
path = here / "locked.zip"
with pyzipper.AESZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as z:
    z.setpassword(KEY.encode())
    for bits in (128, 192, 256):
        z.setencryption(pyzipper.WZ_AES, nbits=bits)
        z.writestr(f"aes{bits}", text)
    z.setencryption(pyzipper.WZ_AES, nbits=128)
    z.writestr("empty", b"")

entries = []
for name, method, flag in (("old", 8, 1), ("stream", 8, 9), ("stored", 0, 1), ("open", 8, 0)):
    crc = zlib.crc32(text)
    body = text
    if method:
        packer = zlib.compressobj(9, zlib.DEFLATED, -15)
        body = packer.compress(text) + packer.flush()
    when = 0x6B21
    if flag:
        check = when >> 8 if flag & 8 else crc >> 24
        body = crypt(bytes(R.randrange(256) for _ in range(11)) + bytes([check]) + body, KEY.encode())
    entries.append((name.encode(), struct.pack("<5H3I2H", 20, flag, method, when, 0x5D9B, crc, len(body), len(text), len(name), 0), body))
raw = path.read_bytes()
end = raw.rindex(b"PK\5\6")
count, size, start = struct.unpack("<HII", raw[end + 10:end + 20])
front, directory = raw[:start], raw[start:end]
for name, common, body in entries:
    directory += b"PK\1\2" + struct.pack("<H", 20) + common + struct.pack("<3H2I", 0, 0, 0, 0, len(front)) + name
    front += b"PK\3\4" + common + name + body
count += len(entries)
path.write_bytes(front + directory + b"PK\5\6" + struct.pack("<4H2IH", 0, 0, count, count, len(directory), len(front), 0))
with pyzipper.AESZipFile(path) as z:
    z.setpassword(KEY.encode())
    assert all(z.read(n) == v for n, v in data.items())

names = ["old", "stream", "stored", "open", "none", "aes128", "aes192", "aes256", "empty"]
good, bad = {}, []
for n in names:
    if n == "none":
        good[n] = "none ERR3 ERR3"
        bad.append("none ERR3 ERR3")
        continue
    ok = f"{len(data[n])} {zlib.crc32(data[n])}"
    lock = "open" if n == "open" else "locked"
    good[n] = f"{n} {lock} {ok}"
    if n in ("old", "stream", "open", "aes128"):
        bad.append(f"{n} {lock} {ok if n == 'open' else 'ERR113'}")
# AES keys take thousands of hashes, slow in the interpreter: one AES entry a case.
for file, lines in (("good", [good[n] for n in names[:5]]), *((n, [good[n]]) for n in names[5:]), ("wrong", bad), ("small", ["ERR2"]), ("damaged", ["ERR4"]), ("vectors", """da39a3ee5e6b4b0d3255bfef95601890afd80709
a9993e364706816aba3e25717850c26c9cd0d89d
291e9a6c66994949b57ba5e650361e98fc36b1ba
effcdf6ae5eb2fa2d27416d5f184df9c259a7c79
aa4ae5e15272d00e95705637ce8a3b55ed402112
0c60c80f961f0e71f3a9b524af6012062fe037a6
ea6c014dc72d6f8ccd1ed92ace1d41f0d8de8957
ea6c014dc72d6f8ccd1ed92ace1d41f0d8de8957cae93136266537a8d7bf4b76c51094cc1ae010b19923ddc439
69c4e0d86a7b0430d8cdb78070b4c55a
dda97ca4864cdfe06eaf70a0ec0d7191
8ea2b7ca516745bfeafc49904b496089""".split("\n"))):
    (here / f"{file}.txt").write_text("\n".join(lines) + "\n", newline="\n")
