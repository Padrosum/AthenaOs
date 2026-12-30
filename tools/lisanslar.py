#!/usr/bin/env python3
"""Çekirdeğe derlenen dış kitaplıkların lisans metinlerini standart çıktıya yazar (hazır sürümle dağıtılır)."""
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
HEDEF = "x86_64-unknown-uefi"


def cargo(*a):
    return subprocess.run(["cargo", *a], cwd=ROOT, check=True, capture_output=True, text=True).stdout


meta = json.loads(cargo("metadata", "--format-version", "1", "--locked", "--filter-platform", HEDEF))
paket = {p["id"]: p for p in meta["packages"]}
bag = {n["id"]: n for n in meta["resolve"]["nodes"]}
kok = next(i for i, p in paket.items() if p["name"] == "katharsisos")
gerek, sira = set(), [kok]
while sira:
    i = sira.pop()
    if i in gerek:
        continue
    gerek.add(i)
    for d in bag[i]["deps"]:
        # Yalnız derleme sırasında çalışanlar (build, dev, proc-macro) dağıtılmaz.
        makro = any("proc-macro" in t["kind"] for t in paket[d["pkg"]]["targets"])
        if not makro and any(k["kind"] is None for k in d["dep_kinds"]):
            sira.append(d["pkg"])

metinler, dosyasiz = {}, []
for p in sorted((paket[i] for i in gerek), key=lambda p: (p["name"], p["version"])):
    if p["source"] is None:
        continue
    dizin = pathlib.Path(p["manifest_path"]).parent
    ad = f"{p['name']} {p['version']} ({p['license']})"
    dosyalar = [f for f in sorted(dizin.iterdir()) if f.is_file() and f.name.upper().startswith(("LICEN", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE"))]
    if not dosyalar:
        dosyasiz.append(f"{ad}\n    yazarlar: {', '.join(p['authors']) or 'belirtilmemiş'}\n    {p['repository'] or 'https://crates.io/crates/' + p['name']}")
    for f in dosyalar:
        metinler.setdefault(f.read_text(errors="replace").strip(), []).append(f"{ad}: {f.name}")

cizgi = "=" * 78
TANZIL = "\n".join(s for s in (ROOT / "crates/kuran/veri/arapca.txt").read_text().splitlines() if s.startswith("#"))
print(f"""KatharsisOS, GPL-3.0-or-later lisanslıdır. Kaynağı: https://github.com/Padrosum/KatharsisOS
Yazı tipi TempleOS'un FontStd.HC dosyasındandır, kamu malıdır.
Bu dosya, sisteme derlenen dış yazılımların lisans metinleridir. Bütün kitaplıkların kaynağı
https://crates.io adresinde, tam sürümleri depodaki Cargo.lock dosyasındadır.

{cizgi}
crates/mt76 (Linux mt76 ve LeandrOS'tan uyarlandı)
{cizgi}
{(ROOT / 'crates/mt76/LICENSE.mt76').read_text().strip()}

{cizgi}
crates/i219 (Intel'in FreeBSD sürücüsünden uyarlandı)
{cizgi}
{(ROOT / 'crates/i219/LICENSE.intel').read_text().strip()}

{cizgi}
EFI/mediatek içindeki Wi-Fi firmware'i (yalnız USB imajında; KatharsisOS'un parçası değildir)
{cizgi}
{(ROOT / 'tools/kurulum/LICENCE.mediatek').read_text().strip()}

{cizgi}
Amiri ve Amiri Quran yazı tipleri (Amiri, Latin harflerine küçültülmüştür)
{cizgi}
{(ROOT / 'crates/dizgi/font/OFL.txt').read_text().strip()}

{cizgi}
Kur'an metni (Tanzil Project, CC BY 3.0) ve meal
{cizgi}
{TANZIL}

{(ROOT / 'crates/kuran/veri/KAYNAK.md').read_text().strip()}""")
for metin, kimler in metinler.items():
    print(f"\n{cizgi}\n" + "\n".join(kimler) + f"\n{cizgi}\n{metin}")
if dosyasiz:
    print(f"\n{cizgi}\nPaketinde lisans dosyası olmayanlar; lisans adı yanında, metni yukarıdadır\n{cizgi}\n" + "\n".join(dosyasiz))
print(f"{len(gerek)} paket, {len(metinler)} metin, {len(dosyasiz)} dosyasız", file=sys.stderr)
