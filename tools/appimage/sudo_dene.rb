# frozen_string_literal: true
# AppImage'ın içinden gerçek sudo ile dener (arac.yml). PAROLA: bu kullanıcının parolası.
require "#{ENV.fetch("A")}/usr/arac/tools/kurulum"
require "#{ENV.fetch("A")}/usr/arac/tools/kurulum/kopru"

olaylar = Thread::Queue.new
cevaplar = ["yanlış parola", ENV.fetch("PAROLA")]
sorulan = 0
Thread.new do
  while (tur, deger = olaylar.pop)
    p [tur, deger] unless tur == :soru
    next unless tur == :soru

    sorulan += 1
    deger.cevapla(cevaplar.shift)
  end
end
komut = Kurulum::PencereKomut.new(Kurulum::PencereEkrani.new(olaylar))
komut.parola_dinle do
  abort "root olunamadı" unless komut.calistir("id", "-u", kok: true).strip == "0"
  blok = Kurulum::AygitBlok.new(komut, ENV.fetch("AYGIT"), 8 << 20)
  veri = Random.bytes(3 << 20)
  blok.yaz(1 << 20, veri)
  blok.bosalt
  abort "okunan, yazılan değil" unless blok.oku(1 << 20, veri.bytesize) == veri
end
abort "parola #{sorulan} kez soruldu, 2 bekleniyordu" unless sorulan == 2
puts "sudo: parola bir kez yanlış, bir kez doğru girildi; aygıta yazılıp geri okundu"
