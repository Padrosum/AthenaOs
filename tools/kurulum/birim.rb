# frozen_string_literal: true
# Belleğin yerleşimi ve bölümlerin kurulması.
#
#   1 MB'tan   veri bölümü   FAT32, ATHENAOS    (/Home; Windows ilk bölümü gösterir)
#   ardından   EFI bölümü    FAT32, ATHENA_EFI  (64 MB, EFI/BOOT/BOOTX64.EFI, EFI/mediatek)
#   son 1 MB   yedek GPT
#
# Dosya sistemleri önce geçici dosyalarda, yetkisiz kurulur; hedefe (imaj ya da
# aygıt) yalnız hazır baytlar kopyalanır. İkisi için de aynı kod çalışır.
require "digest"
require "json"
require "tmpdir"

module Kurulum
  VERI_BASI = MIB
  ESP_BOYU = 64 * MIB
  SON_PAY = MIB
  EN_AZ_VERI = 64 * MIB
  OLAGAN_VERI = 4 * GIB
  EN_AZ_DISK = VERI_BASI + EN_AZ_VERI + ESP_BOYU + SON_PAY

  # Diskteki adlar eski kaldı: yayındaki sürümler (1.0.0 ve öncesi) yalnız bunları tanır.
  ETIKET = "ATHENAOS"
  ESKI_ETIKET = "RUSTTEMPLE" # projenin ilk adı
  ESP_ETIKET = "ATHENA_EFI"
  VERI_TURU = "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7"
  ESP_TURU = "C12A7328-F81F-11D2-BA4B-00A0C93EC93B"

  EFI_KLASORU = "::/EFI/BOOT"
  EFI_DOSYASI = "#{EFI_KLASORU}/BOOTX64.EFI"
  EFI_OZETI = "#{EFI_KLASORU}/BOOTX64.SHA" # kurulan dosyanın SHA-256'sı

  class SifreGerek < Hata; end
  class SifreYanlis < Hata; end

  Yerlesim = Struct.new(:veri_boyu) do
    # Veri bölümü diskin kalanı; `tumu` değilse en çok 4 GB.
    def self.sec(disk_boyu, tumu:)
      kalan = (disk_boyu - VERI_BASI - ESP_BOYU - SON_PAY) / MIB * MIB
      raise Hata, "disk çok küçük: en az #{Kurulum.boyut(EN_AZ_DISK)}" if kalan < EN_AZ_VERI

      new(tumu ? kalan : [kalan, OLAGAN_VERI].min)
    end

    def esp_basi = VERI_BASI + veri_boyu

    def sfdisk_betigi(sifreli: false)
      "label: gpt\n" \
        "start=#{VERI_BASI / 512}, size=#{veri_boyu / 512}, type=#{sifreli ? LUKS_TURU : VERI_TURU}, name=\"#{ETIKET}\"\n" \
        "start=#{esp_basi / 512}, size=#{ESP_BOYU / 512}, type=#{ESP_TURU}, name=\"#{ESP_ETIKET}\"\n"
    end
  end

  # Bir bölüm üzerinde mtools. Yalnız EFI bölümünde kullanılır (adlar ASCII).
  class Mtools
    def initialize(komut, yol, konum, kok: false)
      @komut = komut
      @hedef = "#{yol}@@#{konum}"
      @kok = kok
    end

    # sudo ortamı temizlediği için değişkenler `env` ile verilir.
    def calistir(program, *argv, serbest: false)
      @komut.calistir("env", "LC_ALL=C.UTF-8", "MTOOLS_SKIP_CHECK=1", program, "-i", @hedef, *argv,
                      kok: @kok, serbest: serbest)
    end

    def oku(yol) = calistir("mtype", yol, serbest: true)
    def etiket = calistir("mlabel", "-s", "::").to_s[/label is (\S+)/, 1]
  end

  # Disk ya da imajdaki bölüm tablosu; yoksa nil.
  def self.bolum_tablosu(komut, yol, kok: false)
    json = komut.calistir("sfdisk", "-J", yol, kok: kok, serbest: true)
    json && JSON.parse(json.dup.force_encoding("UTF-8").scrub)["partitiontable"]
  end

  # /Home olacak FAT32 birimi: KatharsisOS belleği, eski disk imajı (MBR) ya da tablosuz FAT32.
  # Şifreliyse `parola` ile açılır.
  def self.veri_birimi(komut, blok, parola: nil, kok: false)
    tablo = bolum_tablosu(komut, blok.yol, kok: kok)
    konumlar = tablo ? tablo.fetch("partitions", []).map { |p| p["start"] * 512 } : [0]
    konumlar.each do |konum|
      if sifreli?(blok, konum)
        raise SifreGerek, "#{blok.yol} şifreli." unless parola

        return Fat32.new(luks_ac(komut, blok, konum, parola))
      end
      birim = Fat32.new(blok, konum)
      return birim if [ETIKET, ESKI_ETIKET].include?(birim.etiket)
    rescue SifreGerek, SifreYanlis
      raise
    rescue Hata
      next
    end
    raise Hata, "#{blok.yol}: #{ETIKET} (ya da #{ESKI_ETIKET}) etiketli FAT32 bölümü yok."
  end

  # Kurulu bir KatharsisOS belleğinin (ya da imajının) iki bölümü.
  # `veri`, bölüm şifreliyse ve `parola` verilmediyse nil.
  Kurulu = Struct.new(:veri, :veri_blok, :veri_boyu, :esp_konumu, :esp_boyu, :esp, :sifreli) do
    def self.ac(komut, blok, parola: nil, kok: false)
      tablo = Kurulum.bolum_tablosu(komut, blok.yol, kok: kok)
      bolumler = tablo ? tablo.fetch("partitions", []) : []
      yabanci = "#{blok.yol} bir KatharsisOS belleği değil"
      unless tablo && tablo["label"] == "gpt" && bolumler.size == 2 && bolumler[1]["type"].casecmp?(ESP_TURU)
        raise Hata, "#{yabanci}: iki bölümlü GPT bekleniyordu."
      end

      veri_konumu, esp_konumu = bolumler.map { |p| p["start"] * 512 }
      sifreli = Kurulum.sifreli?(blok, veri_konumu)
      ic, ic_bas = blok, veri_konumu
      ic, ic_bas = parola && Kurulum.luks_ac(komut, blok, veri_konumu, parola), 0 if sifreli
      veri = ic && Fat32.new(ic, ic_bas)
      raise Hata, "#{yabanci}: ilk bölümün etiketi #{veri.etiket.inspect}." if veri && veri.etiket != ETIKET

      esp = Mtools.new(komut, blok.yol, esp_konumu, kok: kok)
      raise Hata, "#{yabanci}: EFI bölümünün etiketi #{ESP_ETIKET} değil." unless esp.etiket == ESP_ETIKET

      new(veri, [ic, ic_bas], bolumler[0]["size"] * 512, esp_konumu, bolumler[1]["size"] * 512, esp, sifreli)
    end
  end

  # Sıfırdan kurulum: hazırla (yetkisiz), sonra hedefe yaz.
  class Kurucu
    def initialize(komut, ekran, yerlesim:, efi:, veri_kaynagi: nil, parola: nil, kaynak_parolasi: nil)
      @komut = komut
      @ekran = ekran
      @yerlesim = yerlesim
      @efi = efi
      @veri_kaynagi = veri_kaynagi
      @parola = parola
      @kaynak_parolasi = kaynak_parolasi
    end

    # Geçici klasörde iki bölümü kurar. /tmp çoğu sistemde RAM olduğundan /var/tmp.
    def hazirla
      ust = ENV["TMPDIR"] || (File.writable?("/var/tmp") ? "/var/tmp" : Dir.tmpdir)
      Dir.mktmpdir("katharsis-kurulum-", ust) do |dizin|
        @veri = veriyi_hazirla(File.join(dizin, "veri.img"))
        @esp = esp_hazirla(File.join(dizin, "esp.img"))
        if @parola
          @ekran.adim("şifreleme anahtarı üretiliyor (LUKS2, AES-256, Argon2id)")
          Kurulum.anahtar_dizini { |d| @baslik, @anahtar = Kurulum.luks_olustur(@komut, d, @parola) }
        end
        yield self
      end
    end

    # `aygit`: gerçek aygıtta eski imzalar silinir ve komutlar kök yetkisiyle çalışır.
    def yaz(hedef, aygit:)
      temizle(hedef) if aygit
      veri = DosyaBlok.new(@veri)
      esp = DosyaBlok.new(@esp)
      uzunluk = Fat32.new(veri).dolu_uzunluk
      veri_hedefi, veri_basi = hedef, VERI_BASI
      veri_hedefi, veri_basi = SifreliBlok.new(hedef, VERI_BASI, @anahtar), 0 if @parola
      parcalar = [["veri bölümü", veri, veri_hedefi, veri_basi, uzunluk],
                  ["EFI bölümü", esp, hedef, @yerlesim.esp_basi, ESP_BOYU]]
      hedef.yaz(VERI_BASI, @baslik) if @parola
      ozetler = parcalar.map do |ad, kaynak, yer, konum, n|
        @ekran.adim("#{ad} yazılıyor (#{Kurulum.boyut(n)})")
        # Şifreli bölümde sıfırlar da yazılır: atlanan sektör sıfır diye çözülmez.
        Kurulum.kopyala(kaynak, 0, yer, konum, n, seyrek: !aygit && yer.equal?(hedef))
      end
      hedef.bosalt

      # Geri okuma, bölüm tablosundan önce: masaüstü henüz hiçbir şeyi bağlayamaz.
      raise Hata, "şifre başlığı doğrulanamadı." if @parola && hedef.oku(VERI_BASI, LUKS_BASLIK) != @baslik

      parcalar.zip(ozetler) do |(ad, _, yer, konum, n), ozet|
        @ekran.adim("#{ad} geri okunup karşılaştırılıyor")
        next if Kurulum.ozet(yer, konum, n) == ozet

        raise Hata, "#{ad}: okunan, yazılanla aynı değil. Bellek bozuk olabilir; başka bir bellek deneyin."
      end
      tabloyu_yaz(hedef, aygit)
    ensure
      veri&.kapat
      esp&.kapat
    end

    private

    def temizle(hedef)
      @ekran.adim("eski bölüm tablosu ve imzalar siliniyor")
      @komut.calistir("wipefs", "-a", hedef.yol, kok: true)
      bos = "\0".b * MIB
      hedef.yaz(0, bos)
      hedef.yaz(hedef.boyut - SON_PAY, bos) # yedek GPT en son sektörlerdedir
      hedef.bosalt
    end

    # Tablo en son: yarıda kesilen kurulum "bölümsüz disk" olarak görünür, yarım sistem değil.
    def tabloyu_yaz(hedef, aygit)
      @ekran.adim("bölüm tablosu (GPT) yazılıyor")
      @komut.calistir("sfdisk", "-q", "--wipe", "never", "--wipe-partitions", "never", hedef.yol,
                      girdi: @yerlesim.sfdisk_betigi(sifreli: !@parola.nil?), kok: aygit)
      @komut.calistir("udevadm", "settle", serbest: true) if aygit
      hedef.bosalt
      tablo = Kurulum.bolum_tablosu(@komut, hedef.yol, kok: aygit)
      baslar = tablo.to_h.fetch("partitions", []).map { |p| p["start"] * 512 }
      raise Hata, "bölüm tablosu doğrulanamadı." unless baslar == [VERI_BASI, @yerlesim.esp_basi]
    end

    def bicimle(yol, boyu, etiket, gizli, *ek)
      File.open(yol, "wb") { |f| f.truncate(boyu) }
      @komut.calistir("mkfs.fat", "-F", "32", "-S", "512", *ek, "-n", etiket, "-h", (gizli / 512).to_s, yol)
    end

    def veriyi_hazirla(yol)
      @ekran.adim("veri bölümü hazırlanıyor (FAT32, #{Kurulum.boyut(@yerlesim.veri_boyu)})")
      bicimle(yol, @yerlesim.veri_boyu - (@parola ? LUKS_BASLIK : 0), ETIKET, VERI_BASI)
      blok = DosyaBlok.new(yol, yazilir: true)
      birim = Fat32.new(blok) # küme sayısını da denetler
      tasi(birim) if @veri_kaynagi
      birim.bitir
      blok.kapat
      yol
    end

    # Eski diskteki her şeyi yeni veri bölümüne kopyalar.
    def tasi(birim)
      kaynak_blok = DosyaBlok.new(@veri_kaynagi)
      kaynak = Kurulum.veri_birimi(@komut, kaynak_blok, parola: @kaynak_parolasi)
      adet = bayt = 0
      kaynak.gez do |yol, g|
        next birim.klasor_ac(yol, g.zaman) if g.klasor?

        birim.yaz(yol, kaynak.oku(g), g.zaman)
        adet += 1
        bayt += g.boyut
      end
      kaynak_blok.kapat
      @ekran.tamam("#{@veri_kaynagi}: #{adet} dosya (#{Kurulum.boyut(bayt)}) taşınacak")
      @ekran.uyari("bu kadar veri, az bellekli bilgisayarda /Home'un bağlanmamasına yol açabilir") if bayt > GIB
    end

    def esp_hazirla(yol)
      @ekran.adim("EFI bölümü hazırlanıyor")
      bicimle(yol, ESP_BOYU, ESP_ETIKET, @yerlesim.esp_basi, "-s", "1")
      esp = Mtools.new(@komut, yol, 0)
      esp.calistir("mmd", "::/EFI", EFI_KLASORU)
      esp.calistir("mcopy", @efi, EFI_DOSYASI)
      ozet = "#{yol}.sha"
      File.write(ozet, "#{Digest::SHA256.file(@efi).hexdigest}\n")
      esp.calistir("mcopy", ozet, EFI_OZETI)
      firmware = Kurulum.firmware_bul(@komut)
      raise Hata, "firmware dosyaları doğrulanamadı." unless Kurulum.firmware_yaz(esp, firmware)

      Kurulum.firmware_bildir(@ekran, firmware)
      yol
    end
  end
end
