// Açılışta çalışır; buradaki her şey kabukta hazır durur.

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

U0 Beep()
{
  Snd(880);
  Sleep(120);
  Snd(0);
}

U0 Help()
{
  "$FG,4$Kabuk HolyC'dir; yazdığın her satır derlenip çalışır.$FG$\n\n";
  "  \"Merhaba %%d\\n\", 6*7;          yazdırır\n";
  "  #include \"Cizgi.HC\"          /Demo'dan program çalıştırır\n";
  "  Ls; Ls(\"/Demo\");             klasör listeler\n";
  "  Type(\"/Demo/Fib.HC\");        dosyayı gösterir\n";
  "  Cls;  Beep;                  ekranı siler, öter\n";
  "  KbdUS(1);                    ABD klavyesi, KbdUS(0) Türkçe Q\n";
  "  Reboot;  ShutDown;           yeniden başlatır, kapatır\n\n";
  "Çizim: GrPlot GrLine GrRect GrCircle GrPrint GrCls GrFlip\n";
  "Girdi: KeyGet KeyScan KeyDown MsX MsY MsBtn    Ses: Snd\n\n";
  "Ctrl+Alt+C programı keser, PgUp/PgDn geçmişi kaydırır.\n";
}

"$FG,4$RustTemple 0.1$FG$  Rust çekirdeği, HolyP 1.10 (Veronica)\n";
"Terry A. Davis'in TempleOS'una saygıyla. Yardım için $FG,5$Help;$FG$ yaz.\n\n";
