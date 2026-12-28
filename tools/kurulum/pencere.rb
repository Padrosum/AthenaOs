# frozen_string_literal: true
# Kurulum aracının GTK penceresi. Diske giden her yol Kurulum.calistir'dan geçer.
require "cgi/escape"

module Kurulum
  class Pencere
    BICEM = <<~CSS
      @define-color accent_bg_color #8b1a2b;
      @define-color accent_fg_color #ffffff;
    CSS
    # komut => [iş sürerken, bitince]
    BASLIKLAR = {
      "guncelle" => ["Güncelleniyor", "Bellek güncellendi", "Yeni sistem yazıldı ve doğrulandı. Dosyalarına dokunulmadı."],
      "kur" => ["Kuruluyor", "KatharsisOS kuruldu", "Belleği güvenle kaldırıp bilgisayarı ondan açabilirsin. Secure Boot kapalı olmalı."],
      "yedekle" => ["Yedekleniyor", "Yedek alındı", nil],
      "geri-yukle" => ["Geri yükleniyor", "Dosyalar geri yüklendi", "Yazılanlar geri okunup doğrulandı."],
      "arac" => ["Araç güncelleniyor", "Araç güncellendi", "Yeni sürümü kullanmak için pencereyi kapatıp yeniden aç."],
      "denetle" => ["Denetleniyor", "Bellek sağlam", "Bölümler, dosya sistemi ve sistem dosyası denetlendi."]
    }.freeze

    attr_reader :pencere

    # `komut_uret` (ekranı alır, Komut döndürür) ve `yayinlar` sınamalar içindir.
    def initialize(uygulama, komut_uret: PencereKomut.method(:new), yayinlar: Yayinlar.new)
      @yayinlar = yayinlar
      @komut_uret = komut_uret
      @olaylar = Thread::Queue.new
      @aygitlar = Aygitlar.new(komut_uret.call(PencereEkrani.new(Thread::Queue.new)))
      @satirlar = []
      kur_pencere(uygulama)
      bellekleri_yenile
      surumlere_bak
      GLib::Timeout.add(50) { olaylari_isle }
      GLib::Timeout.add(2000) { bellekleri_yenile unless @calisiyor; true }
    end

    def ac = @pencere.present

    def basla(komut, *argv)
      return if @calisiyor

      @calisiyor = komut
      @son_hata = nil
      @son_satir = nil
      @gunluk.buffer.text = ""
      @ayrinti.expanded = false
      @durum.icon_name = nil
      @durum.title = BASLIKLAR[komut][0]
      @durum.description = "Hazırlanıyor"
      @cubuk.visible = true
      @geri.visible = false
      @yigin.visible_child_name = "is"
      ekran = PencereEkrani.new(@olaylar)
      Thread.new { @olaylar.push([:bitti, yurut(ekran, [komut, *argv])]) }
    end

    private

    # KatharsisOS'un ve aracın son sürümünü arkada sorar.
    def surumlere_bak
      Thread.new do
        @olaylar.push([:surumler, [@yayinlar.sistem, @yayinlar.yeni_arac]])
      rescue Hata => e
        @olaylar.push([:surumler, e.message])
      end
    end

    # AppImage olarak açıldıysa ve dosyası değiştirilebiliyorsa yolu.
    def appimage
      yol = ENV["APPIMAGE"]
      yol if yol && File.file?(yol) && File.writable?(File.dirname(yol))
    end

    def yurut(ekran, argv)
      if argv == ["arac"]
        Kurulum.araci_guncelle(ekran, @yayinlar, appimage)
        return 0
      end
      arac = @komut_uret.call(ekran)
      calistir = -> { Kurulum.calistir(argv, ekran: ekran, komut: arac) }
      arac.respond_to?(:parola_dinle) ? arac.parola_dinle(&calistir) : calistir.call
    rescue Hata, SystemCallError => e
      ekran.hata(e.message)
      1
    rescue StandardError => e
      ekran.hata("beklenmeyen hata: #{e.message} (#{e.backtrace&.first})")
      1
    end

    # --- görünüm ---

    def kur_pencere(uygulama)
      bicem = Gtk::CssProvider.new
      bicem.load_from_string(BICEM)
      Gtk::StyleContext.add_provider_for_display(Gdk::Display.default, bicem, Gtk::StyleProvider::PRIORITY_APPLICATION)

      @pencere = Adwaita::ApplicationWindow.new(uygulama)
      @pencere.title = "KatharsisOS USB"
      @pencere.set_default_size(600, 880)
      @pencere.signal_connect("close-request") { kapanmasin? }
      @yigin = Gtk::Stack.new
      @yigin.transition_type = :crossfade
      @yigin.add_named(ana_sayfa, "ana")
      @yigin.add_named(is_sayfasi, "is")
      cerceve = Adwaita::ToolbarView.new
      cerceve.add_top_bar(Adwaita::HeaderBar.new)
      @arac_haberi = Adwaita::Banner.new("")
      @arac_haberi.button_label = "Güncelle"
      @arac_haberi.signal_connect("button-clicked") { basla("arac") }
      cerceve.add_top_bar(@arac_haberi)
      cerceve.content = @yigin
      @pencere.content = cerceve
    end

    def ana_sayfa
      sayfa = Adwaita::PreferencesPage.new
      @bellek_grubu = grup("USB bellek", "Yalnız USB ya da çıkarılabilir diskler listelenir.")
      sayfa.add(@bellek_grubu)
      sayfa.add(kaynak_grubu)

      kurulu = grup("Kurulu bellek", "Dosyaların yerinde kalır.")
      @kurulu_isler = [
        is_satiri(kurulu, "Güncelle", "Sistemi yeniler", "Güncelle", "suggested-action") { basla("guncelle", "--aygit", yol, *efi) },
        is_satiri(kurulu, "Yedekle", "Bellekteki dosyaları bu bilgisayara kopyalar", "Klasör seç") { yedekle },
        is_satiri(kurulu, "Geri yükle", "Yedeği belleğe kopyalar; aynı adlı dosyaların üstüne yazar", "Klasör seç") { geri_yukle },
        is_satiri(kurulu, "Denetle", "Belleği ve sistemi okuyup denetler", "Denetle") { basla("denetle", yol) }
      ]
      sayfa.add(kurulu)

      yeni = grup("Baştan kur", "Seçili bellekteki her şey silinir.")
      @sifreli = Adwaita::SwitchRow.new
      @sifreli.title = "Dosyaları parolayla şifrele"
      @sifreli.subtitle = "Parola her açılışta sorulur. Unutulursa dosyalar geri gelmez."
      @sifreli.active = true
      yeni.add(@sifreli)
      @kur = is_satiri(yeni, "KatharsisOS kur", "Önce belleği gösterip onay ister", "Sil ve kur", "destructive-action") do
        basla("kur", "--aygit", yol, @sifreli.active? ? "--sifreli" : "--sifresiz", *efi)
      end
      sayfa.add(yeni)
      sayfa
    end

    def kaynak_grubu
      g = grup("Sistem dosyası", nil)
      @kaynak = Adwaita::ActionRow.new
      @kaynak.use_markup = false
      @varsayilan = dugme("GitHub'dan al") { kaynak_sec(:github) }
      @kaynak.add_suffix(@varsayilan)
      # Yalnız kaynak kodun yanındayken anlamlı; AppImage'da kod yoktur.
      @kaynak.add_suffix(dugme("Kodu derle") { kaynak_sec(:kod) }) if File.file?(File.join(KOK_DIZIN, "Cargo.toml"))
      @kaynak.add_suffix(dugme("Dosya seç") { dosya_sec })
      g.add(@kaynak)
      kaynak_sec(:github)
      g
    end

    def is_sayfasi
      kutu = Gtk::Box.new(:vertical, 12)
      kutu.margin_start = kutu.margin_end = kutu.margin_bottom = 18
      @durum = Adwaita::StatusPage.new
      @durum.vexpand = true
      ic = Gtk::Box.new(:vertical, 18)
      @cubuk = Gtk::ProgressBar.new
      @geri = dugme("Tamam", "suggested-action", "pill") { basa_don }
      @geri.halign = :center
      ic.append(@cubuk)
      ic.append(@geri)
      @durum.child = ic
      kutu.append(@durum)

      @gunluk = Gtk::TextView.new
      @gunluk.editable = false
      @gunluk.monospace = true
      @gunluk.wrap_mode = :word_char
      kaydir = Gtk::ScrolledWindow.new
      kaydir.child = @gunluk
      kaydir.min_content_height = 260
      @ayrinti = Gtk::Expander.new("Ayrıntılar")
      @ayrinti.child = kaydir
      kutu.append(@ayrinti)
      kutu
    end

    def grup(baslik, aciklama)
      Adwaita::PreferencesGroup.new.tap do |g|
        g.title = baslik
        g.description = aciklama if aciklama
      end
    end

    def dugme(yazi, *siniflar, &is)
      Gtk::Button.new(label: yazi).tap do |d|
        d.valign = :center
        siniflar.each { |s| d.add_css_class(s) }
        d.signal_connect("clicked") { is.call }
      end
    end

    def is_satiri(grup, baslik, aciklama, yazi, *siniflar, &is)
      satir = Adwaita::ActionRow.new
      satir.title = baslik
      satir.subtitle = aciklama
      satir.add_suffix(dugme(yazi, *siniflar, &is))
      grup.add(satir)
      satir
    end

    # --- bellek listesi ---

    def yol = @secili.yol

    def kurulu?(aygit) = aygit.altlar.any? { |b| b.veri["label"] == ESP_ETIKET }

    # Liste değişmediyse satırlara dokunmaz; değiştiyse seçim aynı bellekte kalır.
    def bellekleri_yenile
      bellekler = @aygitlar.uygunlar(en_az: EN_AZ_DISK)
      return if @son_liste == bellekler.map(&:veri)

      @son_liste = bellekler.map(&:veri)
      @satirlar.each { |s| @bellek_grubu.remove(s) }
      kimlik = @secili&.kimlik
      # Tek bellek varsa seçili gelir; birden çoksa kullanıcı seçer.
      @secili = bellekler.find { |a| a.kimlik == kimlik } || (bellekler[0] if bellekler.size == 1)
      @satirlar = bellekler.empty? ? [bos_satir("Bellek bulunamadı", "Bir USB bellek tak; kendiliğinden görünür.")] : bellek_satirlari(bellekler)
      @satirlar.each { |s| @bellek_grubu.add(s) }
      secim_degisti
    rescue Hata => e
      @satirlar.each { |s| @bellek_grubu.remove(s) }
      @satirlar = [bos_satir("Diskler okunamadı", e.message)]
      @bellek_grubu.add(@satirlar[0])
      @son_liste = @secili = nil
      secim_degisti
    end

    def bos_satir(baslik, aciklama)
      Adwaita::ActionRow.new.tap do |s|
        s.use_markup = false
        s.title = baslik
        s.subtitle = aciklama
      end
    end

    def bellek_satirlari(bellekler)
      ilk = nil
      bellekler.map do |a|
        ad = a.model.empty? ? "USB bellek" : a.model
        satir = bos_satir(ad, [a.yol, Kurulum.boyut(a.boyut), ("KatharsisOS kurulu" if kurulu?(a)),
                               ("harici disk olabilir" unless a.cikarilabilir?)].compact.join("  ·  "))
        isaret = Gtk::CheckButton.new
        isaret.valign = :center
        ilk ? isaret.group = ilk : ilk = isaret
        isaret.active = a.equal?(@secili)
        isaret.signal_connect("toggled") do |i|
          next unless i.active?

          @secili = a
          secim_degisti
        end
        satir.add_prefix(isaret)
        satir.activatable_widget = isaret
        satir
      end
    end

    def secim_degisti
      @kurulu_isler.each { |s| s.sensitive = !@secili.nil? && kurulu?(@secili) }
      @kur.sensitive = !@secili.nil?
    end

    # --- dosya ve klasör seçimi ---

    def efi
      case @secilen_kaynak
      when :github then ["--github"]
      when :kod then []
      else ["--efi", @secilen_kaynak]
      end
    end

    # :github, :kod ya da bir EFI dosyasının yolu.
    def kaynak_sec(kaynak)
      @secilen_kaynak = kaynak
      @varsayilan.visible = kaynak != :github
      @kaynak.title, @kaynak.subtitle =
        case kaynak
        when :github then @github_yazisi || ["Son sürüm", "GitHub'a bakılıyor"]
        when :kod then ["Bu klasördeki kod", "Yazmadan önce derlenir (Rust gerekir)"]
        else [File.basename(kaynak), kaynak]
        end
    end

    def surumler_geldi(sonuc)
      if sonuc.is_a?(String)
        @github_yazisi = ["Son sürüm öğrenilemedi", sonuc]
      else
        sistem, arac = sonuc
        @github_yazisi = sistem ? ["KatharsisOS #{sistem.surum}", "GitHub'daki son sürüm; kendiliğinden indirilir"] : ["Yayımlanmış sürüm yok", ""]
        if arac && appimage
          @arac_haberi.title = "Bu aracın #{arac.surum} sürümü çıktı"
          @arac_haberi.revealed = true
        end
      end
      kaynak_sec(:github) if @secilen_kaynak == :github
    end

    def dosya_sec
      sec("KatharsisOS EFI dosyasını seç", :open) { |y| kaynak_sec(y) }
    end

    def yedekle
      bellek = yol
      sec("Yedeğin konacağı klasörü seç", :select_folder) do |ust|
        basla("yedekle", bellek, File.join(ust, "KatharsisOS-yedek-#{Time.now.strftime("%Y-%m-%d-%H%M%S")}"))
      end
    end

    def geri_yukle
      bellek = yol
      sec("Yedek klasörünü seç", :select_folder) { |klasor| basla("geri-yukle", bellek, klasor) }
    end

    def sec(baslik, tur)
      secici = Gtk::FileDialog.new
      secici.title = baslik
      secici.public_send(tur, @pencere, nil) do |_, sonuc|
        dosya = begin
          secici.public_send("#{tur}_finish", sonuc)
        rescue StandardError
          nil # vazgeçildi; gem bunun için ortak bir hata sınıfı vermiyor
        end
        yield dosya.path if dosya&.path
      end
    end

    # --- iş sürerken ---

    def olaylari_isle
      @cubuk.pulse if @calisiyor
      until @olaylar.empty?
        olayi_isle(*@olaylar.pop)
      end
      true
    end

    # Görünümdeki bir hata süreci düşürmemeli: arkada belleğe yazılıyor olabilir.
    def olayi_isle(tur, deger)
      case tur
      when :satir then gunluge(deger)
      when :adim
        @durum.description = CGI.escapeHTML(deger)
        gunluge(deger)
      when :hata
        @son_hata = deger
        gunluge("HATA: #{deger}")
      when :soru then sor(deger)
      when :surumler then surumler_geldi(deger)
      when :bitti then bitti(deger)
      end
    rescue StandardError => e
      warn "pencere: #{e.full_message}"
      deger.cevapla(nil) if tur == :soru
    end

    def gunluge(satir)
      @son_satir = satir unless satir.strip.empty?
      tampon = @gunluk.buffer
      tampon.insert(tampon.end_iter, "#{satir}\n")
      @gunluk.scroll_to_mark(tampon.create_mark(nil, tampon.end_iter, false), 0.0, false, 0.0, 0.0)
    end

    def bitti(kod)
      _, baslik, aciklama = BASLIKLAR[@calisiyor]
      @arac_haberi.revealed = false if @calisiyor == "arac" && kod.zero?
      @calisiyor = nil
      @suruyor&.force_close
      @suruyor = nil
      @cubuk.visible = false
      @geri.visible = true
      if kod.zero?
        @durum.icon_name = "object-select-symbolic"
        @durum.title = baslik
        @durum.description = CGI.escapeHTML(aciklama || @son_satir.to_s)
      elsif @son_hata
        @durum.icon_name = "dialog-error-symbolic"
        @durum.title = "Olmadı"
        # Son satır belleğin ne durumda kaldığını söyler (Isler#durum).
        @durum.description = CGI.escapeHTML([@son_hata, @son_satir].uniq.join("\n\n"))
        @ayrinti.expanded = true
      else
        @durum.icon_name = nil
        @durum.title = "Vazgeçildi"
        @durum.description = CGI.escapeHTML(@son_satir.to_s)
      end
    end

    def basa_don
      @yigin.visible_child_name = "ana"
      @son_liste = nil
      bellekleri_yenile
    end

    def kapanmasin?
      return false unless @calisiyor

      @suruyor&.force_close
      @suruyor = Adwaita::AlertDialog.new("İş sürüyor", "Bitmeden pencere kapanmaz. Belleği de çıkarma.")
      @suruyor.add_response("tamam", "Tamam")
      @suruyor.present(@pencere)
      true
    end

    # --- sorular ---

    def sor(soru)
      case soru.tur
      when :sil then silme_onayi(soru)
      when :yaz
        kutu("Bu belleğe yazılsın mı?", soru.aygit.tanim, "Devam et", :suggested) { |oldu| soru.cevapla(oldu) }
      when :evet then kutu("Bellek bağlı", soru.metin, "Çıkar", :suggested) { |oldu| soru.cevapla(oldu) }
      else
        giris = soru.tur == :parola ? Adwaita::PasswordEntryRow.new : Adwaita::EntryRow.new
        giris.title = soru.tur == :parola ? "Parola" : "Cevap"
        kutu(giris.title, soru.metin, "Tamam", :suggested, giris) { |oldu| soru.cevapla(oldu ? giris.text : nil) }
      end
    end

    # Silmek için belleğin adı elle yazılır, uçbirimdeki gibi.
    def silme_onayi(soru)
      a = soru.aygit
      giris = Adwaita::EntryRow.new
      giris.title = "Onaylamak için #{a.ad} yaz"
      d = kutu("Bu bellekteki her şey silinecek", [a.tanim, *a.bolum_satirlari.map(&:strip)].join("\n"),
               "Sil ve kur", :destructive, giris) { |oldu| soru.cevapla(oldu && giris.text.strip == a.ad) }
      d.set_response_enabled("tamam", false)
      giris.signal_connect("changed") { d.set_response_enabled("tamam", giris.text.strip == a.ad) }
    end

    def kutu(baslik, metin, tamam, gorunum, giris = nil)
      d = Adwaita::AlertDialog.new(baslik, metin)
      d.add_response("vazgec", "Vazgeç")
      d.add_response("tamam", tamam)
      d.set_response_appearance("tamam", gorunum)
      d.close_response = "vazgec"
      d.default_response = "tamam"
      if giris
        liste = Gtk::ListBox.new
        liste.selection_mode = :none
        liste.add_css_class("boxed-list")
        liste.append(giris)
        d.extra_child = liste
        giris.activates_default = true
      end
      d.signal_connect("response") { |_, cevap| yield cevap == "tamam" }
      d.present(@pencere)
      giris&.grab_focus
      @acik_kutu = d
    end
  end
end
