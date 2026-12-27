// Bir zil sesi hesaplar, /Home/Zil.wav olarak kaydeder ve çalar.
// WAV: 44 baytlık başlık, ardından her örnek için 16 bitlik bir sayı.
I64 zhiz = 22050, zsure = 2, zn = zhiz * zsure, zi;
U8 *zd = MAlloc(44 + zn * 2);

U0 ZYaz(I64 yer, I64 bayt, I64 deger)
{
  I64 i;
  for (i = 0; i < bayt; i++) zd[yer + i] = deger >> (i * 8) & 0xFF;
}

StrCpy(zd, "RIFF");       ZYaz(4, 4, 36 + zn * 2);
StrCpy(zd + 8, "WAVEfmt "); ZYaz(16, 4, 16);
ZYaz(20, 2, 1);           // sıkıştırılmamış
ZYaz(22, 2, 1);           // tek kanal
ZYaz(24, 4, zhiz);        // saniyedeki örnek
ZYaz(28, 4, zhiz * 2);
ZYaz(32, 2, 2);
ZYaz(34, 2, 16);          // örnek başına bit
StrCpy(zd + 36, "data");  ZYaz(40, 4, zn * 2);

// Üç titreşim üst üste; ses zamanla söner.
F64 zt, zs;
for (zi = 0; zi < zn; zi++) {
  zt = zi * 6.2831853 / zhiz;
  zs = Sin(zt * 880) + 0.5 * Sin(zt * 2429) + 0.25 * Sin(zt * 4752);
  zs = zs * 9000 * (zn - zi) / zn * (zn - zi) / zn;
  ZYaz(44 + zi * 2, 2, ToI64(zs));
}
FileWrite("/Home/Zil.wav", zd, 44 + zn * 2);
Free(zd);
Wav("/Home/Zil.wav");
