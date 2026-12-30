// Arınma: KatharsisOS'un ezgisi. Kabukta  muzik  yazınca kendi penceresinde açılır.
// Katharsis "arınma" demektir. Ezgi hicaz makamında ağır başlar, hızlanır, sonunda aynı ezgi re
// majörde ferahlar. Her satır dört vuruşluk bir ölçüdür; notaları değiştirip kendi ezgini yazabilirsin.

I64 ar_an[4];     // bölümlerin başladığı an, ms; sonuncusu ezginin sonu

U0 ArCal()
{
  // 1. Yük
  Tempo(84);
  Play("4hDqAG");
  Play("4q.F#eGhF#");
  Play("4qEbF#GA");
  Play("4q.F#eEbhD");
  Play("4hAqBbA");
  Play("4q.GeAhF#");
  Play("4qGF#EbF#");
  Play("4h.DqR");
  // 2. Direniş: akorların notaları tek tek
  Tempo(132);
  Play("3sDA4DFAFD3ADA4DF5D4AFD");
  Play("2sBb3FBb4DFD3BbF2Bb3FBb4DBbFD3Bb");
  Play("2sG3DGBb4D3BbGD2G3DGBb4GD3BbG");
  Play("2sA3EA4C#EC#3AE2A3EA4C#GEC#3A");
  Play("3sDA4DFAFD3ADA4DF5D4AFD");
  Play("2sBb3FBb4DFD3BbF2Bb3FBb4DBbFD3Bb");
  Play("3sEbBb4EbGBbGEb3BbEbBb4EbG5Eb4BbGEb");
  Play("3sAEA4C#EGA5C#eEqAeR");
  // 3. Arınma
  Tempo(108);
  Play("5q.De4AsF#A5DF#qA");
  Play("5q.GeF#s4GB5DGqB");
  Play("5q.F#eEs4F#A5DF#qA");
  Play("5hEs4AB5C#EqA");
  Play("5hDqAG");
  Play("5q.F#eGhF#");
  Play("5eEF#GAqB6C#");
  Play("6qD5sAF#D4AhD");
  Play("4sDF#A5DF#A6DF#hD");
  Tempo(150);
  ar_an[0] = Ticks;
  ar_an[1] = ar_an[0] + 32 * 60000 / 84;
  ar_an[2] = ar_an[1] + 32 * 60000 / 132;
  ar_an[3] = ar_an[2] + 36 * 60000 / 108;
}

// Zemin koyudan açığa döner; yağmur seyrelir, ortadaki halka büyür, sonunda ışık saçar.
U0 ArCiz()
{
  I64 i, x, y, w = WinW, h = WinH, an = Ticks - ar_an[0], son = ar_an[3] - ar_an[0];
  if (an > son) an = son;
  I64 koyu = 15 - 15 * an / son, yazi = 17, cizgi = 17;
  if (koyu < 8) {
    yazi = 16;
    cizgi = 18;
  }
  GrRect(0, 0, w, h, GrMix(18, koyu));
  I64 damla = 60 - 60 * an / (ar_an[2] - ar_an[0]);
  for (i = 0; i < damla; i++) {
    x = i * 7919 % w;
    y = (i * 104729 + Ticks * (6 + i % 5) / 40) % h;
    GrLine(x, y, x, y + 6 + i % 5, GrMix(cizgi, 9));
  }
  I64 ox = w / 2, oy = h * 2 / 5, r = 8 + (w / 5) * an / son;
  for (i = 0; i < 4; i++)
    GrCircle(ox, oy, r + i * i, cizgi);
  if (Ticks >= ar_an[2]) {
    F64 a;
    I64 boy = (w / 5) * (Ticks - ar_an[2]) / (ar_an[3] - ar_an[2]);
    if (boy > w / 5) boy = w / 5;
    for (i = 0; i < 24; i++) {
      a = i * 0.2617994 + Ticks % 62832 / 10000.0;
      GrLine(ox + ToI64(Cos(a) * (r + 16)), oy + ToI64(Sin(a) * (r + 16)),
             ox + ToI64(Cos(a) * (r + 16 + boy)), oy + ToI64(Sin(a) * (r + 16 + boy)), GrMix(cizgi, 12));
    }
  }
  U8 *ad = "Yük";
  if (Ticks >= ar_an[1]) ad = "Direniş";
  if (Ticks >= ar_an[2]) ad = "Arınma";
  GrPrint(16, h - 60, ad, yazi);
  GrPrint(16, h - 44, "KatharsisOS'un ezgisi", yazi);
  if (!CfgGet("ses"))
    GrPrint(16, h - 28, "Ses kapalı: Ayarlar > Ses", yazi);
  else
    GrPrint(16, h - 28, "Bir tuş: çık", yazi);
  GrFlip;
}

ArCal;
while (!KeyScan) {
  ArCiz;
  Sleep(33);
}
PlayStop;
GrCls;
