// Terry A. Davis'in anısına: küçük bir tapınak ve sakin bir ezgi.
U0 Tapinak()
{
  I64 i;
  GrRect(0, 0, 304, 456, 1);
  for (i = 0; i < 40; i++)                 // yıldızlar
    GrPlot(Rand % 304, Rand % 150, 15);
  for (i = 0; i < 48; i++)                 // çatı
    GrLine(152 - i * 2, 140 + i, 152 + i * 2, 140 + i, 14);
  GrRect(52, 188, 200, 12, 7);
  for (i = 0; i < 5; i++)                  // sütunlar
    GrRect(64 + i * 40, 200, 16, 90, 15);
  GrRect(52, 290, 200, 10, 7);
  GrRect(40, 300, 224, 10, 8);
  GrPrint(96, 330, "Terry A. Davis", 14);
  GrPrint(108, 346, "1969 - 2018", 7);
  GrFlip;
}

Tapinak;
Tempo(80);
Play("4qEGhAqGEhDqEGh5C4qAGhEqDEhC");
while (Playing && !KeyScan)
  Sleep(20);
PlayStop;
GrPrint(60, 420, "Çıkmak için bir tuş", 15);
GrFlip;
KeyGet;
GrCls;
