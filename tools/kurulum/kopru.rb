# frozen_string_literal: true
# Pencere ile işler arasındaki köprü. Burada GTK yoktur.
#
# İşler ayrı bir iş parçacığında, uçbirimdekiyle aynı kodla çalışır. Ekrana yazdıkları ve
# sordukları bir kuyruğa düşer; pencere kuyruğu kendi iş parçacığında boşaltır.
require "socket"
require "tmpdir"

module Kurulum
  Soru = Struct.new(:tur, :metin, :aygit, :cevap) do
    # nil "vazgeçtim" demektir.
    def cevapla(deger) = cevap.push(deger)
  end

  class PencereEkrani < Ekran
    # Olaylar: [:satir, metin], [:adim, metin], [:hata, metin], [:soru, Soru]
    def initialize(olaylar)
      super(nil, nil)
      @olaylar = olaylar
    end

    def yaz(satir = "") = @olaylar.push([:satir, satir.to_s])
    def baslik(satir) = yaz("\n#{satir}")
    def tamam(satir) = yaz("  tamam  #{satir}")
    def adim(satir) = @olaylar.push([:adim, satir])
    def hata(satir) = @olaylar.push([:hata, satir])

    # Bir sonraki parola penceresinde de görünür ("iki parola aynı değil" gibi).
    def uyari(satir)
      @uyari = satir
      yaz("  UYARI  #{satir}")
    end

    def onay?(aygit, silinir:) = bekle(silinir ? :sil : :yaz, nil, aygit) ? true : false
    def evet?(soru) = bekle(:evet, soru) ? true : false
    def sor(soru) = bekle(:metin, soru)

    def gizli_sor(soru)
      metin = [@uyari, soru].compact.join("\n\n")
      @uyari = nil
      bekle(:parola, metin)
    end

    def uctan_uca? = false

    private

    def bekle(tur, metin, aygit = nil)
      soru = Soru.new(tur, metin, aygit, Thread::Queue.new)
      @olaylar.push([:soru, soru])
      soru.cevap.pop
    end
  end

  # Yönetici parolasını sudo'nun kendisi, `askpass.rb` üzerinden bu pencereye sordurur.
  class PencereKomut < Komut
    ASKPASS = File.join(__dir__, "askpass.rb")

    def kok_onek
      raise Hata, "sudo bulunamadı; aygıta yazılamaz." unless var?("sudo")

      %w[sudo -A]
    end

    def kok_hazirla
      @parola_sayisi = 0
      return if Komut.instance_method(:calistir).bind_call(self, "-v", kok: true, serbest: true)

      raise Vazgecildi, "Yönetici izni alınamadı; hiçbir şey yazılmadı."
    end

    # İzin ilk kök komutundan önce alınır; yoksa alınamayan izin "bellek meşgul" gibi görünürdü.
    def calistir(*argv, kok: false, **ek)
      if kok && !@hazir
        kok_hazirla
        @hazir = true
      end
      super
    end

    def akit(*argv, dizin: nil)
      Open3.popen2e([argv[0], argv[0]], *argv.drop(1), **(dizin ? { chdir: dizin } : {})) do |girdi, cikti, surec|
        girdi.close
        cikti.each_line { |s| @ekran.yaz(s.dup.force_encoding("UTF-8").scrub.chomp) }
        surec.value.success?
      end
    rescue Errno::ENOENT
      nil
    end

    # Blok boyunca sudo'nun parola sorusunu dinler. Yuva yalnız kullanıcının açabildiği klasördedir.
    def parola_dinle
      Dir.mktmpdir("katharsis-parola-", ENV["XDG_RUNTIME_DIR"]) do |dizin|
        sunucu = UNIXServer.new(File.join(dizin, "yuva"))
        eski = ENV.to_h.slice("SUDO_ASKPASS", "KATHARSIS_PAROLA_YUVASI")
        ENV.update("SUDO_ASKPASS" => ASKPASS, "KATHARSIS_PAROLA_YUVASI" => sunucu.path)
        dinleyici = Thread.new { loop { parolayi_ver(sunucu.accept) } }
        yield
      ensure
        dinleyici&.kill
        sunucu&.close
        ENV.update("SUDO_ASKPASS" => nil, "KATHARSIS_PAROLA_YUVASI" => nil, **eski) if eski
      end
    end

    private

    def parolayi_ver(baglanti)
      @parola_sayisi = @parola_sayisi.to_i + 1
      @ekran.uyari("Parola kabul edilmedi, yeniden deneyin.") if @parola_sayisi > 1
      baglanti.write(@ekran.gizli_sor("Belleğe erişmek için bu bilgisayarın yönetici (sudo) parolası gerekiyor.").to_s)
    rescue Errno::EPIPE
      nil # sudo bu arada kapandı
    ensure
      baglanti.close
    end
  end
end
