# Arkheos

> 26 Aralık 2026'da yazıldı, QEMU'da sınandı; gerçek bilgisayarda denenmedi. İşlevlerin tam listesi ve dersler
> sistemin içindedir: `help` > Arkheos (`disk/Doc/Arkheos.DD`).

Arkheos, AthenaOs'un betik dilidir: Linux'ta Bash ne işe yararsa burada o işe yarar. Dosyaları toplu taşımak,
metin ayıklamak, sayfa indirmek, birkaç komutu art arda çalıştırmak gibi küçük araçlar için yazılır. Sözcükleri
Türkçedir, yazımı Ruby'ye benzer: tür yazılmaz, bellek kendiliğinden temizlenir. Adı Yunanca *arkhe* sözcüğünden gelir: ilk, başlangıç, temel.

HolyP'nin yerini almaz. Oyun, çizim ve sistem işleri HolyP ile; dosya, metin ve internet araçları Arkheos ile
yazılır. Dosya uzantısı `.motorice`.

## Nasıl görünür

```ruby
# Yedekle.motorice: notları yedekler. Kullanım: arkheos Yedekle /Home/Yedek
hedef = argümanlar[0] veya "/Home/Yedek"
klasör_aç hedef

her d içinde dosyalar("/Home/*.txt")
  kopyala d.yol, "#{hedef}/#{d.ad}"
  yaz "#{d.ad} kopyalandı"
son

$ ls #{hedef}
```

```ruby
# İçinde "hata" geçen satırları bir dosyaya yazar
oku("/Home/gunluk.txt") | satırlar | içeren("hata") | kaydet("/Home/hatalar.txt")
```

```ruby
# Büyük dosyaları listeler
sınır = 1000

her d içinde dosyalar("/Home")
  eğer d.boy > sınır
    yaz "#{d.ad}: #{d.boy} bayt"
  son
son
```

```ruby
işlev selam(ad, kez = 1)
  kez.kere yap
    yaz "Merhaba #{ad}"
  son
son

selam "Ayşe", 3

notlar = {"Ali": 70, "Ayşe": 95}
geçen = notlar.seç yap |ad, not| not >= 80 son
yaz geçen.anahtarlar.birleştir(", ")
```

## Betik özellikleri

- **Kabuk komutu:** `$` ile başlayan satır AthenaOs kabuğunda çalışır: `$ ls /Home`. Çıktısı `$(ls /Home)` ile
  metin olarak alınır. `ls` gibi kısa komutlarda `#{...}` tek parça sayılır, boşluklu ad bölünmez. HolyP satırında
  metin değer yalnız tırnak içinde olur ve kaçışlanır; dosya adındaki yazı komut olarak çalışamaz.
- **Boru:** `a | f(b)`, `f(a, b)` demektir. Metin değil değer taşır; süreç açmaz.
- **Joker:** `dosyalar("/Home/*.txt")`.
- **Argümanlar:** `argümanlar` listesi; olmayan öğe `boş` verir.
- **Hata olunca durur:** Bash'in aksine başarısız bir işlev betiği durdurur ve satırını gösterir. `$` satırında
  yalnız derleme ya da çalışma hatası durdurur: `$ rm yok` uyarı yazıp geçer, `sil "yok"` durdurur.
  Sürmesi istenirse `dene ... kurtar ... son` kullanılır.
- **Kabukta tek satır:** `arkheos` yazınca satırlar tek tek denenebilir.

## Sözcükler

| Arkheos | Ruby | | Arkheos | Ruby |
|---|---|---|---|---|
| `eğer` | `if` | | `ve` `veya` `değil` | `and` `or` `not` |
| `yoksa eğer` | `elsif` | | `doğru` `yanlış` `boş` | `true` `false` `nil` |
| `yoksa` | `else` | | `döndür` | `return` |
| `iken` | `while` | | `dur` | `break` |
| `her x içinde y` | `for x in y` | | `geç` | `next` |
| `işlev` | `def` | | `dene` / `kurtar` | `begin` / `rescue` |
| `yap` | `do` | | `kullan "dosya"` | `require` |
| `son` | `end` | | | |

- `iken` koşuldan önce yazılır: `iken x < 10`.
- Sözcükler noktadan sonra serbesttir: `liste.son` listenin son öğesidir.
- Adlarda Türkçe harf kullanılır. Türkçe harfsiz yazım (`eger`, `islev`) kabul edilmez, hata iletisi doğrusunu
  söyler: `eger` için "`eğer` mi demek istedin?".

## Değerler

| Tür | Örnek |
|---|---|
| Sayı | `42` (64 bit), `3.14` |
| Metin | `"Merhaba #{ad}"`, UTF-8 |
| Liste | `[1, 2, 3]` |
| Sözlük | `{"ad": "Ali", "yaş": 20}`, ekleme sırasını korur |
| Mantık | `doğru`, `yanlış` |
| Boş | `boş` |
| Aralık | `1..5` (iki uç içinde), liste gibi dolaşılır |

- Koşulda yalnız `yanlış` ve `boş` yanlış sayılır; `0` ve `""` doğrudur (Ruby gibi).
- Tamsayı taşarsa program hata verir, sessizce başa sarmaz. `7 / 2` sonucu `3.5`, `6 / 2` sonucu `3`, `7 // 2` sonucu `3`.
- `büyük` ve `küçük` Türkçe kurala uyar: `"ılık iğne".büyük` sonucu `"ILIK İĞNE"`.

- Liste ve sözlük kopya gibi davranır: `b = a` sonrası `b`'yi değiştirmek `a`'yı etkilemez.
- Olmayan sıra ya da anahtar `[ ]` ile `boş` verir, `.alan` ile hata verir.
- İşlev dışarıdaki değişkeni okur, değiştiremez. Blok ise çevresindeki değişkenleri değiştirebilir.
- `yap` bloğu değişkene konamaz; yalnız onu bekleyen işleve verilir.

Kapsam dışı: sınıflar, çizim ve ses. Bunları isteyen program HolyP ile yazılır.

## Motor

HolyP'nin bayt kodu üstüne kurulmadı, kendi crate'idir (`crates/arkheos`, `no_std`, ağaç yürüten yorumlayıcı).
HolyP değişkenleri C gibi türü ve boyu belli bellek gözlerinde tutar; Arkheos'ta değer türünü yanında taşır ve
bellek başvuru sayımıyla temizlenir. Değerler kopya anlamlı olduğundan döngü kurulamaz, sızıntı olmaz.

- Dil dış dünyayı `Konak` ile görür. Sınamalarda bellek içi bir konak, sistemde `kernel/src/arkheos.rs` vardır.
- Bellek ve yığın çekirdekte bitemez: büyüyen her değer önce yer sorar, her çağrı kalan yığına bakar. Sonsuz
  özyineleme ve bellek dolması betik hatası olur, `dene` ile yakalanır.
- `$` komutları betiğin kendi HolyP oturumunda çalışır; ilk `$` satırında açılır.
- Yorumlayıcı belirli aralıkla sırayı bırakır; Ctrl+Alt+C keser, `dene` bunu yakalayamaz.
- Betik bitince pencerenin klasörü eski yerine döner.

## Yol haritası

1. **Dil** (bitti): ayrıştırıcı, yorumlayıcı, 72 işlev, Türkçe hata ve öneriler. Sınaması: `cargo test -p arkheos`.
2. **Sistem** (bitti): `arkheos` komutu ve kabuğu, `Ad.motorice` ile çalıştırma, `$`, F5, renklendirme, dosya ve
   internet. Sınaması: `GRUP=arkheos,arkheos2,arkheos3 tools/qemu_dene.py`.
3. **Öğretici ve paket** (bitti): sekiz ders, başvuru sayfası, `/Demo/Arkheos` araçları; her örnek QEMU'da çalışır
   (`GRUP=ders`). Dahili araçlar `/Arac` klasöründedir (`gorev`, `yedek`); oradaki her betik kabukta adıyla çalışır. HolyPKG `.motorice` kabul eder; örnek paketler `gunluk` ve `sayac`.
4. **Kullanım** (sırada): gerçek bilgisayarda deneme ve eksiklerin araçlar yazıldıkça eklenmesi. Aday işler:
   Sekme ile işlev adı tamamlama, açılışta kendiliğinden çalışan betik.
