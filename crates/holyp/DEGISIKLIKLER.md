# Yukarı akıştan farklar

Kaynak: https://github.com/padrosum/holyp, v1.10.0 sonrası `main` (`2e55030`), GPL-3.0-or-later.
KatharsisOS (eski adları AthenaOs ve RustTemple) için 2026-12-25'te değiştirildi. Yamalar elle değil `tools/holyp_yama.py` ile uygulanır;
yeni holyp sürümünü almak için aynı betik yeniden çalıştırılır.

- `std` yerine `hstd` crate'i (RAM disk, konsol, saat) kullanılıyor.
- `lib.rs` ve `include.rs` çekirdeğe göre yeniden yazıldı; `host.rs` eklendi (`NativeId::Host`).
- `Exit` çekirdeği kapatmaz, yalnız çalışan programı bitirir. `GetEnv` her zaman `NULL` döner.
- Sonsuz döngü Ctrl+Alt+C ile kesilir.
- `derinlik.rs` eklendi: 1 MB'lık görev yığınını taşıracak kadar iç içe kaynak ayrıştırılmadan geri
  çevrilir; `#exe` en çok 8 kat iç içe olabilir. Sınır, görevde kalan yığına göre küçülür (Arkheos içinden derleme).
- Bellek sınırı: boyunu programın belirlediği ayırmalar (`MAlloc`, `MemSet`, diziler, çerçeveler, metinler,
  biçim genişliği, kaynak) önce `memory::room`a sorar. Yer yoksa `Bellek yetmiyor (OutMem)` hatası verilir;
  `catch` bunu `Fs->except_ch == 'OutMem'` olarak yakalar. Yakalanmazsa o satırın ayırdığı bloklar bırakılır.
  Bu yüzden `malloc`, `intern_str`, `alloc_bytes`, `write_str` ve `load_compiled` artık `Result` döndürür.
- Dizi boyu 32 bite kırpılmaz; 1 GB'ı aşan ya da eksi boylu dizi derleme hatasıdır.
- `try`dan `return` ya da `break` ile çıkmak geride yakalayıcı bırakmaz (yukarı akışta da var olan hata).
- `main`, `debug`, `dump`, `testrun` ve komut satırı bölümleri alınmadı.
