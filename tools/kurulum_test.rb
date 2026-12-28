#!/usr/bin/env ruby
# frozen_string_literal: true
# Kurulum aracının sınamaları: `ruby tools/kurulum_test.rb`
#
# Gerçek bir aygıta dokunmaz, sudo çalıştırmaz. İmaj dosyaları kullanılır; "aygıt" yolu için
# lsblk çıktısı uydurulur, kök komutları kaydedilir ve /dev/sdz yerine imaj dosyası konur.
# minitest her Ruby kurulumunda gelmediği için küçük bir düzenek kendi içinde.
require "json"
require "stringio"
require "tmpdir"
require_relative "kurulum"
require_relative "kurulum/kopru"

SINAMALAR = []
def sinama(ad, &blok) = SINAMALAR << [ad, blok]

class Basarisiz < StandardError; end

def dogrula(kosul, ileti = "koşul sağlanmadı")
  raise Basarisiz, ileti unless kosul
end

# İleti yalnız hata olunca kurulur: büyük dizgileri `inspect` etmek saniyeler sürer.
def esit(beklenen, gelen)
  return if beklenen == gelen

  raise Basarisiz, "beklenen #{beklenen.inspect[0, 300]}, gelen #{gelen.inspect[0, 300]}"
end

def hata_bekle(parca)
  yield
rescue Kurulum::Hata => e
  dogrula(e.message.include?(parca), "başka hata: #{e.message}")
else
  raise Basarisiz, "hata bekleniyordu: #{parca}"
end

K = Kurulum

# --- uydurma disk ve komut kaydı -------------------------------------------

def lsblk_disk(ad, ek = {})
  { "name" => ad, "path" => "/dev/#{ad}", "type" => "disk", "size" => 8 * K::GIB, "rm" => true, "ro" => false,
    "tran" => "usb", "model" => "Sınama Belleği", "serial" => "S-#{ad}", "label" => nil, "fstype" => nil,
    "uuid" => nil, "mountpoints" => [], "log-sec" => 512 }.merge(ek)
end

def lsblk_bolum(ad, ek = {})
  lsblk_disk(ad, { "type" => "part", "size" => K::GIB, "model" => nil, "serial" => nil }.merge(ek))
end

# Kök gerektiren her şey burada durur. `diskler` sırayla verilen lsblk cevaplarıdır;
# sonuncusu yinelenir.
class SahteKomut < K::Komut
  YALNIZ_KAYIT = %w[wipefs blockdev udevadm sync umount setfacl -v].freeze

  attr_reader :kayit
  attr_accessor :mesgul

  def initialize(diskler, imaj: nil)
    super(K::Ekran.new(StringIO.new, StringIO.new))
    @diskler = diskler
    @imaj = imaj
    @kayit = []
  end

  def var?(_) = true
  def kok_onek = ["sudo"]

  def isle(argv, girdi)
    @kayit << argv
    komut = argv.first == "sudo" ? argv.drop(1) : argv
    if komut.first == "lsblk"
      liste = @diskler.size > 1 ? @diskler.shift : @diskler.first
      return [JSON.generate("blockdevices" => liste), "", true]
    end
    return ["", "meşgul", false] if komut.first == "umount" && mesgul
    return ["", "", true] if YALNIZ_KAYIT.include?(komut.first)
    return ["", "", true] if komut.first == "fsck.fat" && komut.last.start_with?("/dev/")

    # Güvenlik: gerçek bir aygıt adı buradan asla geçemez.
    raise Basarisiz, "gerçek aygıta komut: #{komut}" if komut.any? { |a| a.match?(%r{/dev/(?!sdz)(sd|nvme|mmc|vd)}) }

    super(komut.map { |a| a.gsub("/dev/sdz", @imaj.to_s) }, girdi)
  end

  # Aygıta dokunan komutlar (sırayla).
  def yazanlar
    kayit.filter_map do |a|
      k = a.first == "sudo" ? a.drop(1) : a
      next "dd" if k.first == "dd" && k.any? { |x| x.start_with?("of=/dev/") }
      next k.first if %w[wipefs umount setfacl].include?(k.first)
      next "sfdisk" if k.first == "sfdisk" && !k.include?("-J")
      next k[3] if %w[mcopy mren mdel mmd].include?(k[3]) && k.any? { |x| x.start_with?("/dev/sdz@@") }
    end
  end
end

# --- yardımcılar ------------------------------------------------------------

$gecici = nil
# Sınamalar bu bilgisayardaki pakete bağlı kalmasın; isteyen sınama kendi klasörünü verir.
ENV["KATHARSIS_FIRMWARE"] = "/yok"
def yol(ad) = File.join($gecici, ad)

def efi_dosyasi(ad, icerik = ad)
  yol(ad).tap { |y| File.binwrite(y, "MZ#{icerik}".b * 5000) }
end

# Aracı komut satırından çağırır; [çıkış kodu, ekran].
def arac(*argv, girdi: "", komut: nil, tty: false)
  giris = StringIO.new(girdi)
  giris.define_singleton_method(:tty?) { tty }
  cikis = StringIO.new
  ekran = K::Ekran.new(giris, cikis)
  komut ||= K::Komut.new(ekran)
  [K.calistir(argv, ekran: ekran, komut: komut), cikis.string]
end

def basarili(*argv, **ek)
  kod, cikti = arac(*argv, **ek)
  dogrula(kod.zero?, "çıkış #{kod}:\n#{cikti}")
  cikti
end

def imaj(ad, mb = 200, *ek)
  yol(ad).tap { |y| basarili("imaj", y, "--boyut", mb.to_s, "--efi", efi_dosyasi("#{ad}.efi"), *ek) }
end

def birim(img, yazilir: false)
  blok = K::DosyaBlok.new(img, yazilir: yazilir)
  [K.veri_birimi(K::Komut.new(K::Ekran.new), blok), blok]
end

def dosyalar(img)
  b, blok = birim(img)
  liste = {}
  b.gez { |p, g| liste[p.join("/")] = g.klasor? ? :klasor : b.oku(g).force_encoding("UTF-8") }
  blok.kapat
  liste
end

def koy(img, dosyalar)
  b, blok = birim(img, yazilir: true)
  dosyalar.each { |ad, veri| b.yaz(ad.split("/"), veri.b) }
  b.bitir
  blok.kapat
end

def fsck(img, konum, boyu)
  kopya = yol("bolum.fsck")
  File.open(img, "rb") { |f| f.seek(konum) && File.binwrite(kopya, f.read(boyu)) }
  cikti = IO.popen(["fsck.fat", "-n", kopya], err: %i[child out], &:read)
  dogrula($?.success?, "fsck.fat: #{cikti}")
end

def tablo(img) = JSON.parse(IO.popen(["sfdisk", "-J", img], &:read))["partitiontable"]

def mtools(*argv) = IO.popen([{ "LC_ALL" => "C.UTF-8", "MTOOLS_SKIP_CHECK" => "1" }, *argv], "rb", &:read)

TURKCE = {
  "ş.txt" => "kısa", "ışık" => "dotless", "isik" => "noktalı", "ü" => "u", "İĞÜŞÖÇ.HC" => "büyük",
  "çay.HC" => "çay", "İğde çiçeği ışık dosyasının epey uzun adı.txt" => "ağaç", ".gizli" => "g",
  "a[1].txt" => "köşeli", "Klasör/iç/boş.txt" => "", "Klasör/büyük.bin" => "ğ" * 40_000
}.freeze

# --- disk seçimi ------------------------------------------------------------

sinama "disk süzgeci: yalnız çıkarılabilir ya da USB, sistem diski asla" do
  diskler = [
    lsblk_disk("nvme0n1", "tran" => "nvme", "rm" => false,
                          "children" => [lsblk_bolum("nvme0n1p1", "mountpoints" => ["/"])]),
    lsblk_disk("sda", "tran" => "sata", "rm" => false),
    lsblk_disk("loop0", "type" => "loop"),
    lsblk_disk("sr0", "type" => "rom"),
    lsblk_disk("sdb", "ro" => true),
    lsblk_disk("sdc", "size" => 64 * K::MIB),
    lsblk_disk("sdd", "size" => 3 << 40),
    lsblk_disk("sde", "log-sec" => 4096),
    lsblk_disk("sdf", "children" => [lsblk_bolum("sdf1", "mountpoints" => ["/home"])]),
    lsblk_disk("sdg", "children" => [lsblk_bolum("sdg1", "mountpoints" => ["[SWAP]"])]),
    lsblk_disk("sdh", "children" => [lsblk_bolum("sdh1", "mountpoints" => ["/boot/efi"])]),
    lsblk_disk("sdi", "children" => [lsblk_bolum("sdi1", "fstype" => "LVM2_member")]),
    lsblk_disk("sdj", "children" => [lsblk_bolum("sdj1", "children" => [lsblk_bolum("kök", "type" => "crypt")])]),
    lsblk_disk("sdk", "children" => [lsblk_bolum("sdk1", "uuid" => "BTRFS-1", "fstype" => "btrfs")]),
    lsblk_disk("sdl", "tran" => "sata", "rm" => false,
                      "children" => [lsblk_bolum("sdl1", "uuid" => "BTRFS-1", "mountpoints" => ["/veri"])]),
    lsblk_disk("sdu", "children" => [lsblk_bolum("sdu1", "mountpoints" => ["/run/media/ali/USB"])]),
    lsblk_disk("sdv", "rm" => false), # USB harici disk
    lsblk_disk("mmcblk0", "tran" => "mmc") # çıkarılabilir kart
  ]
  a = K::Aygitlar.new(SahteKomut.new([diskler]))
  esit %w[sdu sdv mmcblk0], a.uygunlar(en_az: K::EN_AZ_DISK).map(&:ad)
  hata_bekle("sistem kullanıyor") { a.sec("/dev/sdf") }
  hata_bekle("bütün diski verin: /dev/sdu") { a.sec("/dev/sdu1") }
  hata_bekle("bulunamadı") { a.sec("/dev/sdq") }
  hata_bekle("salt okunur") { a.sec("sdb") }
end

sinama "yazmadan önce yeniden denetim: ad değişmiş, iki eş, çıkarılmış, bağlanmış" do
  sdb = lsblk_disk("sdb", "serial" => "AYNI")
  eski = K::Aygit.new(sdb)
  dene = ->(liste) { K::Aygitlar.new(SahteKomut.new([liste])).yeniden_denetle(eski) }
  esit "/dev/sdb", dene.([sdb]).yol
  hata_bekle("aygıt adı değişmiş") { dene.([sdb.merge("name" => "sdc", "path" => "/dev/sdc")]) }
  hata_bekle("2 aygıt") { dene.([sdb, sdb.merge("path" => "/dev/sdc")]) }
  hata_bekle("artık takılı değil") { dene.([lsblk_disk("sdb", "serial" => "BAŞKA")]) }
  hata_bekle("yeniden bağlanmış") do
    dene.([sdb.merge("children" => [lsblk_bolum("sdb1", "mountpoints" => ["/run/media/x"])])])
  end
  hata_bekle("sistem kullanıyor") do
    dene.([sdb.merge("children" => [lsblk_bolum("sdb1", "mountpoints" => ["/"])])])
  end
end

sinama "yerleşim: olağan 4 GB, --tumu diskin kalanı, küçük disk reddedilir" do
  esit 4 * K::GIB, K::Yerlesim.sec(32 * K::GIB, tumu: false).veri_boyu
  esit 32 * K::GIB - 66 * K::MIB, K::Yerlesim.sec(32 * K::GIB, tumu: true).veri_boyu
  esit 134 * K::MIB, K::Yerlesim.sec(200 * K::MIB, tumu: false).veri_boyu
  hata_bekle("çok küçük") { K::Yerlesim.sec(100 * K::MIB, tumu: true) }
end

# --- imaj, FAT32 ------------------------------------------------------------

sinama "imaj: GPT, iki bölüm, etiketler, fsck, EFI özeti; var olanın üstüne yazmaz" do
  img = imaj("a.img")
  t = tablo(img)
  esit "gpt", t["label"]
  veri, esp = t["partitions"]
  esit [2048, K::VERI_TURU], [veri["start"], veri["type"]]
  esit [K::ESP_TURU, 131_072], [esp["type"], esp["size"]]
  esit 200 * 2048 - 2048, esp["start"] + esp["size"]
  esit "ATHENAOS", birim(img)[0].etiket
  t2 = "#{img}@@#{esp["start"] * 512}"
  esit " Volume label is ATHENA_EFI", mtools("mlabel", "-s", "-i", t2, "::").lines.first.rstrip
  esit File.binread(yol("a.img.efi")), mtools("mtype", "-i", t2, "::/EFI/BOOT/BOOTX64.EFI")
  esit Digest::SHA256.file(yol("a.img.efi")).hexdigest, mtools("mtype", "-i", t2, "::/EFI/BOOT/BOOTX64.SHA").strip
  fsck(img, K::MIB, veri["size"] * 512)
  fsck(img, esp["start"] * 512, esp["size"] * 512)
  esit [], Dir.glob("#{img}.yarim*")
  dogrula basarili("denetle", img).include?("sağlam")

  once = Digest::SHA256.file(img).hexdigest
  kod, cikti = arac("imaj", img, "--efi", yol("a.img.efi"))
  esit 1, kod
  dogrula cikti.include?("zaten var"), cikti
  esit once, Digest::SHA256.file(img).hexdigest
  dogrula arac("imaj", "/dev/sdz", "--efi", yol("a.img.efi"))[1].include?("/dev altına")
end

sinama "denetle bozulmuş EFI dosyasını yakalar" do
  img = imaj("boz.img")
  t2 = "#{img}@@#{tablo(img)["partitions"][1]["start"] * 512}"
  File.binwrite(yol("boz.efi"), "MZbozuk")
  mtools("mcopy", "-D", "o", "-i", t2, yol("boz.efi"), "::/EFI/BOOT/BOOTX64.EFI")
  kod, cikti = arac("denetle", img)
  esit 1, kod
  dogrula cikti.include?("uyuşmuyor"), cikti
end

sinama "FAT32: Türkçe adlar, üstüne yazma, büyüyen klasör; fsck temiz" do
  img = imaj("f.img")
  koy(img, TURKCE)
  cok = (1..150).to_h { |i| ["Çok/dosya numarası #{i}.txt", i.to_s] }
  koy(img, cok)
  koy(img, "ş.txt" => "yeni içerik" * 1000, "Klasör/büyük.bin" => "küçüldü")
  d = dosyalar(img)
  TURKCE.merge(cok, "ş.txt" => "yeni içerik" * 1000, "Klasör/büyük.bin" => "küçüldü")
        .each { |ad, veri| esit veri, d[ad] }
  esit %w[Klasör Klasör/iç Çok], d.select { |_, v| v == :klasor }.keys.sort
  # Büyük küçük harf ayrımı yok, ama ı ile I ayrı.
  koy(img, "ÇAY.hc" => "üstüne")
  d = dosyalar(img)
  esit "üstüne", d["çay.HC"]
  dogrula !d.key?("ÇAY.hc")
  esit %w[isik ışık], d.keys.grep(/\A.[sş][iı]k\z/).sort
  veri = tablo(img)["partitions"][0]
  fsck(img, veri["start"] * 512, veri["size"] * 512)
  # Linux araçları da aynı içeriği görmeli (uzun adlar standart).
  esit "ağaç", mtools("mtype", "-i", "#{img}@@1M", "::/İğde çiçeği ışık dosyasının epey uzun adı.txt")
    .force_encoding("UTF-8")
end

sinama "FAT32: mtools'un yalnız kısa adla yazdığı Türkçe harfli dosya okunur" do
  img = imaj("m.img")
  File.write(yol("kisa"), "x")
  mtools("mcopy", "-i", "#{img}@@1M", yol("kisa"), "::/Ü")
  dogrula dosyalar(img).keys.map(&:downcase).include?("ü")
end

sinama "guncelle: yalnız EFI değişir, dosyalar kalır, OLD/NEW artığı kalmaz" do
  img = imaj("g.img")
  koy(img, TURKCE)
  once = File.binread(img, 134 * K::MIB, K::MIB)
  yeni = efi_dosyasi("yeni.efi", "ikinci sürüm")
  basarili("guncelle", img, "--efi", yeni)
  esit once, File.binread(img, 134 * K::MIB, K::MIB)
  t2 = "#{img}@@#{tablo(img)["partitions"][1]["start"] * 512}"
  esit File.binread(yeni), mtools("mtype", "-i", t2, "::/EFI/BOOT/BOOTX64.EFI")
  ad = mtools("mdir", "-b", "-i", t2, "::/EFI/BOOT/").split.map { |s| File.basename(s).upcase }.sort
  esit %w[BOOTX64.EFI BOOTX64.SHA], ad
  basarili("denetle", img, "--efi", yeni)
  basarili("guncelle", img, "--efi", yeni) # yinelemek zararsız
end

sinama "Wi-Fi firmware'i: düz ve sıkıştırılmış dosya EFI bölümüne gider; eksikse eskisi kalır" do
  esp = ->(img) { "#{img}@@#{tablo(img)["partitions"][1]["start"] * 512}" }
  oku = ->(img, ad) { mtools("mtype", "-i", esp.(img), "::/EFI/mediatek/#{ad}") }
  yama, ram = K::FIRMWARE_ADLARI
  Dir.mkdir(yol("fw"))
  icerik = Random.new(1).bytes(90_000)
  File.binwrite(yol("fw/#{yama}"), icerik)
  ENV["KATHARSIS_FIRMWARE"] = yol("fw")
  eksik = yol("w.img")
  dogrula basarili("imaj", eksik, "--boyut", "200", "--efi", efi_dosyasi("w.efi")).include?("bulunamadı"), "eksik dosya söylenmedi"
  esit "", mtools("mdir", "-b", "-i", esp.(eksik), "::/EFI/").lines.grep(/mediatek/i).join
  File.binwrite(yol("ram"), icerik.reverse)
  system("zstd", "-q", yol("ram"), "-o", yol("fw/#{ram}.zst")) || raise(Basarisiz, "zstd yok")
  basarili("guncelle", eksik, "--efi", efi_dosyasi("w.efi"))
  esit icerik, oku.(eksik, yama)
  esit icerik.reverse, oku.(eksik, ram)
  dogrula oku.(eksik, "LICENCE.mediatek").include?("MediaTek Inc. grants permission")
  File.binwrite(yol("fw/#{yama}"), "yeni".b)
  basarili("guncelle", eksik, "--efi", efi_dosyasi("w.efi"))
  esit "yeni", oku.(eksik, yama)
  ENV["KATHARSIS_FIRMWARE"] = "/yok"
  basarili("guncelle", eksik, "--efi", efi_dosyasi("w.efi"))
  esit icerik.reverse, oku.(eksik, ram)
  basarili("denetle", eksik, "--efi", yol("w.efi"))
ensure
  ENV["KATHARSIS_FIRMWARE"] = "/yok"
end

sinama "guncelle KatharsisOS olmayan imaja dokunmaz" do
  img = yol("baska.img")
  File.open(img, "wb") { |f| f.truncate(100 * K::MIB) }
  IO.popen(["sfdisk", "-q", img], "w") { |f| f.puts "label: gpt\nstart=2048, size=100000" }
  once = Digest::SHA256.file(img).hexdigest
  kod, cikti = arac("guncelle", img, "--efi", efi_dosyasi("x.efi"))
  esit 1, kod
  dogrula cikti.include?("KatharsisOS belleği değil"), cikti
  esit once, Digest::SHA256.file(img).hexdigest
end

sinama "yedekle ve geri-yukle: Türkçe adlarla gidiş dönüş; dolu klasöre yedek yok" do
  img = imaj("y.img")
  koy(img, TURKCE)
  klasor = yol("yedek")
  basarili("yedekle", img, klasor)
  TURKCE.each { |ad, veri| esit veri, File.read(File.join(klasor, ad), encoding: "UTF-8") }
  kod, cikti = arac("yedekle", img, klasor)
  esit 1, kod
  dogrula cikti.include?("boş değil"), cikti

  bos = imaj("bos.img")
  koy(bos, "kalacak.txt" => "duruyor", "ş.txt" => "eski")
  basarili("geri-yukle", bos, klasor)
  esit dosyalar(img).merge("kalacak.txt" => "duruyor"), dosyalar(bos)
  veri = tablo(bos)["partitions"][0]
  fsck(bos, veri["start"] * 512, veri["size"] * 512)
end

sinama "geri-yukle sorunlu adı ve sığmayanı yazmadan reddeder" do
  img = imaj("r.img")
  once = Digest::SHA256.file(img).hexdigest
  { "cift" => ["A.txt", "a.txt"], "gecersiz" => ["soru?.txt"] }.each do |ad, adlar|
    Dir.mkdir(yol(ad))
    adlar.each { |a| File.write(File.join(yol(ad), a), "x") }
    esit 1, arac("geri-yukle", img, yol(ad))[0]
  end
  Dir.mkdir(yol("dev"))
  File.open(yol("dev/büyük"), "wb") { |f| f.truncate(180 * K::MIB) }
  dogrula arac("geri-yukle", img, yol("dev"))[1].include?("sığmıyor")
  esit once, Digest::SHA256.file(img).hexdigest
end

sinama "--veri: eski MBR disk imajındaki dosyalar taşınır (RUSTTEMPLE etiketi de)" do
  eski = yol("home.img")
  dogrula system(File.join(__dir__, "disk.sh"), eski, "64", out: File::NULL)
  koy(eski, TURKCE)
  d = dosyalar(imaj("t.img", 200, "--veri", eski))
  TURKCE.each { |ad, veri| esit veri, d[ad] }

  dogrula system("mlabel", "-i", "#{eski}@@1M", "::RUSTTEMPLE")
  esit d, dosyalar(imaj("t2.img", 200, "--veri", eski))
end

PAROLA = "Şifreli ığöç 1"

sinama "--sifreli: LUKS2, düz metin sızmaz; güncelleme parolasız, ötekiler parolayla" do
  img = yol("gizli.img")
  efi = efi_dosyasi("g.efi")
  # Kısa, uyuşmayan ve KatharsisOS'ta yazılamayan parolalar yeniden sorulur.
  girdi = "kisa\nparola日本語x\n#{PAROLA}\nbaşka bir şey\n#{PAROLA}\n#{PAROLA}\n"
  basarili("imaj", img, "--boyut", "200", "--efi", efi, "--sifreli", girdi: girdi)
  Dir.mkdir(yol("koy"))
  File.binwrite(yol("koy/ş.txt"), "COK-GIZLI-METIN" * 300)
  basarili("geri-yukle", img, yol("koy"), girdi: "#{PAROLA}\n")
  ham = File.binread(img)
  ["COK-GIZLI", "FAT32   ATH", "g.efi" * 3].each_with_index do |iz, i|
    dogrula(ham.byteslice(K::MIB, 200 * K::MIB - 66 * K::MIB).include?(iz.b) == false, "sızdı: #{i}")
  end
  dogrula basarili("denetle", img, girdi: "yanlış parola\n#{PAROLA}\n").include?("şifreli (LUKS2)")
  basarili("guncelle", img, "--efi", efi_dosyasi("g2.efi"))
  esit 1, arac("yedekle", img, yol("olmaz"), girdi: "a\nb\nc\n")[0]
  dogrula !File.exist?(yol("olmaz"))
  basarili("yedekle", img, yol("al"), girdi: "#{PAROLA}\n")
  esit "COK-GIZLI-METIN" * 300, File.binread(yol("al/ş.txt"))
end

# --- aygıt yolu (komut kaydıyla) --------------------------------------------

# Üstünde eski bir şeyler olan sahte bellek.
def sahte_bellek(mb = 140, ek = {})
  img = yol("stick.img")
  File.open(img, "wb") do |f|
    f.truncate(mb * K::MIB)
    f.write("\xEB".b * 4096)
  end
  disk = lsblk_disk("sdz", { "size" => mb * K::MIB }.merge(ek))
  [img, SahteKomut.new([[disk]], imaj: img), disk]
end

sinama "kur (aygıt yolu): onay, sıra, sonuç denetimden geçer; güncelleme, yedek ve denetle" do
  img, komut, = sahte_bellek
  efi = efi_dosyasi("k.efi")
  cikti = basarili("kur", "--efi", efi, komut: komut, girdi: "1\nsdz\n")
  dogrula cikti.include?("HER ŞEY SİLİNECEK") && cikti.include?("Secure Boot"), cikti
  y = komut.yazanlar
  esit "wipefs", y.first
  esit "sfdisk", y.last
  dogrula y[1..-2].all?("dd"), y.inspect
  dogrula komut.kayit.all? { |a| a.first != "cargo" }
  # Aygıta dokunan her komut sudo ile.
  dogrula komut.kayit.select { |a| a.any? { |x| x.include?("/dev/sdz") } }.all? { |a| a.first == "sudo" }
  basarili("denetle", img, "--efi", efi)
  esit "\0".b * 512, File.binread(img, 512, 4096)

  koy(img, "kalsın.txt" => "evet")
  yeni = efi_dosyasi("k2.efi")
  basarili("guncelle", "--aygit", "/dev/sdz", "--efi", yeni, komut: komut, girdi: "sdz\n")
  # Kurulumdan sonra lsblk bölümleri de gösterir.
  disk = lsblk_disk("sdz", "size" => 140 * K::MIB, "children" =>
                    %w[sdz1 sdz2].map { |ad| lsblk_bolum(ad, "path" => "/dev/#{ad}") })
  denetci = SahteKomut.new([[disk]], imaj: img)
  basarili("denetle", "/dev/sdz", komut: denetci)
  dogrula denetci.kayit.count { |a| a[1] == "fsck.fat" } == 2
  basarili("yedekle", "/dev/sdz", yol("aygit-yedek"), komut: komut)
  esit "evet", File.read(yol("aygit-yedek/kalsın.txt"))
  File.write(yol("aygit-yedek/yeni dosya.txt"), "geri")
  basarili("geri-yukle", "/dev/sdz", yol("aygit-yedek"), komut: komut, girdi: "sdz\n")
  esit "geri", dosyalar(img)["yeni dosya.txt"]
  t2 = "#{img}@@#{tablo(img)["partitions"][1]["start"] * 512}"
  esit File.binread(yeni), mtools("mtype", "-i", t2, "::/EFI/BOOT/BOOTX64.EFI")
end

sinama "kur --sifreli (aygıt yolu): tablo en son, parola komut satırına düşmez" do
  img, komut, = sahte_bellek
  eski = yol("eski.img")
  dogrula system(File.join(__dir__, "disk.sh"), eski, "64", out: File::NULL)
  koy(eski, TURKCE)
  basarili("kur", "--sifreli", "--veri", eski, "--efi", efi_dosyasi("k.efi"), komut: komut,
           girdi: "1\nsdz\n#{PAROLA}\n#{PAROLA}\n")
  esit "sfdisk", komut.yazanlar.last
  dogrula komut.kayit.none? { |a| a.any? { |x| x.include?("Şifreli ığ") } }, "parola komut satırında"
  basarili("yedekle", img, yol("cikan"), girdi: "#{PAROLA}\n")
  TURKCE.each { |ad, veri| esit veri.b, File.binread(yol("cikan/#{ad}")) }
end

sinama "onay yanlışsa ya da girdi biterse hiçbir şey yazılmaz" do
  efi = efi_dosyasi("o.efi")
  ["1\nsdb\n", "1\n\n", "1\n", "\n", "7\n"].each do |girdi|
    img, komut, = sahte_bellek
    once = Digest::SHA256.file(img).hexdigest
    esit 1, arac("kur", "--efi", efi, komut: komut, girdi: girdi)[0]
    esit [], komut.yazanlar
    esit once, Digest::SHA256.file(img).hexdigest
  end
end

sinama "bağlı bellek: onaysız çıkarılmaz; meşgulse durur; onayla çıkarılır" do
  efi = efi_dosyasi("b.efi")
  bagli = { "children" => [lsblk_bolum("sdz1", "path" => "/dev/sdz1", "mountpoints" => ["/run/media/ali/A B"])] }
  _, komut, = sahte_bellek(140, bagli)
  esit 1, arac("kur", "--aygit", "/dev/sdz", "--efi", efi, komut: komut, girdi: "sdz\nh\n")[0]
  esit [], komut.yazanlar

  _, komut, = sahte_bellek(140, bagli)
  komut.mesgul = true
  kod, cikti = arac("kur", "--aygit", "/dev/sdz", "--efi", efi, komut: komut, girdi: "sdz\ne\n")
  dogrula kod == 1 && cikti.include?("meşgul"), cikti
  esit ["umount"], komut.yazanlar

  img, komut, disk = sahte_bellek(140, bagli)
  bos = disk.merge("children" => [])
  komut = SahteKomut.new([[disk], [bos]], imaj: img)
  basarili("kur", "--aygit", "/dev/sdz", "--efi", efi, komut: komut, girdi: "sdz\ne\n")
  esit ["umount", "--", "/run/media/ali/A B"], komut.kayit.find { |a| a[1] == "umount" }.drop(1)
  esit %w[umount wipefs], komut.yazanlar.first(2)
end

sinama "kurulum sırasında aygıt adı değişirse yazılmaz" do
  img, _, disk = sahte_bellek
  once = Digest::SHA256.file(img).hexdigest
  komut = SahteKomut.new([[disk], [disk.merge("name" => "sdy", "path" => "/dev/sdy")]], imaj: img)
  kod, cikti = arac("kur", "--aygit", "/dev/sdz", "--efi", efi_dosyasi("n.efi"), komut: komut, girdi: "sdz\n")
  dogrula kod == 1 && cikti.include?("aygıt adı değişmiş"), cikti
  esit [], komut.yazanlar
  esit once, Digest::SHA256.file(img).hexdigest
end

sinama "kaynak dosya silinecek belleğin üstündeyse durur" do
  _, komut, = sahte_bellek(300, "children" => [lsblk_bolum("sdz1", "mountpoints" => ["/run/media/x"])])
  a = K::Aygitlar.new(komut).sec("/dev/sdz")
  a.define_singleton_method(:bagli_yerler) { [$gecici] }
  isler = K::Isler.new(K::Ekran.new(StringIO.new, StringIO.new), komut)
  hata_bekle("belleğin üstünde") { isler.send(:kaynak_disinda!, a, efi_dosyasi("u.efi")) }
end

sinama "--kuru hiçbir şeyi değiştirmez" do
  efi = efi_dosyasi("d.efi")
  img, komut, = sahte_bellek
  once = Digest::SHA256.file(img).hexdigest
  cikti = basarili("kur", "--kuru", "--aygit", "/dev/sdz", "--efi", efi, komut: komut)
  dogrula cikti.include?("wipefs -a /dev/sdz") && cikti.include?("label: gpt"), cikti
  basarili("guncelle", "--kuru", "--aygit", "/dev/sdz", "--efi", efi, komut: komut)
  basarili("geri-yukle", "--kuru", "/dev/sdz", $gecici, komut: komut)
  basarili("dene", "--kuru", "/dev/sdz", komut: komut)
  esit ["lsblk"], komut.kayit.map(&:first).uniq
  esit once, Digest::SHA256.file(img).hexdigest

  basarili("imaj", "--kuru", yol("yok.img"), "--efi", efi)
  dogrula !File.exist?(yol("yok.img"))
  basarili("yedekle", "--kuru", img, yol("yok-yedek"))
  dogrula !File.exist?(yol("yok-yedek"))
end

sinama "dene: aygıtta yalnız okuma izni, sonunda geri alınır; snapshot açık" do
  _, komut, = sahte_bellek
  satirlar = []
  komut.define_singleton_method(:akit) { |*a, **| satirlar << a && false }
  esit 1, arac("dene", "/dev/sdz", "--ekransiz", komut: komut)[0] # QEMU "hata" verdi
  izinler = komut.kayit.select { |a| a[1] == "setfacl" }.map { |a| a.drop(2).first(2) }
  esit [["-m", "u:#{Process.uid}:r"], ["-x", "u:#{Process.uid}"]], izinler
  dogrula satirlar[0].any? { |a| a.include?("snapshot=on,file=/dev/sdz") }
  dogrula satirlar[0].none?("sudo")
end

# --- pencere köprüsü (GTK gerekmez) ------------------------------------------

# Pencerenin yerine geçer: soruları verilen işlevle cevaplar, [çıkış kodu, olaylar] döndürür.
def pencereden(*argv, komut:, &cevap)
  olaylar = Thread::Queue.new
  is = Thread.new { K.calistir(argv, ekran: K::PencereEkrani.new(olaylar), komut: komut).tap { olaylar.close } }
  gelen = []
  while (olay = olaylar.pop)
    gelen << olay
    olay[1].cevapla(cevap.call(olay[1])) if olay[0] == :soru
  end
  [is.value, gelen]
end

sinama "pencere: kurulum ve güncelleme aynı denetimlerden geçer; onaysız yazılmaz" do
  img, komut, = sahte_bellek
  efi = efi_dosyasi("p.efi")
  kod, olaylar = pencereden("kur", "--aygit", "/dev/sdz", "--sifresiz", "--efi", efi, komut: komut) { nil }
  esit 1, kod
  esit [], komut.yazanlar
  dogrula olaylar.none? { |tur, _| tur == :hata }, "vazgeçmek hata sayıldı"

  sorular = []
  kod, olaylar = pencereden("kur", "--aygit", "/dev/sdz", "--sifresiz", "--efi", efi, komut: komut) do |s|
    sorular << [s.tur, s.aygit.yol]
    true
  end
  dogrula kod.zero?, olaylar.inspect
  esit [[:sil, "/dev/sdz"]], sorular
  koy(img, "kalsın.txt" => "evet")
  yeni = efi_dosyasi("p2.efi")
  kod, = pencereden("guncelle", "--aygit", "/dev/sdz", "--efi", yeni, komut: komut) { |s| s.tur == :yaz }
  esit 0, kod
  esit "evet", dosyalar(img)["kalsın.txt"]
  basarili("denetle", img, "--efi", yeni)
end

sinama "pencere: şifreli kurulumda uyuşmayan parola yeniden sorulur" do
  img, komut, = sahte_bellek
  cevaplar = [PAROLA, "başka bir şey", PAROLA, PAROLA]
  metinler = []
  kod, olaylar = pencereden("kur", "--aygit", "/dev/sdz", "--sifreli", "--efi", efi_dosyasi("ps.efi"), komut: komut) do |s|
    next true if s.tur == :sil

    metinler << s.metin
    cevaplar.shift
  end
  dogrula kod.zero?, olaylar.inspect
  esit 4, metinler.size
  dogrula metinler[2].include?("iki parola aynı değil"), metinler[2]
  basarili("denetle", img, girdi: "#{PAROLA}\n")
end

sinama "pencere: sudo parolayı pencereye sorar; yanlışta yineler, vazgeçince durur" do
  sahte = yol("bin")
  Dir.mkdir(sahte)
  File.write("#{sahte}/sudo", <<~'SH')
    #!/bin/sh
    [ "$1" = -A ] || exit 9
    shift
    [ -e "$0.izin" ] || {
      for i in 1 2 3; do
        p=$("$SUDO_ASKPASS" soru) || exit 1
        [ "$p" = doğru ] && : > "$0.izin" && break
      done
      [ -e "$0.izin" ] || exit 1
    }
    [ "$1" = -v ] || exec "$@"
  SH
  File.chmod(0o755, "#{sahte}/sudo")
  eski = ENV["PATH"]
  ENV["PATH"] = "#{sahte}:#{eski}"
  dene = lambda do |*cevaplar|
    olaylar = Thread::Queue.new
    metinler = []
    pencere = Thread.new do
      while (olay = olaylar.pop)
        next unless olay[0] == :soru

        metinler << olay[1].metin
        olay[1].cevapla(cevaplar.shift)
      end
    end
    komut = K::PencereKomut.new(K::PencereEkrani.new(olaylar))
    cikti = komut.parola_dinle { komut.calistir("echo", "kök", kok: true) + komut.calistir("echo", "yine", kok: true) }
    [cikti.force_encoding("UTF-8"), metinler]
  ensure
    olaylar.close
    pencere.join
  end
  hata_bekle("izni alınamadı") { dene.call(nil) }
  cikti, metinler = dene.call("yanlış", "doğru")
  esit "kök\nyine\n", cikti
  esit 2, metinler.size
  dogrula metinler[1].include?("kabul edilmedi"), metinler[1]
  esit nil, ENV["SUDO_ASKPASS"]
ensure
  ENV["PATH"] = eski if eski
end

# --- GitHub sürümleri --------------------------------------------------------

# Adres => içerik tablosundan okuyan sahte GitHub.
def sahte_github(*yayinlar)
  icerikler = {}
  liste = yayinlar.map do |etiket, dosyalar, ek = {}|
    varliklar = dosyalar.map do |ad, veri|
      icerikler["https://ornek/#{etiket}/#{ad}"] = veri
      { "name" => ad, "size" => veri.bytesize, "digest" => "sha256:#{Digest::SHA256.hexdigest(veri)}",
        "browser_download_url" => "https://ornek/#{etiket}/#{ad}" }
    end
    { "tag_name" => etiket, "draft" => false, "prerelease" => false, "assets" => varliklar }.merge(ek)
  end
  icerikler[K::YAYIN_ADRESI] = JSON.generate(liste)
  oku = lambda do |adres, &blok|
    icerikler.fetch(adres).b.scan(/.{1,60000}/mn, &blok)
  end
  [K::Yayinlar.new(oku: oku), icerikler]
end

def onbellekle
  eski = ENV["XDG_CACHE_HOME"]
  ENV["XDG_CACHE_HOME"] = yol("onbellek")
  yield
ensure
  ENV["XDG_CACHE_HOME"] = eski
end

sinama "github: en yeni sürüm sayıyla seçilir; taslak, deneme ve araç karışmaz" do
  y, = sahte_github(["v0.9.0", { "KatharsisOS-0.9.0-usb.img.xz" => "a" }], ["v0.10.0", { "KatharsisOS-0.10.0-usb.img.xz" => "b" }],
                    ["v2.0.0", { "KatharsisOS-2.0.0-usb.img.xz" => "c" }, { "draft" => true }],
                    ["v3.0.0", { "KatharsisOS-3.0.0-usb.img.xz" => "d" }, { "prerelease" => true }],
                    ["v4.0.0", { "KatharsisOS-4.0.0.iso" => "e" }], ["arac-v99.1", { "KatharsisOS-USB-x86_64.AppImage" => "f" }])
  esit "0.10.0", y.sistem.surum
  esit "99.1", y.yeni_arac.surum
  y, = sahte_github(["arac-v#{K::ARAC_SURUMU}", { "KatharsisOS-USB-x86_64.AppImage" => "f" }])
  esit nil, y.yeni_arac
  esit nil, y.sistem
  hata_bekle("güvenli olmayan") { K.https_oku("http://ornek/") }
end

sinama "github: son sürüm imajından sistem dosyası çıkar; bozuk indirme kullanılmaz" do
  img = imaj("yayin.img")
  dogrula system("xz", "-T0", "-0", img)
  y, icerikler = sahte_github(["v1.2.3", { "KatharsisOS-1.2.3-usb.img.xz" => File.binread("#{img}.xz") }])
  ekran = K::Ekran.new(StringIO.new, StringIO.new)
  komut = K::Komut.new(ekran)
  onbellekle do
    efi = K.sistem_indir(komut, ekran, y)
    esit File.binread(yol("yayin.img.efi")), File.binread(efi)
    esit %w[KatharsisOS-1.2.3-usb.img.xz KatharsisOS-1.2.3.efi], Dir.children(K.onbellek).sort

    # İkinci kez indirmez; bozulmuş önbelleği de kullanmaz.
    adres = "https://ornek/v1.2.3/KatharsisOS-1.2.3-usb.img.xz"
    iyi = icerikler[adres]
    icerikler[adres] = "bozuk"
    K.sistem_indir(komut, ekran, y)
    File.binwrite(File.join(K.onbellek, "KatharsisOS-1.2.3-usb.img.xz"), "x")
    hata_bekle("özeti tutmuyor") { K.sistem_indir(komut, ekran, y) }
    icerikler[adres] = "#{iyi}fazla"
    hata_bekle("beklenenden büyük") { K.sistem_indir(komut, ekran, y) }
    dogrula Dir.children(K.onbellek).none? { |a| a.include?("yarim") || a.start_with?("acik-") }
  end
end

sinama "github: araç kendini yeniler; bozuk indirmede eskisi kalır" do
  eski = yol("arac.AppImage").tap { |a| File.write(a, "eski") }
  ekran = K::Ekran.new(StringIO.new, StringIO.new)
  onbellekle do
    y, icerikler = sahte_github(["arac-v99.0", { "KatharsisOS-USB-x86_64.AppImage" => "yeni" }])
    icerikler["https://ornek/arac-v99.0/KatharsisOS-USB-x86_64.AppImage"] = "kötü"[0, 3]
    hata_bekle("özeti tutmuyor") { K.araci_guncelle(ekran, y, eski) }
    esit "eski", File.read(eski)
    icerikler["https://ornek/arac-v99.0/KatharsisOS-USB-x86_64.AppImage"] = "yeni"
    K.araci_guncelle(ekran, y, eski)
    esit "yeni", File.read(eski)
    dogrula File.executable?(eski)
    esit [], Dir.glob("#{eski}.*")
  end
end

# --- çalıştır ---------------------------------------------------------------

basarisiz = 0
bas = Time.now
ust = ENV["TMPDIR"] || Dir.tmpdir
# SINAMA=parça yalnız adında o parça geçenleri çalıştırır.
SINAMALAR.select! { |ad, _| ad.include?(ENV["SINAMA"].to_s) }
SINAMALAR.each do |ad, blok|
  Dir.mktmpdir("katharsis-sinama-", ust) do |d|
    $gecici = d
    t = Time.now
    blok.call
    puts "  tamam  #{ad} (#{(Time.now - t).round(1)} sn)"
  rescue StandardError => e
    basarisiz += 1
    puts "  HATA   #{ad}: #{e.message}\n         #{e.backtrace.first(6).join("\n         ")}"
  end
end
puts "#{SINAMALAR.size} sınama, #{basarisiz} hata, #{(Time.now - bas).round(1)} sn"
exit basarisiz.zero? ? 0 : 1
