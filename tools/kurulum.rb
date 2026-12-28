#!/usr/bin/env ruby
# frozen_string_literal: true
# KatharsisOS USB kurulum aracı. `ruby tools/kurulum.rb yardim` komutları gösterir.
require "optparse"

%w[komut aygit blok fat32 sifre firmware birim github isler qemu].each { |d| require_relative "kurulum/#{d}" }

module Kurulum
  YARDIM = <<~METIN
    KatharsisOS USB kurulum aracı

    Kullanım: ruby tools/kurulum.rb [komut] [seçenekler]

      (komutsuz)                    adım adım kurulum
      kur [--aygit /dev/sdX]        belleği siler ve KatharsisOS kurar
      liste                         takılı bellekler ve dokunulmayacak diskler
      guncelle [aygıt|imaj]         yalnız sistemi (EFI bölümü) yeniler; dosyalar kalır
      yedekle <aygıt|imaj> <klasör> /Home dosyalarını boş bir klasöre kopyalar
      geri-yukle <aygıt|imaj> <klasör>  klasördekileri /Home'a kopyalar
      denetle <aygıt|imaj>          bölüm tablosu, fsck.fat, EFI özeti
      dene <aygıt|imaj>             QEMU'da USB bellek olarak açar; hiçbir şey yazılmaz
      imaj <dosya> [--boyut MB]     aynı yerleşimle imaj dosyası (kök yetkisi istemez)
      yardim

    Seçenekler:
      --aygit YOL    kur, guncelle: hedef disk (ör. /dev/sdb)
      --github       derlemek yerine GitHub'daki son sürümü indirir
      --efi DOSYA    derlemek yerine bu EFI dosyasını kullan
      --veri İMAJ    kur, imaj: eski disk imajındaki dosyaları taşı (kalici/home.img)
      --sifreli      kur, imaj: dosyalar parolayla şifrelenir (LUKS2); --sifresiz sormadan şifresiz kurar
      --tumu         kur: veri bölümü diskin tamamı olsun (olağan: en çok 4 GB)
      --boyut MB     imaj: toplam boy (olağan 512)
      --ekransiz     dene: pencere açma, yalnız seri çıktı
      --kuru         adımları yazar, hiçbir şeyi değiştirmez
  METIN

  # komut adı => [yöntem, en az argüman, en çok argüman]
  KOMUTLAR = {
    "kur" => [:kur, 0, 0], "liste" => [:liste, 0, 0], "guncelle" => [:guncelle, 0, 1],
    "yedekle" => [:yedekle, 2, 2], "geri-yukle" => [:geri_yukle, 2, 2],
    "denetle" => [:denetle, 1, 1], "dene" => [:dene, 1, 1], "imaj" => [:imaj, 1, 1]
  }.freeze

  def self.ayristir(argv)
    secenekler = {}
    ayristirici = OptionParser.new do |o|
      o.on("--aygit YOL") { |v| secenekler[:aygit] = v }
      o.on("--efi DOSYA") { |v| secenekler[:efi] = v }
      o.on("--github") { secenekler[:github] = true }
      o.on("--veri DOSYA") { |v| secenekler[:veri] = v }
      o.on("--boyut MB", OptionParser::DecimalInteger) { |v| secenekler[:boyut] = v }
      o.on("--sifreli") { secenekler[:sifreli] = true }
      o.on("--sifresiz") { secenekler[:sifreli] = false }
      o.on("--tumu") { secenekler[:tumu] = true }
      o.on("--ekransiz") { secenekler[:ekransiz] = true }
      o.on("--kuru") { secenekler[:kuru] = true }
      o.on("-h", "--help") { secenekler[:yardim] = true }
    end
    [ayristirici.parse(argv), secenekler]
  end

  # Çıkış kodunu döndürür.
  def self.calistir(argv, ekran: Ekran.new, komut: Komut.new(ekran))
    argumanlar, secenekler = ayristir(argv)
    ad = argumanlar.shift || "kur"
    if secenekler[:yardim] || ad == "yardim"
      ekran.yaz(YARDIM)
      return 0
    end
    yontem, en_az, en_cok = KOMUTLAR[ad]
    unless yontem && argumanlar.size.between?(en_az, en_cok)
      ekran.yaz(YARDIM)
      return 2
    end
    raise Hata, "sudo ile çalıştırmayın; gerektiğinde araç kendisi ister." if Process.uid.zero?

    isler = Isler.new(ekran, komut, secenekler)
    isler.public_send(yontem, *argumanlar)
    0
  rescue Vazgecildi => e
    ekran.yaz(e.message)
    1
  rescue Hata, SystemCallError => e
    ekran.hata(e.message)
    ekran.yaz(isler.durum) if isler
    1
  rescue OptionParser::ParseError => e
    ekran.hata(e.message)
    2
  rescue Interrupt
    ekran.yaz("\nKesildi (Ctrl+C). #{isler&.durum}")
    130
  end
end

exit Kurulum.calistir(ARGV) if $PROGRAM_NAME == __FILE__
