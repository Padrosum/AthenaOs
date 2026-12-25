// Ders 7: çizim. Bir tuşa basınca biter.
while (KeyScan) {}                    // eski tuşları at

GrRect(0, 16, 304, 384, 11);          // gökyüzü
GrRect(0, 300, 304, 100, 2);          // çimen
GrRect(90, 220, 140, 100, 6);         // ev
GrLine(90, 220, 160, 150, 4);         // çatı
GrLine(160, 150, 230, 220, 4);
GrLine(90, 220, 230, 220, 4);
GrFill(160, 190, 4);                  // çatının içini boya
GrRect(145, 270, 30, 50, 0);          // kapı
GrCircle(270, 60, 24, 14);            // güneş
GrFill(270, 60, 14);
GrPrint(8, 384, "Bitirmek için bir tuşa bas", 15);

KeyGet;
GrCls;
