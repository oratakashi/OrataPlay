#!/usr/bin/env python3
"""Ambil bagian system image yang dipakai OrataPlay dari hasil build LineageOS (P2-01).

Jalankan di Linux/WSL:
    python3 extract.py ~/android/lineage/out/target/product/emu64x ~/android/orata-image

Hasil: file dengan tata letak seperti di perangkat, FILES.txt, bootclasspath.txt,
boot/ (DEX boot classpath berurutan, untuk `orata-vm run --boot`), NOTICE.txt, dan
LISENSI.md.
"""

import glob
import gzip
import hashlib
import os
import re
import shutil
import sys
import xml.etree.ElementTree as ET
import zipfile

# Aplikasi yang boleh ikut. Selain ini tidak ada APK aplikasi di hasil.
APPS = [
    "system_ext/priv-app/Settings/Settings.apk",
    "system/priv-app/DocumentsUI/DocumentsUI.apk",
    "system/priv-app/ExternalStorageProvider/ExternalStorageProvider.apk",
]

# Pola relatif terhadap folder product. Setiap pola wajib cocok minimal satu file.
PATTERNS = APPS + [
    # Resource framework, dan library bersama yang dipakai Settings.
    "system/framework/framework-res.apk",
    "system/framework/org.lineageos.platform.jar",
    "system/framework/org.lineageos.platform-res.apk",
    "system/framework/org.apache.http.legacy.jar",
    # Overlay resource untuk framework dan aplikasi di atas.
    "product/overlay/framework-res__*.apk",
    "product/overlay/Settings__*.apk",
    "product/overlay/DocumentsUIOverlay.apk",
    # Compat change tiap aplikasi, yang di Android dibaca `platform_compat`.
    "system/etc/compatconfig/*.xml",
    "system_ext/etc/compatconfig/*.xml",
    "apex/*/etc/compatconfig/*.xml",
    # Font.
    "system/fonts/*",
    "system/etc/fonts.xml",
    "system/etc/font_fallback.xml",
    "product/etc/fonts_customization.xml",
    # Data ICU dan zona waktu.
    "apex/com.android.i18n/etc/**",
    "apex/com.android.tzdata/etc/**",
    # Sertifikat root untuk TLS (C14 di Plan).
    "apex/com.android.conscrypt/cacerts/*",
]

# Hanya untuk file tanpa meta_lic: jenis ditebak dari isi teks NOTICE.
GUESSES = [
    ("Apache-2.0", r"Apache License\s*,?\s*Version 2\.0"),
    ("GPL", r"GNU GENERAL PUBLIC LICENSE|GNU General Public License"),
    ("LGPL", r"GNU (LESSER|LIBRARY) GENERAL PUBLIC"),
    ("MPL", r"Mozilla Public License|Netscape Public License"),
    ("EPL", r"Eclipse Public License"),
    ("OFL-1.1", r"SIL OPEN FONT LICENSE"),
    ("Unicode", r"UNICODE.{0,40}LICENSE|ICU License"),
    ("MIT", r"Permission is hereby granted, free of charge"),
    ("BSD", r"Redistribution and use in source and binary forms"),
    ("SDK Android", r"Android Software Development Kit License"),
]


def guess(text):
    kinds = [name for name, pattern in GUESSES if re.search(pattern, text, re.I)]
    if "OFL-1.1" in kinds and "MIT" in kinds:
        kinds.remove("MIT")  # Teks OFL memakai kalimat pembuka yang sama dengan MIT.
    return kinds or ["Lainnya"]


def read_notices(product):
    """{path perangkat: set(teks)} dari NOTICE.xml.gz tiap partisi."""
    found = {}
    for part in ("system", "system_ext", "product"):
        with gzip.open(f"{product}/{part}/etc/NOTICE.xml.gz") as f:
            # Teks lisensi membawa karakter kontrol (form feed) yang tidak sah di XML.
            root = ET.fromstring(re.sub(rb"[\x00-\x08\x0b\x0c\x0e-\x1f]", b"", f.read()))
        content = {e.get("contentId"): e.text or "" for e in root.iter("file-content")}
        for e in root.iter("file-name"):
            found.setdefault(e.text.strip(), set()).add(content[e.get("contentId")])
    return found


def boot_jars(product):
    """Urutan boot classpath dari classpaths/bootclasspath.pb: ART, framework, i18n, APEX lain."""
    pbs = [f"{product}/{p}/etc/classpaths/bootclasspath.pb" for p in ("system", "system_ext")]
    pbs += sorted(glob.glob(f"{product}/apex/*/etc/classpaths/bootclasspath.pb"))
    found = []
    for pb in pbs:
        if os.path.exists(pb):
            with open(pb, "rb") as f:
                found += [m.decode() for m in re.findall(rb"/(?:system|system_ext|apex)/[\w./@-]+?\.jar", f.read())]
    jars = list(dict.fromkeys(found))
    assert jars, "boot classpath kosong"
    return sorted(jars, key=lambda j: 0 if j.startswith("/apex/com.android.art/") else 1)


def write_boot(out, jars):
    """DEX tiap boot jar ke boot/, dinomori supaya urut nama sama dengan urutan classpath."""
    os.makedirs(f"{out}/boot")
    written = []
    for at, jar in enumerate(jars):
        name = os.path.basename(jar)[:-4]
        with zipfile.ZipFile(f"{out}{jar}") as z:
            dex = [n for n in z.namelist() if re.fullmatch(r"classes\d*\.dex", n)]
            dex.sort(key=lambda n: int(n[7:-4] or 1))
            for part, entry in enumerate(dex):
                target = f"boot/{at:03}-{name}-{part:02}.dex"
                with open(f"{out}/{target}", "wb") as f:
                    f.write(z.read(entry))
                written.append(target)
    assert written, "tidak ada DEX di boot classpath"
    return written


def source_path(product, device_path):
    """Path di folder product untuk sebuah path perangkat."""
    rel = device_path.lstrip("/")
    # Build eng memasang APEX ART varian debug di /apex/com.android.art.
    if rel.startswith("apex/com.android.art/") and not os.path.exists(f"{product}/{rel}"):
        rel = rel.replace("com.android.art", "com.android.art.debug", 1)
    return rel


def collect(product, jars):
    """Map path tujuan -> path sumber, keduanya relatif."""
    files = {j.lstrip("/"): source_path(product, j) for j in jars}
    for pattern in PATTERNS:
        hits = [p for p in glob.glob(f"{product}/{pattern}", recursive=True) if os.path.isfile(p)]
        assert hits, f"tidak ada file untuk {pattern}"
        for hit in hits:
            rel = os.path.relpath(hit, product).replace(os.sep, "/")
            files[rel] = rel
    return files


class Metadata:
    """Lisensi per file dari file meta_lic milik build Soong."""

    def __init__(self, product):
        self.out = os.path.normpath(f"{product}/../../..")
        self.root = os.path.dirname(self.out)
        self.target = f"out/target/product/{os.path.basename(product)}"
        self.targets, self.installed, self.named = {}, {}, {}
        for path in glob.glob(f"{self.out}/soong/.intermediates/**/meta_lic", recursive=True):
            with open(path, encoding="utf-8", errors="replace") as f:
                text = f.read()
            key = os.path.relpath(path, self.root)
            fields = lambda name: re.findall(rf'(?m)^{name}:\s*"([^"]*)"', text)
            static = [m[1] for m in re.finditer(r"deps\s*:?\s*\{([^}]*)\}", text) if '"static"' in m[1]]
            self.targets[key] = (
                fields("license_kinds"), fields("license_texts"), fields("projects"),
                [d for block in static for d in re.findall(r'file:\s*"([^"]*)"', block)])
            for installed in fields("installed"):
                self.installed.setdefault(installed, []).append(key)
            for name in fields("module_name"):
                self.named.setdefault(name, []).append(key)
        assert self.targets, "tidak ada meta_lic"

    def of(self, src):
        """(jenis, teks, project) per target, untuk satu file dan semua library statis di dalamnya."""
        # Untuk jar di dalam APEX, path terpasang menunjuk ke meta_lic APEX, bukan jar-nya.
        if src.startswith("apex/") and src.endswith(".jar"):
            queue = list(self.named.get(os.path.basename(src)[:-4], []))
        else:
            queue = list(self.installed.get(f"{self.target}/{src}", []))
            if not queue and src.endswith(".jar"):
                queue = list(self.named.get(os.path.basename(src)[:-4], []))
        seen = set(queue)
        while queue:
            kinds, texts, projects, deps = self.targets[queue.pop()]
            yield kinds, texts, projects
            for dep in deps:
                if dep in self.targets and dep not in seen:
                    seen.add(dep)
                    queue.append(dep)


def write_licenses(product, files, out):
    meta, notices = Metadata(product), read_notices(product)
    exact, guessed, texts, inline, unknown = {}, {}, {}, {}, []
    for dest, src in sorted(files.items()):
        found = False
        for kinds, target_texts, projects in meta.of(src):
            for kind in kinds:
                found = True
                exact.setdefault(kind.removeprefix("SPDX-license-identifier-"), {}).setdefault(dest, set()).update(projects)
            for text in target_texts:
                # Bentuknya bisa "path:nama paket".
                texts.setdefault(text.split(":")[0], set()).add(dest)
        if found:
            continue
        # NOTICE mencatat isi APEX sebagai file .apex utuh.
        m = re.match(r"apex/([^/]+)/", src)
        key = f"/system/apex/{m[1]}.apex" if m else f"/{src}"
        for text in notices.get(key, ()):
            inline.setdefault(text, set()).add(dest)
            for kind in guess(text):
                guessed.setdefault(kind, {}).setdefault(dest, set())
        if key not in notices:
            unknown.append(dest)

    with open(f"{out}/NOTICE.txt", "w", encoding="utf-8") as f:
        for path, dests in sorted(texts.items()):
            with open(f"{meta.root}/{path}", encoding="utf-8", errors="replace") as source:
                f.write(f"==== {path}\n" + "\n".join(sorted(dests)) + f"\n\n{source.read()}\n\n")
        for text, dests in sorted(inline.items(), key=lambda t: sorted(t[1])):
            f.write(f"==== {', '.join(guess(text))}\n" + "\n".join(sorted(dests)) + f"\n\n{text}\n\n")

    with open(f"{out}/LISENSI.md", "w", encoding="utf-8") as f:
        f.write("# Lisensi isi system image\n\nDibuat `extract.py`. Teks lengkapnya ada di `NOTICE.txt` di samping "
                "image. `legacy_*` adalah golongan Soong untuk lisensi tanpa pengenal SPDX.\n")
        for title, groups in (("Tercatat di metadata build (`meta_lic`)", exact),
                              ("Ditebak dari teks `NOTICE.xml.gz` (untuk APEX, mencakup seluruh APEX)", guessed)):
            f.write(f"\n## {title}\n")
            for kind, dests in sorted(groups.items()):
                f.write(f"\n### {kind} ({len(dests)} file)\n\n")
                fonts = [d for d in dests if d.startswith("system/fonts/")]
                certs = [d for d in dests if "/cacerts/" in d]
                for dest in sorted(set(dests) - set(fonts) - set(certs)):
                    # Untuk copyleft, sebut sumbernya.
                    via = sorted(dests[dest]) if re.search("GPL|MPL|EPL", kind) else []
                    f.write(f"- `{dest}`" + (f" (dari {', '.join(via)})" if via else "") + "\n")
                for group, where in ((fonts, "system/fonts/"), (certs, "apex/com.android.conscrypt/cacerts/")):
                    if group:
                        f.write(f"- {len(group)} file di `{where}`\n")
        if unknown:
            f.write("\n## Tanpa catatan lisensi di build\n\n" + "".join(f"- `{d}`\n" for d in unknown))
    return len(exact.keys() | guessed.keys()), unknown


def main(product, out):
    jars = boot_jars(product)
    files = collect(product, jars)
    assert not os.path.exists(out) or not os.listdir(out), f"{out} tidak kosong"
    total, listing = 0, []
    for dest, src in sorted(files.items()):
        target = f"{out}/{dest}"
        os.makedirs(os.path.dirname(target), exist_ok=True)
        shutil.copyfile(f"{product}/{src}", target)
        with open(target, "rb") as f:
            digest = hashlib.sha256(f.read()).hexdigest()
        size = os.path.getsize(target)
        total += size
        listing.append(f"{digest}  {size:>10}  {dest}")

    for dest in write_boot(out, jars):
        with open(f"{out}/{dest}", "rb") as f:
            data = f.read()
        total += len(data)
        listing.append(f"{hashlib.sha256(data).hexdigest()}  {len(data):>10}  {dest}")

    kinds, unknown = write_licenses(product, files, out)

    for name, lines in (("FILES.txt", listing), ("bootclasspath.txt", jars)):
        with open(f"{out}/{name}", "w") as f:
            f.write("\n".join(lines) + "\n")

    apks = sorted(d for d in files if d.endswith(".apk") and "/overlay/" not in d and "/framework/" not in d)
    assert apks == sorted(APPS), f"aplikasi tak terduga: {apks}"
    print(f"{len(files)} file, {total / 2**20:.0f} MiB, {len(jars)} boot jar, "
          f"{kinds} jenis lisensi, {len(unknown)} file tanpa lisensi tercatat")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*(os.path.expanduser(a).rstrip("/") for a in sys.argv[1:]))
