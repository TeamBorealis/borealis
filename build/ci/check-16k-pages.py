#!/usr/bin/env python3
"""Check that an APK or Android App Bundle supports 16 KB memory pages (a Google Play requirement).

Every native library (*.so) must have all its LOAD segments aligned to at least 16 KB, and in an APK a library
stored uncompressed must also start at a 16 KB offset in the zip. Exits 1 naming each library that fails.

    python3 -I build/ci/check-16k-pages.py <file.apk|file.aab> [...]
"""
import struct
import sys
import zipfile

PAGE = 16 * 1024
PT_LOAD = 1


def load_aligns(elf: bytes) -> list[int]:
    if elf[:4] != b"\x7fELF" or elf[4] != 2:
        raise ValueError("not a 64-bit ELF file")
    phoff = struct.unpack_from("<Q", elf, 0x20)[0]
    phentsize, phnum = struct.unpack_from("<HH", elf, 0x36)
    aligns = []
    for i in range(phnum):
        off = phoff + i * phentsize
        if struct.unpack_from("<I", elf, off)[0] == PT_LOAD:
            aligns.append(struct.unpack_from("<Q", elf, off + 48)[0])
    return aligns


def check(path: str) -> list[str]:
    problems = []
    is_apk = path.endswith(".apk")
    with open(path, "rb") as f:
        raw = f.read()
    with zipfile.ZipFile(path) as z:
        libs = [i for i in z.infolist() if i.filename.endswith(".so")]
        if not libs:
            problems.append(f"{path}: no native libraries found")
        for info in libs:
            aligns = load_aligns(z.read(info))
            bad = [hex(a) for a in aligns if a < PAGE]
            if bad:
                problems.append(f"{path}: {info.filename}: LOAD segments aligned to {', '.join(bad)}, need >= 0x4000")
            if is_apk and info.compress_type == zipfile.ZIP_STORED:
                name_len, extra_len = struct.unpack_from("<HH", raw, info.header_offset + 26)
                data_off = info.header_offset + 30 + name_len + extra_len
                if data_off % PAGE:
                    problems.append(f"{path}: {info.filename}: stored at zip offset {data_off}, not 16 KB aligned")
            print(f"{info.filename}: LOAD alignment {', '.join(hex(a) for a in aligns)}")
    return problems


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    problems = [p for path in sys.argv[1:] for p in check(path)]
    for p in problems:
        print(f"::error::{p}")
    if not problems:
        print("16 KB page support: OK")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
