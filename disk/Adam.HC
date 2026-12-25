// Açılışta çalışır; buradaki her şey kabukta hazır durur.
#include "/Lib/Ses.HC"

// ---- Ekran ve sistem

U0 Clear() { Cls; }

U0 Ver() { "RustTemple 0.4.0, HolyP 1.10 Veronica\n"; }

U0 Uptime()
{
  I64 s = Ticks / 1000;
  "%d sa %d dk %d sn\n", s / 3600, s / 60 % 60, s % 60;
}

U0 Mem()
{
  "Bellek   %d KB dolu, %d KB toplam\n", MemUsed / 1024, MemTotal / 1024;
  "RAM disk %d bayt\n", DskUsed;
}

// ---- Dosyalar

U0 Ls(U8 *path = "/")
{
  U8 *s = Dir(path);
  if (!s)
    "Klasör yok: %s\n", path;
  else
    "%s\n", s;
}

U0 Type(U8 *file)
{
  U8 *s = FileRead(file);
  if (!s)
    "Dosya yok: %s\n", file;
  else
    "%s\n", s;
}

U0 Tree(U8 *path = "/")
{
  U8 *s = Dir(path, TRUE);
  if (!s)
    "Klasör yok: %s\n", path;
  else
    "%s\n", s;
}

U0 Find(U8 *pat)
{
  U8 *s = Dir(StrPrint("/%s", pat), TRUE);
  if (!s || !*s)
    "Bulunamadı: %s\n", pat;
  else
    "%s\n", s;
}

U0 Rm(U8 *file)
{
  if (Del(file))
    "Silinemedi: %s\n", file;
}

U0 Cp(U8 *src, U8 *dst)
{
  if (Copy(src, dst) < 0)
    "Kopyalanamadı: %s\n", src;
}

U0 Mv(U8 *src, U8 *dst)
{
  if (Move(src, dst))
    "Taşınamadı: %s\n", src;
}

U0 Write(U8 *file, U8 *text)
{
  if (FileWrite(file, text, StrLen(text)) < 0)
    "Yazılamadı: %s\n", file;
}

U0 Append(U8 *file, U8 *text)
{
  U8 *old = FileRead(file);
  if (old)
    Write(file, StrPrint("%s%s", old, text));
  else
    Write(file, text);
}

// ---- Pencereler

// Yeni uçbirim açar, src varsa ilk komut olarak çalıştırır; pencere numarasını döndürür.
I64 Spawn(U8 *src = "", U8 *title = "") { return WinOpen(src, title); }

// Kendi penceresinde açılır; adsız çağrı /Home/Adsiz.HC dosyasını açar.
U0 Ed(U8 *file = "") { EdOpen(file); }

// TempleOS diskindeki dosyaları kopyalar; diske yazmaz.
U0 RedSea(U8 *dir = "/TempleOS") { "%d dosya %s klasörüne kopyalandı.\n", RsCopy(dir), dir; }

U0 Hex(U8 *file)
{
  I64 i, n = FileSize(file);
  U8 *s = FileRead(file);
  if (!s) {
    "Dosya yok: %s\n", file;
    return;
  }
  if (n > 256) n = 256;
  for (i = 0; i < n; i++) {
    if (i % 16 == 0) "%04X ", i;
    " %02X", s[i];
    if (i % 16 == 15 || i == n - 1) "\n";
  }
}

// ---- Ağ

U0 NetRep()
{
  U8 *s = NetInfo;
  "%s", s;
  Free(s);
}

// Adresi dosyaya indirir. Ctrl+Alt+C keser.
U0 Wget(U8 *url, U8 *file)
{
  U8 *s;
  I64 n, h = HttpOpen(url, "", ""), t = Ticks, son = 0;
  if (h < 0) {
    "En çok 8 istek açık olabilir; birinin bitmesini bekle.\n";
    return;
  }
  while (!HttpState(h)) {
    Sleep(20);
    if (Ticks - son >= 250) {
      son = Ticks;
      "\r%d KB ", HttpGot(h) / 1024;
    }
  }
  n = HttpLen(h);
  t = Ticks - t;
  if (HttpState(h) < 0) {
    s = HttpErr(h);
    "\rİndirilemedi: %s\n", s;
  } else if (HttpStatus(h) != 200) {
    s = HttpUrl(h);
    "\rSunucu %d yanıtını verdi: %s\n", HttpStatus(h), s;
  } else {
    s = HttpBody(h);
    if (FileWrite(file, s, n) < 0)
      "\rYazılamadı: %s\n", file;
    else
      "\r%s: %d bayt, %d ms\n", file, n, t;
  }
  Free(s);
  HttpClose(h);
}

U0 HelpText()
{
  "$FG,4$Kabuğun dili HolyP'dir; yazdığın her satır derlenip çalışır.$FG$\n";
  "Dene: \"Merhaba %%d\\n\", 6*7;    #include \"Sprite.HC\"    #include \"Muzik.HC\"\n\n";
  "$FG,5$Ekran$FG$    Clear;  Color(15,1);  History;\n";
  "$FG,5$Sistem$FG$   Ver;  Date;  Uptime;  Mem;  KbdUS(1);  Reboot;  ShutDown;\n";
  "$FG,5$Dosya$FG$    Ls(\"/Demo\");  Tree;  Find(\"*.HC\");  Type(d);  Hex(d);\n";
  "         Write(d,yazı);  Append(d,yazı);  Cp(d,d2);  Mv(d,d2);  Rm(d);\n";
  "         Ed(d);  editör, F5 çalıştırır\n";
  "$FG,5$Disk$FG$     DskInfo;  Sync;  RedSea;  TempleOS diskini okur\n";
  "$FG,5$Müzik$FG$    Play(\"4qCDEFGAB5C\");  Tempo(150);  PlayWait;  PlayStop;  Mute(1);\n";
  "$FG,5$Efekt$FG$    Beep;  Coin;  Jump;  Laser;  Boom;  Error;\n";
  "         Sweep(hz1,hz2,ms);  Snd(hz);\n";
  "$FG,5$Çizim$FG$    GrPlot GrLine GrRect GrCircle GrPrint GrSprite GrFill GrScroll\n";
  "         GrPeek GrCls GrFlip\n";
  "$FG,5$Girdi$FG$    KeyGet KeyScan KeyDown KeyEvent MsX MsY MsBtn\n";
  "$FG,5$Pencere$FG$  Spawn(komut);  WinTitle(ad);  WinMax(1);  WinW  WinH  TaskRep;  Kill(no);\n";
  "         Ctrl+Alt ile T yeni, X kapat, F tam pencere, C programı kes; Alt+Tab sonraki\n";
  "$FG,5$Ağ$FG$       NetRep;  Wget(adres,dosya);\n";
  "$FG,5$Oyun$FG$     #include \"Yilan.HC\"\n\n";
  "RUSTTEMPLE etiketli disk ya da USB bellek varsa /Home kalıcıdır; ötekiler RAM'de,\n";
  "kapanınca sıfırlanır. Ctrl+Alt+C programı ve müziğini keser, PgUp/PgDn ekranı\n";
  "kaydırır.\n";
}

U0 Help()
{
  if (FileExists("/Doc/Baslangic.DD"))
    DocOpen("/Doc/Baslangic.DD");
  else
    HelpText;
}

"$FG,4$RustTemple 0.4.0$FG$  Rust çekirdeği, HolyP 1.10 (Veronica)\n";
"Terry A. Davis'in TempleOS'una saygıyla. Yardım için $FG,5$Help;$FG$ yaz.\n\n";
