# frozen_string_literal: true
# Diskleri bulur ve hangisine yazılabileceğine karar verir. Projenin en önemli
# güvenlik kuralları buradadır; hiçbir seçenek bunları kapatmaz.
require "json"

module Kurulum
  EN_BUYUK_DISK = 2 << 40 # 2 TB
  LSBLK_SUTUNLARI = "NAME,PATH,TYPE,SIZE,RM,RO,TRAN,MODEL,SERIAL,LABEL,FSTYPE,UUID,MOUNTPOINTS,LOG-SEC"
  # Kullanıcının elle ya da masaüstünün kendiliğinden bağladığı yerler.
  KULLANICI_BAGLAMA = %r{\A/(run/media|media|mnt)/}
  # Bağlı görünmese de sistemin parçası olabilecek üyelikler.
  UYELIKLER = %w[LVM2_member linux_raid_member zfs_member].freeze

  # lsblk'nin bir satırı ve altındakiler.
  class Aygit
    attr_reader :veri, :altlar

    def initialize(veri)
      @veri = veri
      @altlar = veri.fetch("children", []).map { |alt| Aygit.new(alt) }
    end

    def ad = veri["name"]
    def yol = veri["path"]
    def tur = veri["type"]
    def boyut = veri["size"].to_i
    def model = veri["model"].to_s.strip
    def seri = veri["serial"].to_s.strip
    def usb? = veri["tran"] == "usb"
    def cikarilabilir? = [true, "1"].include?(veri["rm"])
    def salt_okunur? = [true, "1"].include?(veri["ro"])
    def baglamalar = Array(veri["mountpoints"]).compact

    # Kendisi ve bütün alt aygıtları.
    def hepsi = [self, *altlar.flat_map(&:hepsi)]
    def bagli_yerler = hepsi.flat_map(&:baglamalar)

    # İsimler (sdb, sdc) yeniden dağıtılabilir; bellek bunlarla tanınır.
    def kimlik = [model, seri, boyut]

    def tanim
      "#{yol}  #{Kurulum.boyut(boyut)}  #{model.empty? ? "(model bilinmiyor)" : model}" \
        "#{"  seri #{seri}" unless seri.empty?}"
    end

    def bolum_satirlari
      return ["    (bölüm tablosu yok#{", #{veri["fstype"]}" if veri["fstype"]})"] if altlar.empty?

      altlar.map do |b|
        bagli = b.bagli_yerler.empty? ? "bağlı değil" : "bağlı: #{b.bagli_yerler.join(", ")}"
        "    #{b.ad}  #{Kurulum.boyut(b.boyut)}  #{b.veri["fstype"] || "?"}  " \
          "etiket #{b.veri["label"] || "-"}  #{bagli}"
      end
    end
  end

  # lsblk çıktısından seçim yapar.
  class Aygitlar
    def initialize(komut)
      @komut = komut
    end

    def hepsi
      json = @komut.calistir("lsblk", "-J", "-b", "-o", LSBLK_SUTUNLARI)
      JSON.parse(json.dup.force_encoding("UTF-8").scrub)["blockdevices"].map { |v| Aygit.new(v) }
    rescue JSON::ParserError
      raise Hata, "lsblk çıktısı okunamadı."
    end

    # Yazılamayacaksa nedeni, yazılabilirse nil.
    def self.engel(aygit, tumu, en_az: 0)
      return "bütün disk değil" unless aygit.tur == "disk"
      return "çıkarılabilir ya da USB değil" unless aygit.cikarilabilir? || aygit.usb?
      return "salt okunur (kilit düğmesine bakın)" if aygit.salt_okunur?
      return "2 TB'tan büyük" if aygit.boyut > EN_BUYUK_DISK
      return "çok küçük (#{Kurulum.boyut(aygit.boyut)}, en az #{Kurulum.boyut(en_az)})" if aygit.boyut < en_az
      return "sektör boyu 512 değil; KatharsisOS okuyamaz" unless aygit.veri["log-sec"].to_i == 512

      sistem = aygit.bagli_yerler.grep_v(KULLANICI_BAGLAMA)
      return "sistem kullanıyor (#{sistem.join(", ")})" unless sistem.empty?
      return "üzerinde LVM, RAID ya da şifreli birim açık" if aygit.hepsi.drop(1).any? { |a| a.tur != "part" }
      return "bir LVM, RAID ya da ZFS dizisinin üyesi" if aygit.hepsi.any? { |a| UYELIKLER.include?(a.veri["fstype"]) }
      return "bağlı bir dosya sisteminin parçası" if paylasilan?(aygit, tumu)

      nil
    end

    # Çok diskli btrfs'te bağlama noktası yalnız bir diskte görünür; UUID ele verir.
    def self.paylasilan?(aygit, tumu)
      baskalari = tumu.reject { |d| d.yol == aygit.yol }.flat_map(&:hepsi)
      bagli = baskalari.reject { |a| a.baglamalar.empty? }.filter_map { |a| a.veri["uuid"] }
      aygit.hepsi.any? { |a| bagli.include?(a.veri["uuid"]) }
    end

    def uygunlar(en_az: 0)
      tumu = hepsi
      tumu.select { |a| Aygitlar.engel(a, tumu, en_az: en_az).nil? }
    end

    # Adı verilen aygıtı bulur ve kuralları uygular.
    def sec(yol, en_az: 0)
      gercek = File.exist?(yol) ? File.realpath(yol) : yol
      gercek = "/dev/#{gercek}" unless gercek.include?("/")
      tumu = hepsi
      bulunan = tumu.select { |a| a.yol == gercek }
      if bulunan.empty?
        bolum = tumu.find { |a| a.hepsi.any? { |alt| alt.yol == gercek } }
        raise Hata, "#{gercek} bir bölüm; bütün diski verin: #{bolum.yol}" if bolum

        raise Hata, "aygıt bulunamadı: #{gercek}"
      end
      raise Hata, "#{gercek} adıyla birden çok aygıt var; güvenli değil." if bulunan.size > 1

      denetle!(bulunan[0], tumu, en_az)
    end

    # İlk yazmadan hemen önce: aynı bellek, aynı adla, hâlâ kurallara uyuyor mu?
    def yeniden_denetle(eski, en_az: 0)
      tumu = hepsi
      ayni = tumu.select { |a| a.kimlik == eski.kimlik }
      raise Hata, "#{eski.yol} artık takılı değil; hiçbir şey yazılmadı." if ayni.empty?
      if ayni.size > 1
        raise Hata, "aynı model, seri ve boyda #{ayni.size} aygıt var; ötekini çıkarıp yeniden deneyin."
      end
      unless ayni[0].yol == eski.yol
        raise Hata, "aygıt adı değişmiş (#{eski.yol} -> #{ayni[0].yol}); hiçbir şey yazılmadı."
      end

      yeni = denetle!(ayni[0], tumu, en_az)
      raise Hata, "#{yeni.yol} yeniden bağlanmış; hiçbir şey yazılmadı." unless yeni.bagli_yerler.empty?

      yeni
    end

    private

    def denetle!(aygit, tumu, en_az)
      neden = Aygitlar.engel(aygit, tumu, en_az: en_az)
      raise Hata, "#{aygit.yol} kullanılamaz: #{neden}." if neden

      aygit
    end
  end
end
