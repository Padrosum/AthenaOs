// Ders 6: diziler ve yazılar
U8 *meyve[3];
meyve[0] = "elma";
meyve[1] = "armut";
meyve[2] = "kiraz";

I64 fiyat[3];
fiyat[0] = 5;
fiyat[1] = 8;
fiyat[2] = 12;

I64 i, toplam = 0;
for (i = 0; i < 3; i++) {
  U8 *ad = meyve[i];                  // yazıyı önce bir değişkene al
  "%s: %d lira\n", ad, fiyat[i];
  toplam += fiyat[i];
}
"Toplam: %d lira\n", toplam;
