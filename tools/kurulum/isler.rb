# frozen_string_literal: true
# Kullanıcının çalıştırdığı komutlar: kur, guncelle, yedekle, geri-yukle, ...
require "digest"
require "fileutils"
require "shellwords"
require "tmpdir"

module Kurulum
  KOK_DIZIN = File.expand_path("../..", __dir__)

  class Vazgecildi < Hata; end

  # program => [Arch, Debian/Ubuntu, Fedora] paket adı
  PAKETLER = {
    "lsblk" => %w[util-linux util-linux util-linux],
    "sfdisk" => %w[util-linux fdisk util-linux],
    "wipefs" => %w[util-linux util-linux util-linux],
    "blockdev" => %w[util-linux util-linux util-linux],
    "udevadm" => %w[systemd udev systemd-udev],
    "mkfs.fat" => %w[dosfstools dosfstools dosfstools],
    "fsck.fat" => %w[dosfstools dosfstools dosfstools],
    "mcopy" => %w[mtools mtools mtools],
    "cryptsetup" => %w[cryptsetup cryptsetup cryptsetup],
    "xz" => %w[xz xz-utils xz],
    "cargo" => %w[rustup rustup rustup],
    "qemu-system-x86_64" => %w[qemu-desktop qemu-system-x86 qemu-system-x86-core],
    "setfacl" => %w[acl acl acl]
  }.freeze

  class Isler
    # Ctrl+C gelirse ekrana yazılacak "bellek şu durumda" cümlesi.
    attr_reader :durum

    def initialize(ekran, komut, secenekler = {}, yayinlar: Yayinlar.new)
      @ekran = ekran
      @komut = komut
      @s = secenekler
      @yayinlar = yayinlar
      @aygitlar = Aygitlar.new(komut)
      @durum = "Hiçbir şey değiştirilmedi."
    end

    def kuru? = @s[:kuru]

    # --- komutlar ---

    def liste
      gereksinimler("lsblk")
      tumu = @aygitlar.hepsi
      uygun, degil = tumu.partition { |a| Aygitlar.engel(a, tumu, en_az: EN_AZ_DISK).nil? }
      @ekran.baslik("Kurulum yapılabilecek bellekler")
      @ekran.yaz("  yok: bir USB bellek takın.") if uygun.empty?
      uygun.each { |a| goster(a) }
      @ekran.baslik("Dokunulmayacak diskler") unless degil.empty?
      degil.each do |a|
        @ekran.yaz("  #{a.tanim}: #{Aygitlar.engel(a, tumu, en_az: EN_AZ_DISK)}")
      end
    end

    def kur(yol = @s[:aygit])
      @ekran.baslik("KatharsisOS'u USB belleğe kurma")
      gereksinimler("lsblk", "sfdisk", "wipefs", "blockdev", "udevadm", "mkfs.fat", "mcopy",
                    *kaynak_programi)
      veri = veri_kaynagi
      efi = efi_bul
      aygit = aygit_sec(yol, en_az: EN_AZ_DISK)
      yerlesim = yerlesim_sec(aygit)
      kaynak_disinda!(aygit, efi, veri)
      sifreli = sifreli_mi?
      silinecekleri_goster(aygit, yerlesim, sifreli)
      return kuru_kurulum(aygit.yol, yerlesim, aygit: true) if kuru?

      onayla(aygit, silinir: true)
      parola = sifreli ? yeni_parola : nil
      bellegi_ayir(aygit)
      kurucu(yerlesim, efi, veri, parola).hazirla do |kurucu|
        aygit = yetki_al_ve_yeniden_denetle(aygit, EN_AZ_DISK)
        @durum = "#{aygit.yol} YARIM KALDI: bellek açılmaz. `kur` komutunu baştan çalıştırın."
        kurucu.yaz(AygitBlok.new(@komut, aygit.yol, aygit.boyut), aygit: true)
      end
      @durum = "Kurulum tamamlanmıştı."
      @ekran.adim("bitti: #{aygit.yol} KatharsisOS belleği oldu.")
      @ekran.yaz("Çıkarmadan önce, masaüstü belleği bağladıysa \"güvenle kaldır\" deyin.")
      nasil_acilir
    end

    def imaj(dosya)
      gereksinimler("sfdisk", "mkfs.fat", "mcopy", *kaynak_programi)
      hedef = File.expand_path(dosya)
      raise Hata, "/dev altına imaj yazılmaz; aygıt için `kur` kullanın." if cihaz?(hedef)
      raise Hata, "zaten var, dokunulmadı: #{hedef}" if File.exist?(hedef) || File.symlink?(hedef)

      boyu = (@s[:boyut] || 512) * MIB
      yerlesim = Yerlesim.sec(boyu, tumu: true)
      veri = veri_kaynagi
      efi = efi_bul
      sifreli = sifreli_mi?
      return kuru_kurulum(hedef, yerlesim, aygit: false) if kuru?

      parola = sifreli ? yeni_parola : nil

      FileUtils.mkdir_p(File.dirname(hedef))
      gecici = "#{hedef}.yarim-#{Process.pid}"
      begin
        File.open(gecici, File::WRONLY | File::CREAT | File::EXCL) { |f| f.truncate(boyu) }
        kurucu(yerlesim, efi, veri, parola).hazirla do |kurucu|
          blok = DosyaBlok.new(gecici, yazilir: true)
          kurucu.yaz(blok, aygit: false)
          blok.kapat
        end
        File.rename(gecici, hedef)
      ensure
        FileUtils.rm_f(gecici)
      end
      @ekran.adim("imaj hazır: #{hedef} (#{Kurulum.boyut(boyu)})")
      @ekran.yaz("Denemek için: ruby tools/kurulum.rb dene #{hedef.shellescape}")
    end

    def guncelle(yol = @s[:aygit])
      gereksinimler("lsblk", "sfdisk", "mcopy", *kaynak_programi)
      efi = efi_bul
      aygit = nil
      unless yol && !cihaz?(yol)
        aygit = aygit_sec(yol, en_az: EN_AZ_DISK)
        yol = aygit.yol
        kaynak_disinda!(aygit, efi)
      end
      @ekran.yaz("#{yol}: yalnız EFI bölümü (sistem ve Wi-Fi firmware'i) değişecek; dosyalarınıza dokunulmaz.")
      if kuru?
        return plan("Wi-Fi firmware'ini (bu Linux'ta varsa) EFI/mediatek klasörüne yaz",
                    "yeni dosyayı BOOTX64.NEW adıyla yaz ve geri okuyup karşılaştır",
                    "BOOTX64.EFI -> BOOTX64.OLD, BOOTX64.NEW -> BOOTX64.EFI",
                    "doğrula, sonra BOOTX64.OLD'u sil")
      end

      hedefte(aygit, yol, yaz: true) do |blok, kok|
        kurulu = Kurulu.ac(@komut, blok, kok: kok)
        firmware_yenile(kurulu.esp, blok)
        efiyi_degistir(kurulu, blok, efi)
      end
    end

    def yedekle(yol, klasor)
      klasor = File.expand_path(klasor)
      if File.exist?(klasor) && !(File.directory?(klasor) && Dir.empty?(klasor))
        raise Hata, "yedek klasörü boş değil, üstüne yazılmaz: #{klasor}"
      end

      aygit = cihaz?(yol) ? aygit_sec(yol) : nil
      kaynak_disinda!(aygit, klasor) if aygit
      return plan("#{yol}: veri bölümündeki dosyaları #{klasor} klasörüne kopyala") if kuru?

      hedefte(aygit, yol, yaz: false) do |blok, kok|
        birim = Kurulum.veri_birimi(@komut, blok, parola: parola_sorucu, kok: kok)
        FileUtils.mkdir_p(klasor)
        adet = 0
        birim.gez do |parcalar, g|
          hedef = File.join(klasor, *parcalar)
          next Dir.mkdir(hedef) if g.klasor?

          File.open(hedef, "wbx") { |f| f.write(birim.oku(g)) }
          File.utime(g.zaman, g.zaman, hedef)
          adet += 1
        end
        @ekran.adim("#{adet} dosya yedeklendi: #{klasor}")
      end
    end

    def geri_yukle(yol, klasor)
      klasor = File.expand_path(klasor)
      raise Hata, "klasör yok: #{klasor}" unless File.directory?(klasor)

      girdiler = klasoru_tara(klasor)
      aygit = cihaz?(yol) ? aygit_sec(yol) : nil
      kaynak_disinda!(aygit, klasor) if aygit
      @ekran.yaz("#{klasor}: #{girdiler.count { |g| !g[2] }} dosya, veri bölümüne kopyalanacak. " \
                 "Aynı adlı dosyaların üstüne yazılır, ötekiler durur.")
      return plan("#{yol}: veri bölümüne kopyala ve geri okuyup karşılaştır") if kuru?

      hedefte(aygit, yol, yaz: true) do |blok, kok|
        birim = Kurulum.veri_birimi(@komut, blok, parola: parola_sorucu, kok: kok)
        sigiyor_mu!(birim, girdiler)
        @durum = "Geri yükleme YARIM KALDI: aynı komutu yeniden çalıştırın."
        girdiler.each do |parcalar, kaynak, klasor_mu|
          zaman = File.mtime(kaynak)
          klasor_mu ? birim.klasor_ac(parcalar, zaman) : birim.yaz(parcalar, File.binread(kaynak), zaman)
        end
        birim.bitir
        blok.bosalt
        geri_oku(birim.yeniden_ac, girdiler)
        @durum = "Geri yükleme tamamlanmıştı."
        @ekran.adim("geri yüklendi ve doğrulandı")
      end
    end

    def denetle(yol)
      gereksinimler("lsblk", "sfdisk", "fsck.fat", "mcopy")
      aygit = cihaz?(yol) ? aygit_sec(yol) : nil
      return plan("#{yol}: bölüm tablosu, fsck.fat -n ve EFI özeti denetlenir") if kuru?

      sorun = 0
      hedefte(aygit, yol, yaz: false) do |blok, kok|
        kurulu = Kurulu.ac(@komut, blok, parola: parola_sorucu, kok: kok)
        @ekran.tamam("GPT: veri bölümü #{Kurulum.boyut(kurulu.veri_boyu)} (#{ETIKET}), " \
                     "EFI bölümü #{Kurulum.boyut(kurulu.esp_boyu)} (#{ESP_ETIKET})")
        @ekran.tamam("veri bölümü şifreli (LUKS2), parola doğru") if kurulu.sifreli
        @ekran.tamam("veri bölümü FAT32, #{kurulu.veri.kume_sayisi} küme, " \
                     "#{Kurulum.boyut(kurulu.veri.bos_bayt)} boş")
        sorun += efiyi_denetle(kurulu.esp)
        sorun += fsck(yeniden_oku(aygit), blok, kurulu)
      end
      raise Hata, "#{sorun} sorun bulundu (yukarıda)." if sorun.positive?

      @ekran.yaz("Bellek sağlam.")
    end

    def dene(yol)
      gereksinimler("qemu-system-x86_64")
      unless cihaz?(yol)
        raise Hata, "dosya yok: #{yol}" unless File.file?(yol)

        return Qemu.new(@komut, @ekran, ekransiz: @s[:ekransiz]).ac(File.expand_path(yol), kuru: kuru?)
      end

      gereksinimler("lsblk", "setfacl")
      aygit = aygit_sec(yol)
      return plan("#{aygit.yol} için geçici okuma izni ver, QEMU'da snapshot ile aç, izni geri al") if kuru?

      bellegi_ayir(aygit)
      aygit = yetki_al_ve_yeniden_denetle(aygit, 0)
      # QEMU kök olarak çalışmaz: kullanıcıya yalnız okuma izni verilir. Yazamaması
      # böylece QEMU'nun sözüne değil, çekirdeğin iznine bağlıdır.
      izin = "u:#{Process.uid}"
      @komut.calistir("setfacl", "-m", "#{izin}:r", aygit.yol, kok: true)
      begin
        Qemu.new(@komut, @ekran, ekransiz: @s[:ekransiz]).ac(aygit.yol)
      ensure
        @komut.calistir("setfacl", "-x", izin, aygit.yol, kok: true, serbest: true)
      end
    end

    private

    def kurucu(yerlesim, efi, veri, parola)
      Kurucu.new(@komut, @ekran, yerlesim: yerlesim, efi: efi, veri_kaynagi: veri, parola: parola,
                                 kaynak_parolasi: parola_sorucu)
    end

    # Seçenek verilmediyse sorar; uçbirim yoksa şifresizdir.
    def sifreli_mi?
      sifreli = @s[:sifreli]
      if sifreli.nil? && !kuru? && @ekran.uctan_uca?
        cevap = @ekran.sor("\nDosyalarınız parolayla şifrelensin mi? [E/h]").to_s.downcase
        sifreli = !cevap.start_with?("h")
      end
      gereksinimler("cryptsetup") if sifreli
      sifreli ? true : false
    end

    def yeni_parola
      @ekran.yaz("\nParola her açılışta sorulur. UNUTURSANIZ DOSYALAR GERİ GELMEZ; kurtarma yolu yoktur.")
      @ekran.yaz("KatharsisOS açılışta Türkçe Q klavye kullanır.")
      loop do
        parola = @ekran.gizli_sor("Yeni parola (en az #{EN_KISA_PAROLA} karakter):")
        raise Vazgecildi, "vazgeçildi; hiçbir şey yazılmadı." if parola.to_s.empty?

        parola = parola.dup.force_encoding("UTF-8")
        if !parola.valid_encoding? || parola.length < EN_KISA_PAROLA || parola.bytesize > 500
          @ekran.uyari("en az #{EN_KISA_PAROLA} karakter olmalı")
        elsif parola.match?(/[^\x20-\x7eçğıöşüÇĞİÖŞÜ]/)
          @ekran.uyari("KatharsisOS'ta yazılamayan bir karakter var; harf, rakam ve olağan işaretler kullanın")
        elsif @ekran.gizli_sor("Bir daha:").to_s.dup.force_encoding("UTF-8") != parola
          @ekran.uyari("iki parola aynı değil")
        else
          return parola
        end
      end
    end

    def parola_sorucu
      lambda do
        @ekran.gizli_sor("Bellek şifreli. Parola:") || raise(Vazgecildi, "vazgeçildi.")
      end
    end

    # "/dev/sdb", ona giden bir bağ ya da yalnızca "sdb".
    def cihaz?(yol)
      return true if yol.start_with?("/dev/") || File.blockdev?(yol)

      yol.match?(/\Asd[a-z]+\z/) && !File.exist?(yol)
    end

    def plan(*adimlar)
      adimlar.each_with_index { |a, i| @ekran.yaz("  [kuru] #{i + 1}. #{a}") }
      @ekran.yaz("Kuru çalışma: hiçbir şey değiştirilmedi.")
    end

    def kuru_kurulum(hedef, yerlesim, aygit:)
      kok = aygit ? "sudo " : ""
      plan("geçici dosyalarda FAT32 bölümleri kur (veri #{Kurulum.boyut(yerlesim.veri_boyu)}, " \
           "EFI #{Kurulum.boyut(ESP_BOYU)})#{", #{@s[:veri]} dosyalarını taşı" if @s[:veri]}",
           *("aygıt adını yazarak onay al, bağlı bölümleri çıkar" if aygit),
           *("#{kok}wipefs -a #{hedef}" if aygit),
           "#{kok}dd ile veri bölümünü #{VERI_BASI}. bayta yaz",
           "#{kok}dd ile EFI bölümünü #{yerlesim.esp_basi}. bayta yaz, ikisini geri okuyup karşılaştır",
           "#{kok}sfdisk #{hedef} <<\n#{yerlesim.sfdisk_betigi.gsub(/^/, "           ")}")
    end

    def gereksinimler(*programlar)
      eksik = programlar.uniq.reject { |p| @komut.var?(p) }
      return if eksik.empty?

      @ekran.yaz("Eksik programlar (paket: Arch / Debian / Fedora):")
      eksik.each { |p| @ekran.yaz("  #{p}: #{PAKETLER.fetch(p).join(" / ")}") }
      raise Hata, "eksik programları kurup yeniden çalıştırın."
    end

    def kaynak_programi
      return [] if @s[:efi]

      @s[:github] ? %w[sfdisk mcopy xz] : ["cargo"]
    end

    def efi_bul
      yol = @s[:efi]
      if !yol && @s[:github]
        return @ekran.yaz("  [kuru] GitHub'daki son sürüm indirilir") if kuru?

        yol = Kurulum.sistem_indir(@komut, @ekran, @yayinlar)
      end
      unless yol
        hedef = ENV["CARGO_TARGET_DIR"] || File.join(KOK_DIZIN, "target")
        yol = File.join(hedef, "x86_64-unknown-uefi/release/katharsisos.efi")
        if kuru?
          @ekran.yaz("  [kuru] cargo cekirdek  (#{yol})")
          return yol
        end
        @ekran.adim("çekirdek derleniyor (cargo cekirdek)")
        raise Hata, "derleme başarısız; yukarıdaki cargo çıktısına bakın." unless
          @komut.akit("cargo", "cekirdek", dizin: KOK_DIZIN)
      end
      yol = File.expand_path(yol)
      raise Hata, "EFI dosyası yok: #{yol}" unless File.file?(yol)
      raise Hata, "UEFI programı değil: #{yol}" unless File.binread(yol, 2) == "MZ"

      yol
    end

    def veri_kaynagi
      return nil unless @s[:veri]

      yol = File.expand_path(@s[:veri])
      raise Hata, "--veri: dosya yok: #{yol}" unless File.file?(yol)

      yol
    end

    def goster(aygit, numara = nil)
      @ekran.yaz("  #{"#{numara}) " if numara}#{aygit.tanim}" \
                 "#{"  [harici disk olabilir!]" unless aygit.cikarilabilir?}")
      aygit.bolum_satirlari.each { |s| @ekran.yaz(s) }
    end

    # --aygit verilmediyse listeler ve sorar; kendiliğinden seçmez.
    def aygit_sec(yol, en_az: 0)
      return @aygitlar.sec(yol, en_az: en_az) if yol

      uygun = @aygitlar.uygunlar(en_az: en_az)
      if uygun.empty?
        liste
        raise Hata, "uygun bir USB bellek bulunamadı."
      end
      @ekran.baslik("USB bellekler")
      uygun.each_with_index { |a, i| goster(a, i + 1) }
      cevap = @ekran.sor("Hangisi? (numara ya da ad, vazgeçmek için Enter)")
      raise Vazgecildi, "vazgeçildi." if cevap.to_s.empty?

      secilen = uygun.select.with_index(1) { |a, i| [i.to_s, a.ad, a.yol].include?(cevap) }
      raise Hata, "anlaşılmadı: #{cevap}" unless secilen.size == 1

      secilen[0]
    end

    def yerlesim_sec(aygit)
      olagan = Yerlesim.sec(aygit.boyut, tumu: false)
      hepsi = Yerlesim.sec(aygit.boyut, tumu: true)
      return hepsi if @s[:tumu]
      return olagan if olagan == hepsi

      @ekran.yaz("\nVeri bölümü #{Kurulum.boyut(olagan.veri_boyu)} olacak: KatharsisOS onu açılışta belleğe " \
                 "yükler. Kalan #{Kurulum.boyut(hepsi.veri_boyu - olagan.veri_boyu)} boş kalır.")
      return olagan if kuru? || !@ekran.uctan_uca?

      @ekran.sor("Tümünü kullanmak için 'tumu' yazın, yoksa Enter:") == "tumu" ? hepsi : olagan
    end

    def silinecekleri_goster(aygit, yerlesim, sifreli)
      @ekran.baslik("BU BELLEKTEKİ HER ŞEY SİLİNECEK")
      goster(aygit)
      @ekran.yaz("Yeni hali: #{ETIKET} (#{sifreli ? "ŞİFRELİ, " : ""}FAT32, #{Kurulum.boyut(yerlesim.veri_boyu)}) + " \
                 "#{ESP_ETIKET} (#{Kurulum.boyut(ESP_BOYU)})")
    end

    def onayla(aygit, silinir:)
      raise Vazgecildi, "onaylanmadı; hiçbir şey yazılmadı." unless @ekran.onay?(aygit, silinir: silinir)
    end

    # Okunacak/yazılacak dosya silinecek belleğin üstünde olmasın.
    def kaynak_disinda!(aygit, *yollar)
      yollar.compact.each do |yol|
        var = File.expand_path(yol)
        var = File.dirname(var) until File.exist?(var)
        gercek = "#{File.realpath(var)}/"
        next unless aygit.bagli_yerler.any? { |m| gercek.start_with?("#{m.chomp("/")}/") }

        raise Hata, "#{yol} seçtiğiniz belleğin üstünde; önce başka yere kopyalayın."
      end
    end

    # Bağlı bölümleri çıkarır. Meşgulse durur.
    def bellegi_ayir(aygit)
      return if aygit.bagli_yerler.empty?

      raise Vazgecildi, "vazgeçildi; hiçbir şey yazılmadı." unless
        @ekran.evet?("Bağlı: #{aygit.bagli_yerler.join(", ")}. Çıkarılsın mı?")

      ayir(aygit)
    end

    def ayir(aygit)
      aygit.bagli_yerler.each do |yer|
        next if @komut.calistir("umount", "--", yer, kok: true, serbest: true)

        raise Hata, "#{yer} meşgul (açık dosya ya da uçbirim var); kapatıp yeniden deneyin."
      end
    end

    def yeniden_oku(aygit)
      aygit && @aygitlar.hepsi.find { |a| a.yol == aygit.yol }
    end

    def yetki_al_ve_yeniden_denetle(aygit, en_az)
      @komut.kok_hazirla
      @aygitlar.yeniden_denetle(aygit, en_az: en_az)
    end

    # Var olan bir bellek ya da imaj üzerinde iş yapar.
    def hedefte(aygit, yol, yaz:)
      if aygit
        onayla(aygit, silinir: false) if yaz
        bellegi_ayir(aygit)
        aygit = yetki_al_ve_yeniden_denetle(aygit, 0)
        yield AygitBlok.new(@komut, aygit.yol, aygit.boyut), true
      else
        raise Hata, "dosya yok: #{yol}" unless File.file?(yol)

        blok = DosyaBlok.new(File.expand_path(yol), yazilir: yaz)
        begin
          yield blok, false
        ensure
          blok.kapat
        end
      end
    end

    # Her an açılabilir bir dosya kalır: yeni dosya doğrulanmadan eskisine dokunulmaz.
    def efiyi_degistir(kurulu, blok, efi)
      esp = kurulu.esp
      yeni = File.binread(efi)
      yedek = "#{EFI_KLASORU}/BOOTX64.OLD"
      aday = "#{EFI_KLASORU}/BOOTX64.NEW"
      esp.calistir("mdel", aday, serbest: true)
      @durum = "EFI dosyası değişmedi; `guncelle` yeniden çalıştırılabilir."
      @ekran.adim("yeni sistem yazılıyor (#{Kurulum.boyut(yeni.bytesize)})")
      esp.calistir("mcopy", efi, aday)
      blok.bosalt
      raise Hata, "yazılan dosya doğrulanamadı; eski sistem duruyor." unless esp.oku(aday) == yeni

      if esp.oku(EFI_DOSYASI)
        esp.calistir("mdel", yedek, serbest: true)
        @durum = "Güncelleme yarıda: `guncelle` komutunu yeniden çalıştırın (eskisi BOOTX64.OLD)."
        esp.calistir("mren", EFI_DOSYASI, "BOOTX64.OLD")
      end
      esp.calistir("mren", aday, "BOOTX64.EFI")
      blok.bosalt
      raise Hata, "yeni dosya doğrulanamadı; eskisi BOOTX64.OLD adıyla duruyor." unless esp.oku(EFI_DOSYASI) == yeni

      ozet_yaz(esp, yeni)
      esp.calistir("mdel", yedek, serbest: true)
      blok.bosalt
      @durum = "Güncelleme tamamlanmıştı."
      @ekran.adim("güncellendi ve doğrulandı")
    end

    # Sistemden önce: yarıda kalsa da eski sistem açılır. Burada bulunamazsa bellektekiler kalır.
    def firmware_yenile(esp, blok)
      firmware = Kurulum.firmware_bul(@komut)
      raise Hata, "firmware dosyaları doğrulanamadı; sistem değişmedi." unless Kurulum.firmware_yaz(esp, firmware)

      blok.bosalt
      Kurulum.firmware_bildir(@ekran, firmware)
    end

    def ozet_yaz(esp, veri)
      Dir.mktmpdir("katharsis-ozet-") do |dizin|
        File.write("#{dizin}/ozet", "#{Digest::SHA256.hexdigest(veri)}\n")
        esp.calistir("mdel", EFI_OZETI, serbest: true)
        esp.calistir("mcopy", "#{dizin}/ozet", EFI_OZETI)
      end
    end

    def efiyi_denetle(esp)
      veri = esp.oku(EFI_DOSYASI)
      unless veri
        @ekran.hata("EFI/BOOT/BOOTX64.EFI yok")
        return 1
      end
      ozet = Digest::SHA256.hexdigest(veri)
      kayit = esp.oku(EFI_OZETI).to_s.strip
      if ozet != kayit
        @ekran.hata("BOOTX64.EFI kurulumdaki özetle uyuşmuyor (bozulmuş olabilir): #{ozet}")
        return 1
      end
      @ekran.tamam("BOOTX64.EFI #{Kurulum.boyut(veri.bytesize)}, SHA-256 #{ozet}")
      yerel = @s[:efi] || File.join(KOK_DIZIN, "target/x86_64-unknown-uefi/release/katharsisos.efi")
      if File.file?(yerel) && Digest::SHA256.file(yerel).hexdigest != ozet
        @ekran.yaz("         (buradaki derlemeden farklı; yenilemek için `guncelle`)")
      end
      0
    end

    # Aygıtta bölüm düğümleri, imajda bölümün geçici kopyası denetlenir.
    def fsck(aygit, blok, kurulu)
      veri_blok, veri_basi = kurulu.veri_blok
      bolumler = [["veri bölümü", veri_blok, veri_basi, kurulu.veri.dolu_uzunluk],
                  ["EFI bölümü", blok, kurulu.esp_konumu, kurulu.esp_boyu]]
      Dir.mktmpdir("katharsis-denetle-", ENV["TMPDIR"] || "/var/tmp") do |dizin|
        bolumler.each_with_index.count do |(ad, kaynak, konum, boyu), i|
          # Şifreli bölümün düğümü okunamaz; çözülmüş geçici kopyası denetlenir.
          dugumden = aygit && !(kurulu.sifreli && i.zero?)
          if dugumden
            hedef = aygit.altlar.sort_by { |a| a.ad[/\d+\z/].to_i }[i]&.yol
            raise Hata, "#{aygit.yol}: bölümler henüz görünmüyor; belleği çıkarıp takın." unless hedef
          else
            hedef = File.join(dizin, "bolum#{i}")
            tam = i.zero? ? kurulu.veri_boyu - (kurulu.sifreli ? LUKS_BASLIK : 0) : boyu
            File.open(hedef, "wb") { |f| f.truncate(tam) }
            kopya = DosyaBlok.new(hedef, yazilir: true)
            Kurulum.kopyala(kaynak, konum, kopya, 0, boyu, seyrek: true)
            kopya.kapat
          end
          temiz = @komut.calistir("fsck.fat", "-n", hedef, kok: dugumden ? true : false, serbest: true)
          if temiz
            @ekran.tamam("fsck.fat: #{ad} temiz")
          else
            @ekran.hata("fsck.fat: #{ad} hatalı. Onarmak için bölümü çıkarıp `fsck.fat -a` çalıştırın.")
          end
          !temiz
        end
      end
    end

    # [yol parçaları, kaynak dosya, klasör mü]; sorunlu adlar yazmadan önce reddedilir.
    def klasoru_tara(kok)
      girdiler = []
      gorulen = {}
      tara = lambda do |dizin, parcalar|
        Dir.children(dizin, encoding: "UTF-8").sort.each do |ad|
          kaynak = File.join(dizin, ad)
          yol = [*parcalar, ad]
          next @ekran.uyari("atlandı (bağ ya da özel dosya): #{kaynak}") if
            File.symlink?(kaynak) || !(File.file?(kaynak) || File.directory?(kaynak))
          raise Hata, "FAT32'de olamayacak ad: #{kaynak.inspect}" unless Fat32.gecerli_ad?(ad)

          anahtar = yol.map { |p| Fat32.katla(p) }
          raise Hata, "yalnız harf boyu farklı iki ad var: #{kaynak}" if gorulen[anahtar]

          gorulen[anahtar] = true
          girdiler << [yol, kaynak, File.directory?(kaynak)]
          tara.call(kaynak, yol) if File.directory?(kaynak)
        end
      end
      tara.call(kok, [])
      girdiler
    end

    def sigiyor_mu!(birim, girdiler)
      gereken = girdiler.sum do |parcalar, kaynak, klasor_mu|
        var = birim.bul(parcalar)
        raise Hata, "#{parcalar.join("/")}: bellekte aynı adda başka türde bir şey var" if var && var.klasor? != klasor_mu

        boyu = klasor_mu ? 1 : File.size(kaynak)
        raise Hata, "#{kaynak}: FAT32'de dosya 4 GB'tan küçük olmalı" if boyu >= (1 << 32)

        # Üstüne yazılacak dosyanın yeri, yenisi yazıldıktan sonra boşalır; sayılmaz.
        boyu.ceildiv(birim.kume_boyu) * birim.kume_boyu
      end
      return if gereken <= birim.bos_bayt

      raise Hata, "sığmıyor: #{Kurulum.boyut(gereken)} gerekli, #{Kurulum.boyut(birim.bos_bayt)} boş."
    end

    def geri_oku(birim, girdiler)
      girdiler.each do |parcalar, kaynak, klasor_mu|
        g = birim.bul(parcalar)
        next if g && (klasor_mu || birim.oku(g) == File.binread(kaynak))

        raise Hata, "doğrulanamadı: #{parcalar.join("/")}"
      end
    end

    def nasil_acilir
      @ekran.baslik("Nasıl açılır?")
      @ekran.yaz(<<~METIN)
        1. Bellek takılıyken bilgisayarı yeniden başlatın.
        2. Açılırken önyükleme menüsü tuşuna basın:
             ASUS F8 (dizüstü Esc), MSI F11, Gigabyte F12, ASRock F11, Acer F12,
             Dell F12, HP F9 (ya da Esc), Lenovo F12, Samsung Esc, Apple: Option.
        3. Listeden USB belleği (UEFI: ...) seçin.
        Secure Boot KAPALI olmalı; yalnız UEFI (eski BIOS/CSM kipinde açılmaz).
        /Home'a yazdıklarınız bellekte kalır. Kapatmak için: ShutDown;
      METIN
    end
  end
end
