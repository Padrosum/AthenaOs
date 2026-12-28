# frozen_string_literal: true
# Şifreli veri bölümü: LUKS2, AES-256-XTS, Argon2id. Başlığı ve anahtarı cryptsetup üretir
# (kök yetkisi istemez); buradaki kod yalnız sektörleri o anahtarla çözüp şifreler.
require "openssl"
require "tmpdir"

module Kurulum
  LUKS_BASLIK = 16 * MIB
  LUKS_TURU = "CA7D7CCB-63ED-4C53-861C-1742536059CC"
  EN_KISA_PAROLA = 8
  SEKTOR = 512

  # Çekirdek Argon2'yi tek iş parçacığında hesaplar: 128 MB ve 6 tur, denenen her parolaya
  # yaklaşık yarım-iki saniye.
  LUKS_BICIMI = %w[
    luksFormat --batch-mode --type luks2 --cipher aes-xts-plain64 --key-size 512 --hash sha256
    --sector-size 512 --pbkdf argon2id --pbkdf-memory 131072 --pbkdf-parallel 1
    --pbkdf-force-iterations 6 --key-file -
  ].freeze

  # Bir bölümün şifreli içi; konumlar çözülmüş birimin başından sayılır.
  class SifreliBlok
    def initialize(blok, bolum_basi, anahtar)
      @blok = blok
      @bas = bolum_basi + LUKS_BASLIK
      @anahtar = anahtar
    end

    def yol = @blok.yol
    def boyut = @blok.boyut - @bas
    def bosalt = @blok.bosalt
    def kapat = @blok.kapat

    def oku(konum, uzunluk)
      bas = konum / SEKTOR * SEKTOR
      son = (konum + uzunluk).ceildiv(SEKTOR) * SEKTOR
      cevir(:decrypt, bas, @blok.oku(@bas + bas, son - bas)).byteslice(konum - bas, uzunluk)
    end

    def yaz(konum, veri)
      bas = konum / SEKTOR * SEKTOR
      son = (konum + veri.bytesize).ceildiv(SEKTOR) * SEKTOR
      if bas != konum || son != konum + veri.bytesize
        tam = oku(bas, son - bas)
        tam[konum - bas, veri.bytesize] = veri.b
        veri = tam
      end
      @blok.yaz(@bas + bas, cevir(:encrypt, bas, veri))
    end

    private

    def cevir(yon, konum, veri)
      c = OpenSSL::Cipher.new("aes-256-xts").public_send(yon)
      c.key = @anahtar
      ilk = konum / SEKTOR
      cikti = String.new(capacity: veri.bytesize, encoding: Encoding::BINARY)
      (0...veri.bytesize / SEKTOR).each do |i|
        c.iv = [ilk + i, 0].pack("Q<2")
        cikti << c.update(veri.byteslice(i * SEKTOR, SEKTOR))
      end
      cikti
    end
  end

  # Bölüm bizim şifreli bölümümüz mü?
  def self.sifreli?(blok, konum)
    bas = blok.oku(konum, 72)
    bas.start_with?("LUKS\xBA\xBE\0\2".b) && bas.byteslice(24, 48).unpack1("Z*") == ETIKET
  end

  # Yeni başlık: [16 MB'lık başlık, anahtar].
  def self.luks_olustur(komut, dizin, parola)
    yol = File.join(dizin, "luks.img")
    File.open(yol, "wb", 0o600) { |f| f.truncate(LUKS_BASLIK + MIB) }
    komut.calistir("cryptsetup", *LUKS_BICIMI, "--label", ETIKET, yol, girdi: parola)
    baslik = File.binread(yol, LUKS_BASLIK)
    [baslik, luks_anahtari(komut, dizin, yol, parola)]
  ensure
    File.delete(yol) if yol && File.exist?(yol)
  end

  def self.luks_anahtari(komut, dizin, yol, parola)
    cikti = File.join(dizin, "anahtar")
    oldu = komut.calistir("cryptsetup", "luksDump", "--batch-mode", "--dump-volume-key",
                          "--volume-key-file", cikti, "--key-file", "-", yol, girdi: parola, serbest: true)
    oldu && File.binread(cikti)
  ensure
    if cikti && File.exist?(cikti)
      File.chmod(0o600, cikti)
      File.binwrite(cikti, "\0" * 64)
      File.delete(cikti)
    end
  end

  # Şifreli bölümü açar; `parola` üç kez sorulan bir işlevdir.
  def self.luks_ac(komut, blok, konum, parola)
    anahtar_dizini do |dizin|
      yol = File.join(dizin, "baslik")
      File.binwrite(yol, blok.oku(konum, LUKS_BASLIK))
      3.times do
        anahtar = luks_anahtari(komut, dizin, yol, parola.call)
        return SifreliBlok.new(blok, konum, anahtar) if anahtar
      end
      raise SifreYanlis, "parola üç kez yanlış girildi."
    end
  end

  # Anahtar diske değil, bellekteki dosya sistemine iner.
  def self.anahtar_dizini(&) = Dir.mktmpdir("katharsis-anahtar-", File.writable?("/dev/shm") ? "/dev/shm" : nil, &)
end
