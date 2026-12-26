# Arkheos

> Tasarım taslağı, 26 Aralık 2026. Kodu yok; 1.0'dan sonra yazılacak.

Arkheos, AthenaOs'un betik dilidir: Linux'ta Bash ne işe yararsa burada o işe yarar. Dosyaları toplu taşımak,
metin ayıklamak, sayfa indirmek, birkaç komutu art arda çalıştırmak gibi küçük araçlar için yazılır. Sözcükleri
Türkçedir, yazımı Ruby'ye benzer: tür yazılmaz, bellek kendiliğinden temizlenir. Adı Yunanca *arkhe* sözcüğünden gelir: ilk, başlangıç, temel.

HolyP'nin yerini almaz. Oyun, çizim ve sistem işleri HolyP ile; dosya, metin ve internet araçları Arkheos ile
yazılır. Dosya uzantısı `.motorice`.

## Nasıl görünür

```ruby
# Yedekle.motorice: notları yedekler. Kullanım: arkheos Yedekle.motorice /Home/Yedek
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
  metin olarak alınır. `#{...}` içindeki değer tek parça sayılır, boşluklu dosya adı bölünmez.
- **Boru:** `a | f(b)`, `f(a, b)` demektir. Metin değil değer taşır; süreç açmaz.
- **Joker:** `dosyalar("/Home/*.txt")`.
- **Argümanlar:** `argümanlar` listesi; olmayan öğe `boş` verir.
- **Hata olunca durur:** Bash'in aksine başarısız bir komut ya da işlev betiği durdurur ve satırını gösterir.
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
| Blok | `yap \|x\| x * 2 son` |

- Koşulda yalnız `yanlış` ve `boş` yanlış sayılır; `0` ve `""` doğrudur (Ruby gibi).
- Tamsayı taşarsa program hata verir, sessizce başa sarmaz. `7 / 2` sonucu `3.5`, `7 // 2` sonucu `3`.
- `büyük` ve `küçük` Türkçe kurala uyar: `"ılık iğne".büyük` sonucu `"ILIK İĞNE"`.

## İlk sürüm

- Yukarıdaki sözcükler ve değerler, varsayılan parametreler.
- **Metin:** `boy büyük küçük böl kırp içerir değiştir sayıya`
- **Liste ve sözlük:** `ekle çıkar sırala ters seç dönüştür topla birleştir anahtarlar`
- **Boru:** `satırlar içeren sırala say ilk`
- **Dosya:** `oku kaydet ekle_dosyaya dosyalar var_mı kopyala taşı sil klasör_aç`
- **Sistem:** `yaz sor argümanlar tarih bekle indir çık` ve `$` komutları
- Hata iletileri Türkçedir; satırı ve yerini gösterir, kabuk ipuçlarındaki gibi öneri verir.

Kapsam dışı: sınıflar, çizim ve ses. Bunları isteyen program HolyP ile yazılır.

## Sistemde yeri

- `arkheos` kabuğu açar, `arkheos Arac.motorice` dosyayı çalıştırır. Editörde F5 `.motorice` dosyasını tanır.
- HolyPKG `.motorice` dosyalarını da kabul eder (`paket.rb` ve `disk/Lib/Pkg.HC` değişir).

## Motor

HolyP'nin bayt kodu üstüne **kurulmaz**, kendi crate'i olur (`crates/arkheos`). HolyP değişkenleri C gibi türü ve
boyu belli bellek gözlerinde tutar, `MAlloc` belleğini programcı geri verir. Arkheos'ta ise değer türünü yanında
taşır ve bellek kendiliğinden temizlenir. İkisini aynı makineye sığdırmak HolyP'yi yavaşlatır ve karıştırır.

- Yorumlayıcı `no_std`, dış bağımlılığı yok; Linux'ta birim sınamalarıyla denenir.
- Bellek başvuru sayımıyla (`Rc`) temizlenir. Birbirini gösteren listeler sızabilir; program kapanınca hepsi
  geri alınmalıdır.
- Çekirdek işlevleri bugün HolyP `Vm`'i ile çağrılır (`HostFn`). İlk sürüm yalnız gereken işlevleri kendi
  tablosuna alır. `$` komutları HolyP oturumunda çalışır; çıktının nasıl yakalanacağı 2. aşamada denenecek.
- Uzun döngü öteki pencereleri durdurmamalı: yorumlayıcı belirli aralıkla sırayı bırakır, Ctrl+Alt+C keser.

## Aşamalar

1. **Dil:** ayrıştırıcı ve yorumlayıcı, Linux'ta çalışır. Bitti: bu sayfadaki örnekler sınamadan geçer.
2. **Sistem:** kabuk komutu, F5, dosya ve ağ işlevleri. Bitti: QEMU'da `.motorice` dosyası yazılıp çalıştırılır.
3. **Öğretici ve paket:** sistemin içinde, `help` sayfasından açılan Türkçe öğretici; başvuru sayfası
   `/Doc/Arkheos.DD`; HolyPKG desteği ve iki örnek paket. Bitti: hiç betik yazmamış biri öğreticinin sonunda
   kendi aracını yazmış olur; derslerdeki her örnek QEMU'da sınanır.

Öğretici taslağı, her ders kısa ve denenebilir: 1. `yaz` ve değişkenler, 2. `eğer`, 3. `her` ve `iken`,
4. dosyalar, 5. metin ve borular, 6. `$` komutları, 7. argümanlar ve hatalar, 8. kendi aracın.
