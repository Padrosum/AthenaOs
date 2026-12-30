// Açılışta çalışır; buradaki her şey kabukta hazır durur.
#include "/Lib/Ses.HC"

// ---- Ekran ve sistem

U0 Clear() { Cls; }

U0 Ver() { "KatharsisOS 1.2.0, HolyP 1.10 Veronica\n"; }

// Tema, çözünürlük, klavye ve ses; seçimler /Home'da saklanır.
U0 Ayarlar() { CfgOpen; }

U0 Uptime()
{
  I64 s = Ticks / 1000;
  "%d sa %d dk %d sn\n", s / 3600, s / 60 % 60, s % 60;
}

U0 Mem()
{
  "Bellek   %d KB dolu, %d KB toplam\n", MemUsed / 1024, MemTotal / 1024;
  "RAM disk %d bayt\n", DskUsed;
  "Ekran    %dx%d, %s\n", ScrW, ScrH, ScrOptName(-1);
}

// ---- Dosyalar

// Bu pencerenin klasörünü değiştirir. Kabukta kısaca:  cd Demo   cd ..   cd
U0 Cd(U8 *path = "/Home")
{
  if (!DirSet(path)) "Klasör yok: %s\n", path;
}

U0 Pwd() { "%s\n", DirGet; }

U0 NewDir(U8 *path)
{
  if (MkDir(path)) "Klasör açılamadı: %s\n", path;
}

U0 Ls(U8 *path = ".")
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

U0 Tree(U8 *path = ".")
{
  U8 *s = Dir(path, TRUE);
  if (!s)
    "Klasör yok: %s\n", path;
  else
    "%s\n", s;
}

U0 Find(U8 *pat)
{
  I64 i;
  Bool yildiz = FALSE;
  for (i = 0; pat[i]; i++)
    if (pat[i] == '*' || pat[i] == '?') yildiz = TRUE;
  U8 *s;
  if (yildiz)
    s = Dir(StrPrint("/%s", pat), TRUE);
  else
    s = Dir(StrPrint("/*%s*", pat), TRUE);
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

// Yazıyı HolyP kaynağında tırnak içine konacak hale getirir; Free ile geri verilir.
U8 *SrcEsc(U8 *s)
{
  if (!s) s = "";
  I64 i, k = 0;
  U8 *y = MAlloc(StrLen(s) * 2 + 1);
  for (i = 0; s[i]; i++) {
    U8 c = s[i];
    if (c == '"' || c == '\\') y[k++] = '\\';
    else if (c == '$') y[k++] = '$';
    y[k++] = c < 32 ? ' ' : c;
  }
  y[k] = 0;
  return y;
}

// Kaynağı kendi penceresinde çalıştırır; %s yerine kaçışlı `arg` girer, program bitince kapanır.
U0 _Ac(U8 *kalip, U8 *arg, U8 *ad)
{
  U8 *k = SrcEsc(arg);
  U8 *src = StrPrint(kalip, k);
  WinOpen(src, ad);
  Free(src);
  Free(k);
}

// İnternet tarayıcısı; adres verilmezse başlangıç sayfası açılır.
U0 Web(U8 *url = "") { _Ac("U8 *TrIlkUrl = \"%s\";\n#include \"/Demo/Tarayici.HC\"\nWinClose;", url, "Tarayıcı"); }

// Dosyayı ya da klasörü aynı ağdaki telefona açar; adsız çağrı yalnız dosya almak içindir.
U0 Paylas(U8 *yol = "") { _Ac("U8 *PaYol = \"%s\";\n#include \"/Paylas.HC\"\nWinClose;", yol, "Paylaşım"); }

// KeePass kasası (.kdbx); yol verilmezse /Home/Kasa.kdbx. Pencere çekirdektedir: kernel/src/kasa.rs
U0 Kasa(U8 *yol = "") { VaultOpen(yol); }

// Kur'an ve meali; yer: "yasin", "2:255" ya da mealde aranacak söz.
U0 Quran(U8 *yer = "") { _Ac("U8 *KuIlk = \"%s\";\n#include \"/Kuran.HC\"\nWinClose;", yer, "Kur'an-ı Kerim"); }

// vim benzeri editör.
U0 Pvim(U8 *file = "") { _Ac("#include \"/Pvim.HC\"\nPvBaslat(\"%s\", 1);\nWinClose;", file, "pvim"); }

// Çizim aracı. profil TRUE ise kare tuvalde profil resmi çizilir.
U0 Ressam(Bool profil = FALSE)
{
  _Ac("#include \"/Ressam.HC\"\nReBaslat(%s);\nWinClose;", profil ? "TRUE" : "FALSE", "Ressam");
}

// KatharsisOS'un ezgisi, kendi penceresinde. Notaları /Demo/Arinma.HC içinde.
U0 Arinma() { WinOpen("#include \"/Demo/Arinma.HC\"\nWinClose;", "Arınma"); }

// Not defteri; tek penceresi vardır, açıksa öne gelir.
U0 Not() { NotOpen; }

// WAV dosyasını arkada çalar; adsız çağrı çalan bütün WAV'ları susturur.
U0 Wav(U8 *file = "")
{
  if (!*file)
    WavStop(-1);
  else if (WavPlay(file) < 0)
    "Ses kartı bulunamadı; WAV yalnız ses kartından çalınır.\n";
}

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

// ---- Kullanıcı: adı /Home/Kullanici.txt, resmi /Home/Profil.BMP dosyasındadır

// Kullanıcının adı, yoksa ""; Free ile geri verilir.
U8 *KulAd()
{
  U8 *s = FileRead("/Home/Kullanici.txt");
  if (!s) return StrPrint("");
  I64 i = 0;
  while (s[i] >= 32 && i < 96) i++;
  s[i] = 0;
  return s;
}

// Adı saklar: en çok 24 harf; baştaki ve sondaki boşluk, denetim harfleri ve $ atılır.
Bool KulAdYaz(U8 *ad)
{
  I64 i, n = 0, harf = 0;
  U8 *s = MAlloc(StrLen(ad) + 1);
  for (i = 0; ad[i] && harf <= 24; i++)
    if (ad[i] >= 32 && ad[i] != 127 && ad[i] != '$' && (ad[i] != ' ' || n)) {
      if ((ad[i] & 0xC0) != 0x80) harf++;
      if (harf <= 24) s[n++] = ad[i];
    }
  while (n && s[n - 1] == ' ') n--;
  Bool oldu = FileWrite("/Home/Kullanici.txt", s, n) == n;
  Free(s);
  return oldu;
}

// Profil resmi: 64x64 nokta, her bayt 0-15 renk (GrSprite'a verilir). Resim yoksa NULL.
U8 *KulResim()
{
  I64 x, y, yer = 118;
  U8 *yol = "/Home/Profil.BMP";
  if (FileSize(yol) != 2166) return NULL;
  U8 *b = FileRead(yol);
  if (!b) return NULL;
  if (b[0] != 'B' || b[1] != 'M' || b[10] != 118 || b[18] != 64 || b[22] != 64 || b[28] != 4) {
    Free(b);
    return NULL;
  }
  U8 *p = MAlloc(4096);
  for (y = 63; y >= 0; y--)
    for (x = 0; x < 64; x += 2) {
      p[y * 64 + x] = b[yer] >> 4;
      p[y * 64 + x + 1] = b[yer++] & 15;
    }
  Free(b);
  return p;
}

// İlk pencere açılınca bir kez çalışır: kalıcı disk varsa ve ad hiç sorulmadıysa sorar, sonra selam verir.
U0 KulKarsila()
{
  U8 *s;
  if (CfgGet("acilis")) {  // Ayarlar > Ses: ezginin son sesleri
    Tempo(108);
    Play("4sDF#A5DF#A6qD");
    Tempo(150);
  }
  if (HomeDsk && !FileExists("/Home/Kullanici.txt")) {
    "$FG,18$Sana nasıl sesleneyim?$FG$ Adını yazıp Enter'a bas (boş bırakabilirsin): ";
    s = GetS;
    if (!s) return;
    KulAdYaz(s);
    "Adını ve profil resmini Ayarlar > Kullanıcı'dan değiştirebilirsin.\n";
  }
  s = KulAd;
  if (*s) "Hoş geldin, %s.\n\n", s;
  Free(s);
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

// Durumu ve bulunan ağları yazar; radyo kapalıysa açar ve aramayı bekler. Ctrl+Alt+C keser.
U0 Wifi()
{
  I64 son = Ticks + 30000;
  if ((!WifiState || WifiState == 2) && !WifiScan) {
    "%s\n", WifiMsg;
    return;
  }
  while ((WifiState == 1 || WifiState == 3 || WifiState == 2 && !WifiCnt) && Ticks < son) Sleep(50);
  WifiRep;
  "Bağlanmak: Ayarlar > Wi-Fi  ya da  WifiConn(\"ad\", \"parola\");\n";
}

U0 HelpText()
{
  "$FG,18$Kısa komutlar$FG$  tırnaksız ve noktalı virgülsüz yazılır\n";
  "  cd klasör    klasöre gir        cd ..  üst klasör     cd  /Home'a git\n";
  "  ls [klasör]  listele            pwd    neredeyim      mkdir ad  klasör aç\n";
  "  cat dosya    içeriğini göster   rm dosya  sil\n";
  "  ed dosya     editör             pvim dosya  vim benzeri editör\n";
  "  web adres    internet tarayıcısı      pkg    paket kur, güncelle, sil\n";
  "  not          not defteri (Ctrl+Alt+N)      ressam   resim çiz\n";
  "  arkheos [betik]  Türkçe betik dili      Ad.motorice   betiği çalıştır\n";
  "  wav dosya    WAV çal            wav    sustur         muzik  sistemin ezgisi\n";
  "  paylas dosya telefona gönder, telefondan al (aynı ağda)\n";
  "  kasa         parola kasası (KeePass, .kdbx)\n";
  "  kuran        Kur'an ve meali      kuran yasin   kuran 2:255   kuran sabır\n";
  "  gorev  yapılacaklar   yedek  /Home yedeği    giris  beş dakikalık rehber\n";
  "  help  ayarlar  wifi  rapor (donanım raporu)  clear  exit  shutdown\n\n";
  "$FG,18$HolyP$FG$  yazdığın öteki her satır derlenip çalışır\n";
  "  \"Merhaba %%d\\n\", 6*7;       #include \"Yilan.HC\"\n\n";
  "$FG,19$Dosya$FG$    Tree;  Find(\"*.HC\");  Write(d,yazı);  Append(d,yazı);  Cp(d,d2);\n";
  "         Mv(d,d2);  Hex(d);  DskInfo;  Sync;  RedSea;  FileReset(d);\n";
  "$FG,19$Sistem$FG$   Ver;  Date;  Uptime;  Mem;  History;  Color(15,1);  Reboot;\n";
  "$FG,19$Pencere$FG$  Spawn(komut);  WinTitle(ad);  WinMax(1);  TaskRep;  Kill(no);\n";
  "$FG,19$Müzik$FG$    Play(\"4qCDEFGAB5C\");  Tempo(150);  PlayWait;  PlayStop;  Mute(1);\n";
  "$FG,19$Efekt$FG$    Beep;  Coin;  Jump;  Laser;  Boom;  Error;  Sweep(hz1,hz2,ms);  Snd(hz);  WavPlay(d);\n";
  "$FG,19$Çizim$FG$    GrPlot GrLine GrRect GrCircle GrPrint GrSprite GrFill GrScroll\n";
  "         GrPeek GrCls GrFlip\n";
  "$FG,19$Girdi$FG$    KeyGet KeyScan KeyDown KeyEvent MsX MsY MsBtn MsWheel\n";
  "$FG,19$Ağ$FG$       Web(adres);  Wget(adres,dosya);  NetRep;  WifiConn(ad,parola);\n\n";
  "$FG,18$Tuşlar$FG$   Ctrl+Alt+T yeni pencere   Ctrl+Alt+X kapat   Ctrl+Alt+F tam pencere\n";
  "         Alt+Tab sonraki pencere   Ctrl+Alt+C programı kes   Ctrl+Alt+K kısayollar\n";
  "         Print Screen (ya da Ctrl+Alt+S) ekran görüntüsü, /Home/ScreenShot\n\n";
  "Ayrıntı ve dersler: $FG,18$help$FG$ yaz ya da üstteki Yardım düğmesine tıkla.\n";
}

U0 Help()
{
  if (FileExists("/Doc/Baslangic.DD"))
    DocOpen("/Doc/Baslangic.DD");
  else
    HelpText;
}

"$FG,18$KatharsisOS 1.2.0$FG$\n";
"TempleOs-Like İşletim Sistemi\n\n";
