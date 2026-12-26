# AthenaOs sitesi

<https://padrosum.github.io/AthenaOs/> (Türkçe) ve <https://padrosum.github.io/AthenaOs/en/> (İngilizce).
Astro, React, [Base UI](https://base-ui.com) ve [Radix UI](https://www.radix-ui.com) ile yazıldı.

```bash
rustup target add wasm32-unknown-unknown
npm ci
npm run wasm     # HolyP'yi WebAssembly'ye derler ve sınar
npm run dev
```

- `src/metin.ts`: iki dilin bütün metinleri, indirme adresleri ve **sürüm numarası**. Yeni sürüm yayımlanınca `SURUM`'u
  ve dosya boylarını değiştir.
- `holyp-web/`: açılıştaki canlı HolyP. Derleyici `crates/holyp`'nin kendisidir; yalnız yazı, saat ve çizim katmanı burada.
- `src/img/`: 640x480 gerçek ekran görüntüleri.
- `araclar/yazi-tipi.py`: başlık yazı tipini `FontStd.HC`'den, favicon'u fare imlecinden üretir.

`main`'e gönderilen değişiklik `.github/workflows/site.yml` ile yayımlanır.

Tasarım kuralları: renkler sistemin bordo ve gece temalarından, başlıklar sistemin yazı tipinden (boylar 8'in katı).
Simge, gradyan, gölge ve uydurma sayı yok. Denetim: [Hallmark](https://github.com/Nutlope/hallmark) `sloplint` ve
[anti-slop](https://github.com/miqdadbadjuber/anti-slop).
