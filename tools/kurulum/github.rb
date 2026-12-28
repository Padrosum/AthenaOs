# frozen_string_literal: true
# GitHub'da yayımlanan sürümler: KatharsisOS'un kendisi (v0.9.0) ve bu araç (arac-v1.0.0).
#
# İndirilen her dosya, GitHub'ın o dosya için bildirdiği SHA-256 ile karşılaştırılır.
require "digest"
require "fileutils"
require "json"
require "net/http"
require "tmpdir"

module Kurulum
  ARAC_SURUMU = "1.0.0"
  YAYIN_ADRESI = "https://api.github.com/repos/Padrosum/KatharsisOS/releases?per_page=100"

  # Yalnız HTTPS; yönlendirmeyi izler. Gelen parçaları bloka verir.
  def self.https_oku(adres, kalan = 5, &blok)
    raise Hata, "GitHub çok fazla yönlendirdi." if kalan.zero?

    uri = URI(adres)
    raise Hata, "güvenli olmayan adres: #{adres}" unless uri.is_a?(URI::HTTPS)

    yeni = nil
    Net::HTTP.start(uri.host, uri.port, use_ssl: true, open_timeout: 10, read_timeout: 30) do |http|
      http.request_get(uri.request_uri, "User-Agent" => "KatharsisOS-USB") do |cevap|
        case cevap
        when Net::HTTPSuccess then cevap.read_body(&blok)
        when Net::HTTPRedirection then yeni = URI.join(adres, cevap["location"]).to_s
        else raise Hata, "GitHub #{cevap.code} döndürdü; biraz sonra yeniden deneyin."
        end
      end
    end
    https_oku(yeni, kalan - 1, &blok) if yeni
  rescue SocketError, SystemCallError, Timeout::Error, OpenSSL::SSL::SSLError, EOFError, Net::ProtocolError => e
    raise Hata, "GitHub'a ulaşılamadı: #{e.message}"
  end

  Yayin = Struct.new(:surum, :dosya, :adres, :ozet, :boy)

  class Yayinlar
    # `oku` sınamalar içindir.
    def initialize(oku: Kurulum.method(:https_oku))
      @oku = oku
    end

    # En yeni KatharsisOS ve en yeni araç; yayımlanmamışsa nil. 1.0.0 ve öncesi eski adla (AthenaOs) yayımlandı.
    def sistem = en_yeni(/\Av(\d+(?:\.\d+)*)\z/, /\A(?:KatharsisOS|AthenaOs)-[\w.]+-usb\.img\.xz\z/)
    def arac = en_yeni(/\Aarac-v(\d+(?:\.\d+)*)\z/, /\A[\w.-]+\.AppImage\z/)

    def yeni_arac
      a = arac
      a if a && Gem::Version.new(a.surum) > Gem::Version.new(ARAC_SURUMU)
    end

    # Dosyanın yolunu döndürür; özeti tutan eski indirme yeniden kullanılır. Bloka yüzde verilir.
    def indir(yayin, klasor)
      hedef = File.join(klasor, yayin.dosya)
      return hedef if File.file?(hedef) && Digest::SHA256.file(hedef).hexdigest == yayin.ozet

      FileUtils.mkdir_p(klasor)
      yarim = "#{hedef}.yarim-#{Process.pid}"
      ozet = Digest::SHA256.new
      gelen = 0
      File.open(yarim, "wb") do |f|
        @oku.call(yayin.adres) do |parca|
          f.write(parca)
          ozet << parca
          gelen += parca.bytesize
          raise Hata, "#{yayin.dosya}: beklenenden büyük; indirme durduruldu." if gelen > yayin.boy

          yield gelen * 100 / yayin.boy if block_given?
        end
      end
      raise Hata, "#{yayin.dosya}: indirilen dosyanın özeti tutmuyor; kullanılmadı." if ozet.hexdigest != yayin.ozet

      File.rename(yarim, hedef)
      hedef
    ensure
      FileUtils.rm_f(yarim) if yarim
    end

    private

    def liste
      @liste ||= begin
        metin = +""
        @oku.call(YAYIN_ADRESI) { |parca| metin << parca }
        JSON.parse(metin)
      end
    rescue JSON::ParserError
      raise Hata, "GitHub'ın cevabı anlaşılamadı."
    end

    def en_yeni(etiket, dosya)
      bulunan = liste.filter_map do |y|
        surum = y["tag_name"].to_s[etiket, 1]
        next if !surum || y["draft"] || y["prerelease"]

        d = y["assets"].find { |a| a["name"].match?(dosya) && a["digest"].to_s.match?(/\Asha256:\h{64}\z/) }
        d && Yayin.new(surum, d["name"], d["browser_download_url"], d["digest"].delete_prefix("sha256:"), d["size"])
      end
      bulunan.max_by { |y| Gem::Version.new(y.surum) }
    end
  end

  def self.onbellek
    File.join(ENV["XDG_CACHE_HOME"] || File.join(Dir.home, ".cache"), "katharsisos-usb")
  end

  # Yüzdeyi onar onar bildirir.
  def self.ilerleme(ekran, ne)
    son = -10
    lambda do |yuzde|
      next if yuzde < son + 10

      son = yuzde / 10 * 10
      ekran.adim("#{ne} indiriliyor (%#{son})")
    end
  end

  # Son sürümün USB imajını indirir, içindeki sistem dosyasını çıkarır ve yolunu döndürür.
  def self.sistem_indir(komut, ekran, yayinlar)
    ekran.adim("GitHub'da son sürüme bakılıyor")
    yayin = yayinlar.sistem or raise Hata, "GitHub'da kurulabilecek bir KatharsisOS sürümü yok."
    paket = yayinlar.indir(yayin, onbellek, &ilerleme(ekran, "KatharsisOS #{yayin.surum}"))
    efi = File.join(onbellek, "KatharsisOS-#{yayin.surum}.efi")
    Dir.mktmpdir("acik-", onbellek) do |dizin|
      img = File.join(dizin, "usb.img")
      FileUtils.cp(paket, "#{img}.xz")
      komut.calistir("xz", "-d", "#{img}.xz")
      blok = DosyaBlok.new(img)
      esp = Kurulu.ac(komut, blok).esp
      veri = esp.oku(EFI_DOSYASI)
      blok.kapat
      raise Hata, "KatharsisOS #{yayin.surum} paketinde sistem dosyası yok." unless veri&.start_with?("MZ")

      File.binwrite("#{img}.efi", veri)
      File.rename("#{img}.efi", efi)
    end
    ekran.tamam("KatharsisOS #{yayin.surum} indirildi, SHA-256 doğru")
    efi
  end

  # Çalışan AppImage'ın yerine yenisini koyar. Açık olan araç eski dosyayla sürer.
  def self.araci_guncelle(ekran, yayinlar, yol)
    yayin = yayinlar.yeni_arac or raise Hata, "Aracın daha yeni bir sürümü yok."
    yeni = yayinlar.indir(yayin, onbellek, &ilerleme(ekran, "Araç #{yayin.surum}"))
    gecici = "#{yol}.yeni-#{Process.pid}"
    FileUtils.cp(yeni, gecici)
    File.chmod(0o755, gecici)
    File.rename(gecici, yol)
    FileUtils.rm_f(yeni)
    ekran.adim("Araç #{yayin.surum} yerine kondu. Kullanmak için kapatıp yeniden aç.")
  ensure
    FileUtils.rm_f(gecici) if gecici
  end
end
