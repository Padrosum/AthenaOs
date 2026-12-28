# frozen_string_literal: true
# Wi-Fi kartının (MediaTek MT7921) kapalı firmware dosyaları. Depoda ve çekirdekte durmazlar:
# çalışan Linux'un linux-firmware paketinden alınıp belleğin EFI bölümüne kopyalanırlar.
require "tmpdir"

module Kurulum
  FIRMWARE_KLASORU = "::/EFI/mediatek"
  FIRMWARE_ADLARI = %w[WIFI_MT7961_patch_mcu_1_2_hdr.bin WIFI_RAM_CODE_MT7961_1.bin].freeze
  FIRMWARE_LISANSI = File.join(__dir__, "LICENCE.mediatek")

  # { ad => içerik }; biri bile eksikse boş, çünkü kart ikisini de ister.
  # KATHARSIS_FIRMWARE dosyaların aranacağı klasörü değiştirir.
  def self.firmware_bul(komut)
    klasor = ENV["KATHARSIS_FIRMWARE"] || "/lib/firmware/mediatek"
    bulunan = FIRMWARE_ADLARI.to_h do |ad|
      yol = File.join(klasor, ad)
      veri = if File.file?(yol) then File.binread(yol)
             elsif File.file?("#{yol}.zst") then komut.calistir("zstd", "-dcq", "#{yol}.zst", serbest: true)
             elsif File.file?("#{yol}.xz") then komut.calistir("xz", "-dc", "#{yol}.xz", serbest: true)
             end
      [ad, veri]
    end
    bulunan.values.any? { |v| v.nil? || v.empty? } ? {} : bulunan
  end

  # Aynı olan dosyaya dokunmaz. Yazılanı geri okuyup karşılaştırır; doğruysa true.
  def self.firmware_yaz(esp, dosyalar)
    return true if dosyalar.empty?

    esp.calistir("mmd", FIRMWARE_KLASORU, serbest: true) unless esp.calistir("mdir", "-b", FIRMWARE_KLASORU, serbest: true)
    dosyalar = dosyalar.merge(File.basename(FIRMWARE_LISANSI) => File.binread(FIRMWARE_LISANSI))
    Dir.mktmpdir("katharsis-firmware-") do |dizin|
      dosyalar.all? do |ad, veri|
        hedef = "#{FIRMWARE_KLASORU}/#{ad}"
        next true if esp.oku(hedef) == veri

        yol = File.join(dizin, ad)
        File.binwrite(yol, veri)
        esp.calistir("mdel", hedef, serbest: true)
        esp.calistir("mcopy", yol, hedef)
        esp.oku(hedef) == veri
      end
    end
  end

  def self.firmware_bildir(ekran, dosyalar)
    if dosyalar.empty?
      ekran.uyari("Wi-Fi firmware'i bu Linux'ta bulunamadı (linux-firmware paketi, zstd); MT7921 kartı çalışmaz")
    else
      ekran.tamam("Wi-Fi firmware'i (MT7921) EFI bölümünde")
    end
  end
end
