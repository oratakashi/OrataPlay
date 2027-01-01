#!/usr/bin/env python3
"""Inventaris native method semua DEX di image hasil extract.py (P2-02).

    python natives.py <folder image> <hasil.tsv> [log VM]

Dijalankan dari root repo. Dari Windows, folder image di WSL bisa dibaca lewat
\\\\wsl.localhost\\<distro>\\home\\<user>\\android\\orata-image.
"""

import os
import pathlib
import subprocess
import sys
import tempfile
import zipfile


def main(image, result, log=None):
    archives = sorted(p for p in pathlib.Path(image).rglob("*") if p.suffix in (".jar", ".apk"))
    assert archives, f"tidak ada jar atau apk di {image}"
    with tempfile.TemporaryDirectory() as temp:
        dexes = []
        for number, archive in enumerate(archives):
            with zipfile.ZipFile(archive) as z:
                for name in z.namelist():
                    if name.startswith("classes") and name.endswith(".dex"):
                        dexes.append(pathlib.Path(temp, f"{number}-{name}"))
                        dexes[-1].write_bytes(z.read(name))
        # Nama pendek dan cwd=temp supaya baris perintah Windows tidak terlalu panjang.
        subprocess.run(["cargo", "build", "--release", "-q", "-p", "orata-vm"], check=True)
        target = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve()
        command = [str(target / "release" / "orata-vm"), "natives"]
        if log:
            command += ["--log", str(pathlib.Path(log).resolve())]
        with open(result, "wb") as out:
            subprocess.run(command + [d.name for d in dexes], check=True, cwd=temp, stdout=out)
    lines = pathlib.Path(result).read_text(encoding="utf-8").splitlines()
    present = sum(line.startswith("ada\t") for line in lines)
    at_boot = sum(line.split("\t")[1] == "ya" for line in lines)
    print(f"{len(archives)} arsip, {len(dexes)} DEX, {len(lines)} native, "
          f"{present} ada, {len(lines) - present} belum, {at_boot} dipanggil saat boot")


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    main(*sys.argv[1:])
