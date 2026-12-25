# Yukarı akıştan farklar

Kaynak: https://github.com/padrosum/holyp, v1.10.0 sonrası `main` (`dfa0da2`), GPL-3.0-or-later.
RustTemple için 2026-12-25'te değiştirildi. Yamalar elle değil `tools/holyp_yama.py` ile uygulanır;
yeni holyp sürümünü almak için aynı betik yeniden çalıştırılır.

- `std` yerine `hstd` crate'i (RAM disk, konsol, saat) kullanılıyor.
- `lib.rs` ve `include.rs` çekirdeğe göre yeniden yazıldı; `host.rs` eklendi (`NativeId::Host`).
- `Exit` çekirdeği kapatmaz, yalnız çalışan programı bitirir. `GetEnv` her zaman `NULL` döner.
- Sonsuz döngü Ctrl+Alt+C ile kesilir.
- `derinlik.rs` eklendi: 1 MB'lık görev yığınını taşıracak kadar iç içe kaynak ayrıştırılmadan geri
  çevrilir; `#exe` en çok 8 kat iç içe olabilir.
- `main`, `debug`, `dump`, `testrun` ve komut satırı bölümleri alınmadı.
