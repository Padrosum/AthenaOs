# frozen_string_literal: true
# Bayt konumuyla okunup yazılan iki hedef: imaj dosyası ve gerçek aygıt.
# Geri kalan kod hangisiyle çalıştığını bilmez.
require "digest"

module Kurulum
  PARCA = 4 * MIB

  # İmaj dosyası; kök yetkisi istemez.
  class DosyaBlok
    attr_reader :yol

    def initialize(yol, yazilir: false)
      @yol = yol
      @dosya = File.open(yol, yazilir ? "r+b" : "rb")
    end

    def boyut = @dosya.size

    def oku(konum, uzunluk)
      @dosya.seek(konum)
      veri = @dosya.read(uzunluk)
      raise Hata, "#{yol}: beklenenden kısa (#{konum})" unless veri && veri.bytesize == uzunluk

      veri
    end

    def yaz(konum, veri)
      @dosya.seek(konum)
      @dosya.write(veri)
    end

    def bosalt
      @dosya.flush
      @dosya.fsync
    end

    def kapat = @dosya.close
  end

  # Gerçek aygıt: kök yetkisi yalnız `dd` sürecine verilir.
  class AygitBlok
    attr_reader :yol, :boyut

    def initialize(komut, yol, boyut)
      @komut = komut
      @yol = yol
      @boyut = boyut
    end

    def oku(konum, uzunluk)
      veri = @komut.calistir("dd", "if=#{yol}", "iflag=skip_bytes,count_bytes,fullblock", "bs=1M",
                             "skip=#{konum}", "count=#{uzunluk}", "status=none", kok: true)
      raise Hata, "#{yol}: okuma yarım kaldı (bellek çıkarılmış olabilir)" unless veri.bytesize == uzunluk

      veri
    end

    def yaz(konum, veri)
      @komut.calistir("dd", "of=#{yol}", "iflag=fullblock", "oflag=seek_bytes", "conv=notrunc", "bs=1M",
                      "seek=#{konum}", "status=none", kok: true, girdi: veri)
    end

    # Yazılanları belleğe indirir ve önbelleği atar: sonraki okuma aygıttan gelir.
    def bosalt
      @komut.calistir("sync")
      @komut.calistir("blockdev", "--flushbufs", yol, kok: true)
    end

    def kapat; end
  end

  # `uzunluk` baytı parça parça taşır; `seyrek` yeni (sıfır dolu) dosyada boşlukları atlar.
  def self.kopyala(kaynak, kaynak_konum, hedef, hedef_konum, uzunluk, seyrek: false)
    ozet = Digest::SHA256.new
    (0...uzunluk).step(PARCA) do |i|
      parca = kaynak.oku(kaynak_konum + i, [PARCA, uzunluk - i].min)
      ozet << parca
      hedef.yaz(hedef_konum + i, parca) unless seyrek && parca.count("\0") == parca.bytesize
    end
    ozet.hexdigest
  end

  def self.ozet(blok, konum, uzunluk)
    ozet = Digest::SHA256.new
    (0...uzunluk).step(PARCA) { |i| ozet << blok.oku(konum + i, [PARCA, uzunluk - i].min) }
    ozet.hexdigest
  end
end
