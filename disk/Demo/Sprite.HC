// Aynalanarak seken spritelar. Bir tuşa basınca biter.

U0 SatirKoy(U8 *dst, I64 w, I64 y, U8 *s)
{
  I64 x;
  for (x = 0; x < w; x++) {
    U8 c = s[x];
    if (c >= '0' && c <= '9')
      dst[y * w + x] = c - '0';
    else if (c >= 'A' && c <= 'F')
      dst[y * w + x] = 10 + c - 'A';
    else
      dst[y * w + x] = 255;
  }
}

// 16x12 balık (sağa ve yukarı bakan yüzgeçli)
U0 BalikYap(U8 *s, U8 ana, U8 karin, U8 yuzgec)
{
  I64 i;
  SatirKoy(s, 16,  0, "......333.......");
  SatirKoy(s, 16,  1, ".....33333......");
  SatirKoy(s, 16,  2, ".3...111111.....");
  SatirKoy(s, 16,  3, ".33.11111111....");
  SatirKoy(s, 16,  4, ".33311111F0111..");
  SatirKoy(s, 16,  5, "..3311111FF1111.");
  SatirKoy(s, 16,  6, "..33111111111111");
  SatirKoy(s, 16,  7, ".33322222222221.");
  SatirKoy(s, 16,  8, ".33.222222222...");
  SatirKoy(s, 16,  9, ".3...222222.....");
  SatirKoy(s, 16, 10, "......33........");
  SatirKoy(s, 16, 11, "................");
  for (i = 0; i < 16 * 12; i++) {
    if (s[i] == 1) s[i] = ana;
    else if (s[i] == 2) s[i] = karin;
    else if (s[i] == 3) s[i] = yuzgec;
  }
}

// 16x12 roket (sağa bakan, üstte kuyruk kanadı)
U0 RoketYap(U8 *s, U8 govde, U8 burun, U8 ates)
{
  I64 i;
  SatirKoy(s, 16,  0, "...222..........");
  SatirKoy(s, 16,  1, "....2222........");
  SatirKoy(s, 16,  2, ".....111111.....");
  SatirKoy(s, 16,  3, "...1111111112...");
  SatirKoy(s, 16,  4, ".331111BB11122..");
  SatirKoy(s, 16,  5, "3331111BB111222.");
  SatirKoy(s, 16,  6, "3331111111112222");
  SatirKoy(s, 16,  7, ".3311111111122..");
  SatirKoy(s, 16,  8, "...1111111112...");
  SatirKoy(s, 16,  9, "....222.........");
  SatirKoy(s, 16, 10, "...22...........");
  SatirKoy(s, 16, 11, "................");
  for (i = 0; i < 16 * 12; i++) {
    if (s[i] == 1) s[i] = govde;
    else if (s[i] == 2) s[i] = burun;
    else if (s[i] == 3) s[i] = ates;
  }
}

U0 SpriteGosterisi()
{
  U8 b1[192], b2[192], b3[192], r1[192], r2[192];
  I64 px[5], py[5], vx[5], vy[5];
  I64 i, fl;

  BalikYap(b1, 12, 14, 4);
  BalikYap(b2, 10, 11, 2);
  BalikYap(b3, 13, 15, 5);
  RoketYap(r1, 15, 12, 14);
  RoketYap(r2, 11, 14, 12);

  px[0] = 40;  py[0] = 60;  vx[0] =  4; vy[0] =  2;
  px[1] = 240; py[1] = 140; vx[1] = -3; vy[1] =  3;
  px[2] = 420; py[2] = 260; vx[2] =  5; vy[2] = -2;
  px[3] = 120; py[3] = 340; vx[3] = -6; vy[3] = -3;
  px[4] = 500; py[4] = 90;  vx[4] =  3; vy[4] =  4;

  U8 *baslik = "Sprite gösterisi - çıkmak için bir tuşa bas";

  WinArea(640, 480);
  while (!KeyScan) {
    GrRect(0, 16, 640, 464, 1);
    GrPrint(12, 24, baslik, 15);
    for (i = 0; i < 5; i++) {
      px[i] += vx[i];
      py[i] += vy[i];
      // Kenarlardan hafifçe taşarak kırpmayı da gösterir.
      if (px[i] < -6) { px[i] = -6; vx[i] = -vx[i]; }
      if (px[i] > 630) { px[i] = 630; vx[i] = -vx[i]; }
      if (py[i] < 40) { py[i] = 40; vy[i] = -vy[i]; }
      if (py[i] > 474) { py[i] = 474; vy[i] = -vy[i]; }
      fl = 0;
      if (vx[i] < 0) fl = fl + 1;
      if (vy[i] > 0) fl = fl + 2;
      if (i == 0) GrSprite(px[i], py[i], 16, 12, b1, fl);
      else if (i == 1) GrSprite(px[i], py[i], 16, 12, b2, fl);
      else if (i == 2) GrSprite(px[i], py[i], 16, 12, b3, fl);
      else if (i == 3) GrSprite(px[i], py[i], 16, 12, r1, fl);
      else GrSprite(px[i], py[i], 16, 12, r2, fl);
    }
    GrFlip;
    Sleep(16);
  }
  GrCls;
}

SpriteGosterisi;
