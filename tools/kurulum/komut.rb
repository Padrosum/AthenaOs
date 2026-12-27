# frozen_string_literal: true
# Kullanıcıyla konuşma ve dış program çalıştırma.
require "io/console"
require "open3"
require "shellwords"

module Kurulum
  # Kullanıcıya düz Türkçe söylenecek her sorun.
  class Hata < StandardError; end

  MIB = 1 << 20
  GIB = 1 << 30

  # 1536 -> "1,5 KB"
  def self.boyut(bayt)
    ad, bolen = [["GB", GIB], ["MB", MIB], ["KB", 1024]].find { |_, b| bayt >= b }
    ad ? "#{format("%.1f", bayt.fdiv(bolen)).tr(".", ",").delete_suffix(",0")} #{ad}" : "#{bayt} bayt"
  end

  # Ekrana yazar, soru sorar. Renk yalnız uçbirimde kullanılır.
  class Ekran
    def initialize(giris = $stdin, cikis = $stdout)
      @giris = giris
      @cikis = cikis
      @bas = Process.clock_gettime(Process::CLOCK_MONOTONIC)
    end

    def yaz(satir = "") = @cikis.puts(satir)
    def baslik(satir) = yaz("\n#{boya(satir, "1")}")
    def tamam(satir) = yaz("  #{boya("tamam", "32")}  #{satir}")
    def uyari(satir) = yaz("  #{boya("UYARI", "33")}  #{satir}")
    def hata(satir) = yaz("#{boya("HATA:", "31")} #{satir}")

    # Uzun süren işin başı; geçen süreyle birlikte.
    def adim(satir)
      gecen = Process.clock_gettime(Process::CLOCK_MONOTONIC) - @bas
      yaz("[#{format("%4d", gecen)} sn] #{satir}")
    end

    # Girdi biterse (Ctrl+D) nil döner; çağıran bunu "vazgeçtim" saymalı.
    def sor(soru)
      @cikis.print("#{soru} ")
      @cikis.flush
      @giris.gets&.strip
    end

    # Yazılan görünmez.
    def gizli_sor(soru)
      @cikis.print("#{soru} ")
      @cikis.flush
      return @giris.gets&.chomp unless uctan_uca?

      cevap = @giris.noecho(&:gets)&.chomp
      @cikis.puts
      cevap
    end

    # Yazmadan önceki son onay. `silinir`: bellekteki her şey gidecek mi?
    def onay?(aygit, silinir:)
      sor("Onaylamak için aygıtın adını yazın (#{aygit.ad}):") == aygit.ad
    end

    def evet?(soru) = sor("#{soru} [e/H]").to_s.downcase.start_with?("e")

    def uctan_uca? = @giris.tty?

    private

    def boya(satir, kod) = @cikis.tty? ? "\e[#{kod}m#{satir}\e[0m" : satir
  end

  # Dış programlar hep dizi biçiminde çalışır: kabuk yok, tırnak derdi yok.
  class Komut
    def initialize(ekran)
      @ekran = ekran
    end

    def var?(program)
      yollar = ENV.fetch("PATH", "").split(File::PATH_SEPARATOR) + %w[/usr/sbin /sbin]
      yollar.any? { |dizin| File.executable?(File.join(dizin, program)) }
    end

    # Kök yetkisi gereken komutların önüne gelen program.
    def kok_onek
      @kok_onek ||=
        if var?("sudo") && (@ekran.uctan_uca? || !var?("pkexec")) then ["sudo"]
        elsif var?("pkexec")
          @ekran.uyari("sudo için uçbirim yok; pkexec her adımda parola sorabilir.")
          ["pkexec"]
        else
          raise Hata, "sudo ya da pkexec bulunamadı; aygıta yazılamaz."
        end
    end

    # Parolayı en başta sorar: denetim ile ilk yazma arasına bekleme girmesin.
    def kok_hazirla
      return unless kok_onek == ["sudo"]

      @ekran.yaz("Aygıta yazmak için yönetici parolanız gerekiyor (sudo).")
      calistir("-v", kok: true)
    end

    # Programın çıktısını (ikili) döndürür. Çıkış kodu sıfır değilse Hata;
    # olmaması olağan işlerde `serbest: true` verilir ve nil döner.
    def calistir(*argv, kok: false, girdi: nil, serbest: false)
      argv = kok_onek + argv if kok
      cikti, hata, oldu = isle(argv, girdi)
      return cikti if oldu
      return nil if serbest

      son = hata.to_s.dup.force_encoding("UTF-8").scrub.strip.lines.last(4).join
      raise Hata, "komut başarısız: #{argv.shelljoin}\n#{son}"
    end

    # Çıktısı doğrudan ekrana akan komut (derleme, QEMU).
    def akit(*argv, dizin: nil)
      secenek = dizin ? { chdir: dizin } : {}
      system([argv[0], argv[0]], *argv.drop(1), **secenek)
    end

    # Testlerin değiştirdiği tek yer: gerçekten süreç açan kısım.
    def isle(argv, girdi)
      cikti, hata, durum = Open3.capture3([argv[0], argv[0]], *argv.drop(1),
                                          stdin_data: girdi.to_s, binmode: true)
      [cikti, hata, durum.success?]
    rescue Errno::ENOENT
      ["", "#{argv[0]}: program bulunamadı", false]
    end
  end
end
