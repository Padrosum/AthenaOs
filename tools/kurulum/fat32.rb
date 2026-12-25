# frozen_string_literal: true
# Küçük bir FAT32 okuyucu ve yazıcı.
#
# Neden mtools değil: mtools kısa Türkçe adları sessizce bozuyor ("ş.txt" -> "s.txt",
# "ışık" -> "isik"). Burada her ada uzun ad (UTF-16) yazılır, ad olduğu gibi kalır.
# Biçimlendirmeyi yine mkfs.fat yapar.

module Kurulum
  class Fat32
    # Klasördeki bir dosya ya da alt klasör. `sira`, kısa girdinin klasör içindeki yeridir.
    Girdi = Struct.new(:ad, :klasor, :kume, :boyut, :zaman, :sira, :kisa, keyword_init: true) do
      alias_method :klasor?, :klasor
    end

    SON = 0x0FFF_FFFF
    # Uzun ad girdisinde 13 harfin (UTF-16) yerleri.
    HARF_YERLERI = [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30].freeze

    # Çekirdeğin, Windows'un ve Linux'un kabul ettiği adlar.
    def self.gecerli_ad?(ad)
      ad.valid_encoding? && !ad.empty? && ad.encode("UTF-16LE").bytesize <= 510 &&
        !ad.end_with?(".", " ") && !ad.match?(/[\x00-\x1f\x7f"*\/:<>?\\|]/)
    end

    # FAT büyük küçük harf ayırmaz; çekirdek gibi `ı` yine de `I` sayılmaz.
    def self.katla(ad)
      ad.each_char.map { |c| c != "ı" && c.upcase.length == 1 ? c.upcase : c }.join
    end

    def initialize(blok, konum = 0)
      @blok = blok
      @konum = konum
      bpb = blok.oku(konum, 512)
      sektor, @kume_sektor, ayrilmis, @kopya, kok_girdi = bpb.unpack("@11 v C v C v")
      toplam, @fat_sektor = bpb.unpack("@32 V V")
      @kok, @bilgi_sektor = bpb.unpack("@44 V v")
      uygun = bpb.byteslice(510, 2) == "\x55\xAA".b && sektor == 512 && kok_girdi.zero? &&
              @kume_sektor.positive? && (@kume_sektor & (@kume_sektor - 1)).zero? &&
              ayrilmis.positive? && (1..2).cover?(@kopya) && @fat_sektor.positive?
      raise Hata, "FAT32 birimi değil" unless uygun

      @fat_bas = ayrilmis
      @veri_bas = ayrilmis + @kopya * @fat_sektor
      @kume_sayisi = (toplam - @veri_bas) / @kume_sektor
      raise Hata, "FAT32 değil: küme sayısı #{@kume_sayisi} (en az 65525)" if @kume_sayisi < 65_525

      @fat = blok.oku(konum + @fat_bas * 512, @fat_sektor * 512).unpack("V*")
      @kirli = {}
      @aranan = 2
    end

    attr_reader :kume_sayisi, :kok

    def kume_boyu = @kume_sektor * 512

    def etiket
      klasor_oku(@kok)[1].each_slice_32 do |e|
        break if e.getbyte(0).zero?
        next if e.getbyte(0) == 0xE5 || e.getbyte(11) & 0x3F == 0x0F || e.getbyte(11) & 0x08 == 0

        return e.byteslice(0, 11).force_encoding("CP850").encode("UTF-8").rstrip
      end
      ""
    end

    def bos_bayt = (2...(@kume_sayisi + 2)).count { |k| @fat[k].nobits?(SON) } * kume_boyu

    # Aynı birimi aygıttan yeniden okur.
    def yeniden_ac = self.class.new(@blok, @konum)

    # Birimin başından, dolu son kümenin sonuna kadar olan bayt: yeni biçimlenmiş
    # birimi taşımak için yalnız bu kadarını kopyalamak yeter.
    def dolu_uzunluk
      son = (@kume_sayisi + 1).downto(2).find { |k| @fat[k].anybits?(SON) } || 2
      kume_konumu(son + 1) - @konum
    end

    # --- okuma ---

    def listele(kume = @kok) = girdiler(klasor_oku(kume)[1])

    # Her girdiyi yoluyla (ad dizisi) verir; klasör, içindekilerden önce gelir.
    def gez(kume = @kok, yol = [], gorulen = {}, &blok)
      raise Hata, "dosya sistemi bozuk: klasör döngüsü" if gorulen[kume]

      gorulen[kume] = true
      listele(kume).each do |g|
        unless Fat32.gecerli_ad?(g.ad) && !%w[. ..].include?(g.ad)
          raise Hata, "dosya sistemi bozuk: geçersiz ad #{g.ad.inspect}"
        end

        blok.call([*yol, g.ad], g)
        gez(g.kume, [*yol, g.ad], gorulen, &blok) if g.klasor?
      end
    end

    def bul(yol)
      yol.reduce(Girdi.new(klasor: true, kume: @kok)) do |ust, ad|
        return nil unless ust&.klasor?

        ara(listele(ust.kume), ad)
      end
    end

    def oku(girdi)
      return "".b if girdi.boyut.zero?

      veri = "".b
      bitisik(zincir(girdi.kume)).each do |ilk, adet|
        veri << @blok.oku(kume_konumu(ilk), adet * kume_boyu)
        break if veri.bytesize >= girdi.boyut
      end
      raise Hata, "dosya sistemi bozuk: #{girdi.ad} yarım" if veri.bytesize < girdi.boyut

      veri.byteslice(0, girdi.boyut)
    end

    # --- yazma ---

    # Yoldaki klasörleri (yoksa) açar, sonuncunun kümesini döndürür.
    def klasor_ac(yol, zaman = Time.now)
      yol.reduce(@kok) do |ust, ad|
        var = ara(listele(ust), ad)
        next var.kume if var&.klasor?
        raise Hata, "#{yol.join("/")}: aynı adda bir dosya var" if var

        yeni = ayir(1)[0]
        nokta = [[".          ", yeni], ["..         ", ust == @kok ? 0 : ust]].map do |ad11, k|
          kisa_girdi(ad11.b, 0x10, k, 0, zaman)
        end
        kume_yaz([yeni], nokta.join)
        fat_yaz # girdi, diskte boş görünen bir kümeyi göstermesin
        girdi_ekle(ust, ad, 0x10, yeni, 0, zaman)
        yeni
      end
    end

    # Dosyayı bütünüyle yazar; varsa içeriği değişir. Sıra önemli: önce yeni veri,
    # sonra klasör girdisi, en son eski kümeler; yarıda kalırsa eski dosya durur.
    def yaz(yol, veri, zaman = Time.now)
      *ust_yol, ad = yol
      raise Hata, "ad FAT32'ye uymuyor: #{ad}" unless Fat32.gecerli_ad?(ad)
      raise Hata, "#{ad}: FAT32'de dosya 4 GB'tan küçük olmalı" if veri.bytesize >= (1 << 32)

      ust = klasor_ac(ust_yol, zaman)
      eski = ara(listele(ust), ad)
      raise Hata, "#{yol.join("/")}: aynı adda bir klasör var" if eski&.klasor?

      kumeler = ayir(veri.bytesize.ceildiv(kume_boyu))
      kume_yaz(kumeler, veri)
      fat_yaz
      if eski
        girdi_guncelle(ust, eski, kumeler[0] || 0, veri.bytesize, zaman)
        birak(eski.kume)
      else
        girdi_ekle(ust, ad, 0x20, kumeler[0] || 0, veri.bytesize, zaman)
      end
      fat_yaz
    end

    # Bekleyen FAT sektörlerini ve boş yer sayacını yazar.
    def bitir
      fat_yaz
      return unless (1...@fat_bas).cover?(@bilgi_sektor)

      bilgi = @blok.oku(@konum + @bilgi_sektor * 512, 512)
      return unless bilgi.start_with?("RRaA".b)

      bilgi[488, 8] = [bos_bayt / kume_boyu, @aranan].pack("VV")
      @blok.yaz(@konum + @bilgi_sektor * 512, bilgi)
    end

    private

    def ara(liste, ad)
      liste.find { |g| g.ad == ad } || liste.find { |g| Fat32.katla(g.ad) == Fat32.katla(ad) }
    end

    def kume_konumu(kume) = @konum + (@veri_bas + (kume - 2) * @kume_sektor) * 512

    def zincir(ilk)
      zincir = []
      kume = ilk
      while kume.between?(2, @kume_sayisi + 1)
        zincir << kume
        raise Hata, "dosya sistemi bozuk: küme döngüsü" if zincir.size > @kume_sayisi

        kume = @fat[kume] & SON
      end
      zincir
    end

    # [5, 6, 7, 10] -> [[5, 3], [10, 1]]: bitişik kümeler tek istekte.
    def bitisik(kumeler) = kumeler.slice_when { |a, b| b != a + 1 }.map { |g| [g[0], g.size] }

    def fat_ayarla(kume, deger)
      @fat[kume] = (@fat[kume] & ~SON) | deger
      @kirli[kume / 128] = true
    end

    def ayir(adet)
      kumeler = []
      kume = @aranan
      while kumeler.size < adet
        raise Hata, "bellekteki veri bölümü dolu" if kume >= @kume_sayisi + 2

        kumeler << kume if @fat[kume].nobits?(SON)
        kume += 1
      end
      @aranan = kume if adet.positive?
      kumeler.each_with_index { |k, i| fat_ayarla(k, kumeler[i + 1] || SON) }
      kumeler
    end

    def birak(ilk)
      zincir(ilk).each { |k| fat_ayarla(k, 0) }
      @aranan = 2
    end

    def fat_yaz
      @kirli.keys.sort.each do |s|
        sektor = @fat[s * 128, 128].pack("V*")
        @kopya.times { |k| @blok.yaz(@konum + (@fat_bas + k * @fat_sektor + s) * 512, sektor) }
      end
      @kirli.clear
    end

    def kume_yaz(kumeler, veri)
      at = 0
      bitisik(kumeler).each do |ilk, adet|
        parca = veri.byteslice(at, adet * kume_boyu).b
        @blok.yaz(kume_konumu(ilk), parca.ljust(adet * kume_boyu, "\0".b))
        at += adet * kume_boyu
      end
    end

    # Klasörün kümeleri ve baytları. Bitiş işaretinden sonrası sıfırlanır.
    def klasor_oku(kume)
      kumeler = zincir(kume)
      raise Hata, "dosya sistemi bozuk: boş klasör zinciri" if kumeler.empty?

      baytlar = bitisik(kumeler).map { |ilk, n| @blok.oku(kume_konumu(ilk), n * kume_boyu) }.join.b
      baytlar.extend(Dilimli)
      [kumeler, baytlar]
    end

    # Klasör baytlarını 32'lik girdiler olarak dolaşmak için.
    module Dilimli
      def each_slice_32
        (0...(bytesize / 32)).each { |i| yield byteslice(i * 32, 32), i }
      end
    end

    def girdiler(baytlar)
      liste = []
      uzun = {}
      baytlar.each_slice_32 do |e, sira|
        ilk = e.getbyte(0)
        oznitelik = e.getbyte(11)
        break if ilk.zero?

        if ilk != 0xE5 && oznitelik & 0x3F == 0x0F
          uzun.clear if ilk.anybits?(0x40)
          uzun[ilk & 0x3F] = [e.getbyte(13), HARF_YERLERI.map { |y| e.byteslice(y, 2) }.join]
          next
        end
        parcalar = uzun
        uzun = {}
        next if ilk == 0xE5 || oznitelik.anybits?(0x08) || e.start_with?(". ".b, "..".b)

        kisa = e.byteslice(0, 11)
        yuksek, saat, tarih, dusuk, boyut = e.unpack("@20 v v v v V")
        liste << Girdi.new(ad: uzun_ad(parcalar, kisa) || kisa_ad(kisa, e.getbyte(12)),
                           klasor: oznitelik.anybits?(0x10), kume: (yuksek << 16) | dusuk,
                           boyut: boyut, zaman: fat_zamani(tarih, saat), sira: sira, kisa: kisa)
      end
      liste
    end

    def uzun_ad(parcalar, kisa)
      return nil if parcalar.empty?

      toplam = sagla(kisa)
      sirali = (1..parcalar.size).map { |i| parcalar[i] }
      return nil unless sirali.all? { |p| p && p[0] == toplam }

      ad = sirali.map { |p| p[1] }.join.force_encoding("UTF-16LE")
      ad.valid_encoding? ? ad.encode("UTF-8").split("\0", 2)[0] : nil
    end

    # Uzun adı olmayan girdi (mtools ya da DOS yazmış): kod sayfası 850.
    def kisa_ad(kisa, harf)
      ham = kisa.dup
      ham.setbyte(0, 0xE5) if ham.getbyte(0) == 0x05
      govde, uzanti = [ham.byteslice(0, 8), ham.byteslice(8, 3)].map do |p|
        p.force_encoding("CP850").encode("UTF-8").rstrip
      end
      govde = govde.downcase if harf.anybits?(0x08)
      uzanti = uzanti.downcase if harf.anybits?(0x10)
      uzanti.empty? ? govde : "#{govde}.#{uzanti}"
    end

    def fat_zamani(tarih, saat)
      Time.local(1980 + (tarih >> 9), (tarih >> 5) & 15, tarih & 31,
                 saat >> 11, (saat >> 5) & 63, (saat & 31) * 2)
    rescue ArgumentError
      Time.local(1980, 1, 1)
    end

    def zaman_alanlari(zaman)
      zaman = zaman.getlocal
      zaman = Time.local(1980, 1, 1) unless (1980..2107).cover?(zaman.year)
      [(zaman.hour << 11) | (zaman.min << 5) | (zaman.sec / 2),
       ((zaman.year - 1980) << 9) | (zaman.month << 5) | zaman.day]
    end

    def kisa_girdi(kisa, oznitelik, kume, boyut, zaman)
      saat, tarih = zaman_alanlari(zaman)
      [kisa, oznitelik, 0, 0, saat, tarih, tarih, kume >> 16, saat, tarih, kume & 0xFFFF, boyut]
        .pack("a11 C C C v v v v v v v V")
    end

    def sagla(kisa) = kisa.each_byte.reduce(0) { |t, b| (((t & 1) << 7) + (t >> 1) + b) & 0xFF }

    # Uzun adın yanındaki benzersiz 8.3 takma adı: "Ağaç listesi.txt" -> "A_A_LI~1TXT".
    def takma_ad(ad, liste)
      govde, nokta, uzanti = ad.sub(/\A[. ]+/, "").rpartition(".")
      govde, uzanti = uzanti, "" if nokta.empty?
      sade = ->(s) { s.delete(" .").upcase(:ascii).gsub(/[^A-Z0-9_\-]/, "_").b }
      govde = sade.call(govde)
      govde = "_".b if govde.empty?
      dolu = liste.to_h { |g| [g.kisa, true] }
      (1..).each do |n|
        kuyruk = "~#{n}"
        aday = (govde.byteslice(0, 8 - kuyruk.size) + kuyruk).ljust(8) + sade.call(uzanti).byteslice(0, 3).ljust(3)
        return aday.b unless dolu[aday.b]
      end
    end

    def uzun_girdiler(ad, kisa)
      harfler = ad.encode("UTF-16LE").unpack("v*")
      adet = harfler.size.ceildiv(13)
      if harfler.size % 13 != 0
        harfler << 0
        harfler.fill(0xFFFF, harfler.size...(adet * 13))
      end
      (1..adet).to_a.reverse.map do |sira|
        e = "\0".b * 32
        e.setbyte(0, sira == adet ? sira | 0x40 : sira)
        e.setbyte(11, 0x0F)
        e.setbyte(13, sagla(kisa))
        harfler[(sira - 1) * 13, 13].zip(HARF_YERLERI) { |h, y| e[y, 2] = [h].pack("v") }
        e
      end.join
    end

    def girdi_ekle(klasor, ad, oznitelik, kume, boyut, zaman)
      kumeler, baytlar = klasor_oku(klasor)
      kisa = takma_ad(ad, girdiler(baytlar))
      yeni = uzun_girdiler(ad, kisa) + kisa_girdi(kisa, oznitelik, kume, boyut, zaman)
      adet = yeni.bytesize / 32

      toplam = baytlar.bytesize / 32
      son = (0...toplam).find { |i| baytlar.getbyte(i * 32).zero? } || toplam
      baytlar[(son * 32)..] = "\0".b * (baytlar.bytesize - son * 32)
      # Art arda `adet` boş girdi: silinmişler ya da bitişten sonrası.
      seri = 0
      bitis = (0...toplam).find do |i|
        seri = [0, 0xE5].include?(baytlar.getbyte(i * 32)) ? seri + 1 : 0
        seri == adet
      end
      at = bitis ? bitis + 1 - adet : toplam - seri
      while (at + adet) * 32 > baytlar.bytesize
        raise Hata, "klasör çok kalabalık: #{ad}" if baytlar.bytesize >= 2 * MIB

        ek = ayir(1)[0]
        fat_ayarla(kumeler.last, ek)
        fat_yaz
        kumeler << ek
        baytlar << "\0".b * kume_boyu
      end
      baytlar[at * 32, yeni.bytesize] = yeni
      kume_yaz(kumeler, baytlar)
    end

    def girdi_guncelle(klasor, girdi, kume, boyut, zaman)
      kumeler, baytlar = klasor_oku(klasor)
      saat, tarih = zaman_alanlari(zaman)
      at = girdi.sira * 32
      baytlar[at + 20, 12] = [kume >> 16, saat, tarih, kume & 0xFFFF, boyut].pack("v v v v V")
      kume_yaz(kumeler, baytlar)
    end
  end
end
