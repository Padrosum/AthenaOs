// Donanım raporu. Kabukta:  rapor   (bu dosya o zaman yüklenir)
// Ekrana ve /Home/Rapor.txt dosyasına yazar. Parola, Wi-Fi adı, MAC ve IP adresi, seri numarası girmez.

U8 *RpDosya = "/Home/Rapor.txt";
U8 *RpMetin = NULL;  // dosyaya gidecek yazı

// Satırı hem ekrana hem rapora ekler.
U0 RpYaz(U8 *s)
{
  "%s", s;
  U8 *eski = RpMetin;
  RpMetin = StrPrint("%s%s", eski, s);
  Free(eski);
}

// Yazıyı boşlukla `en` harfe tamamlar. Türkçe harfler iki bayttır, bir sayılır.
U8 *RpDoldur(U8 *s, I64 en)
{
  I64 i, n = StrLen(s), harf = 0;
  for (i = 0; i < n; i++)
    if ((s[i] & 0xC0) != 0x80) harf++;
  I64 ek = harf < en ? en - harf : 0;
  U8 *y = MAlloc(n + ek + 1);
  for (i = 0; i < n; i++) y[i] = s[i];
  for (i = 0; i < ek; i++) y[n + i] = ' ';
  y[n + ek] = 0;
  return y;
}

U0 RpSatir(U8 *ad, U8 *deger)
{
  if (!*deger) deger = "bilinmiyor";
  RpYaz(StrPrint("%s%s\n", RpDoldur(ad, 14), deger));
}

// Boş olmayan iki yazıyı araya boşluk koyup birleştirir.
U8 *RpEkle(U8 *a, U8 *b)
{
  if (!*a) return b;
  if (!*b) return a;
  return StrPrint("%s %s", a, b);
}

// PCI ve USB'de sık görülen üreticiler; tanınmayanın yalnız numarası yazılır.
U8 *RpUretici(I64 no)
{
  switch (no) {
    case 0x8086: return "Intel";
    case 0x1022: return "AMD";
    case 0x1002: return "AMD";
    case 0x10DE: return "NVIDIA";
    case 0x10EC: return "Realtek";
    case 0x0BDA: return "Realtek";
    case 0x14C3: return "MediaTek";
    case 0x0E8D: return "MediaTek";
    case 0x168C: return "Qualcomm";
    case 0x17CB: return "Qualcomm";
    case 0x14E4: return "Broadcom";
    case 0x1969: return "Atheros";
    case 0x144D: return "Samsung";
    case 0x15B7: return "SanDisk";
    case 0x1344: return "Micron";
    case 0xC0A9: return "Crucial";
    case 0x1C5C: return "SK hynix";
    case 0x1E0F: return "Kioxia";
    case 0x2646: return "Kingston";
    case 0x1987: return "Phison";
    case 0x046D: return "Logitech";
    case 0x17EF: return "Lenovo";
    case 0x0781: return "SanDisk";
    case 0x0951: return "Kingston";
    case 0x1AF4: return "virtio";
    case 0x1B36: return "QEMU";
    case 0x1234: return "QEMU";
    case 0x0627: return "QEMU";
    case 0x15AD: return "VMware";
  }
  return "";
}

// PCI sınıfının adı; raporda ayrı satırı olmayan aygıtta "".
U8 *RpSinif(I64 s)
{
  switch (s >> 8) {
    case 0x0100: return "Disk";
    case 0x0101: return "IDE disk";
    case 0x0104: return "RAID disk";
    case 0x0106: return "SATA disk";
    case 0x0107: return "SAS disk";
    case 0x0108: return "NVMe disk";
    case 0x0200: return "Kablolu ağ";
    case 0x0280: return "Kablosuz ağ";
    case 0x0401: return "Ses";
    case 0x0403: return "Ses";
    case 0x0805: return "Kart okuyucu";
    case 0x0C03: return "USB";
    case 0x0D11: return "Bluetooth";
  }
  if (s >> 16 == 1) return "Disk";
  if (s >> 16 == 2) return "Ağ";
  if (s >> 16 == 3) return "Ekran kartı";
  return "";
}

U8 *RpDurum(I64 i)
{
  // Görüntüyü ürün yazılımının açtığı ekran verir; ekran kartına sürücü gerekmez.
  if (PciGet(i, 2) >> 16 == 3) return "UEFI ekranı kullanılıyor";
  switch (PciGet(i, 3)) {
    case 1: return "çalışıyor";
    case 2: return "BAŞLATILAMADI";
    case 3: return "sürücü var, kullanılmıyor";
  }
  return "SÜRÜCÜ YOK";
}

U0 RpPci()
{
  I64 i, n = PciCnt, oteki = 0;
  U8 *ad;
  RpYaz("\nAygıtlar\n");
  for (i = 0; i < n; i++) {
    ad = RpSinif(PciGet(i, 2));
    if (*ad)
      RpYaz(StrPrint("  %s%s%04x:%04x  %s%s\n", RpDoldur(ad, 14), RpDoldur(RpUretici(PciGet(i, 0)), 10),
                     PciGet(i, 0), PciGet(i, 1), RpDoldur(PciDrv(i), 12), RpDurum(i)));
  }
  // Köprüler (sınıf 06) her bilgisayarda var, yazılmaz.
  for (i = 0; i < n; i++) {
    I64 s = PciGet(i, 2);
    ad = RpSinif(s);
    if (!*ad && s >> 16 != 6) {
      if (!oteki) RpYaz("\nÖteki PCI aygıtları (sınıf, numara)\n");
      if (oteki && oteki % 4 == 0) RpYaz("\n");
      RpYaz(StrPrint("  %04x %04x:%04x", s >> 8, PciGet(i, 0), PciGet(i, 1)));
      oteki++;
    }
  }
  if (oteki) RpYaz("\n");
}

U8 *RpArayuz(I64 s)
{
  switch (s >> 16) {
    case 1: return "ses";
    case 3:
      if ((s & 255) == 1) return "klavye";
      if ((s & 255) == 2) return "fare";
      return "HID";
    case 8: return "disk";
    case 9: return "hub";
    case 11: return "akıllı kart";
    case 14: return "kamera";
    case 0xE0: return "Bluetooth/kablosuz";
    case 0xFF: return "üreticiye özel";
  }
  return StrPrint("sınıf %02x", s >> 16);
}

U0 RpUsb()
{
  I64 i, k, n = UsbCnt;
  RpYaz("\nUSB aygıtları\n");
  if (!n) RpYaz("  yok\n");
  for (i = 0; i < n; i++) {
    U8 *tur = "", *son = "";
    for (k = 2; UsbGet(i, k) >= 0; k++) {
      U8 *a = RpArayuz(UsbGet(i, k));
      if (StrCmp(a, son)) tur = RpEkle(tur, a);  // art arda aynı arayüz bir kez
      son = a;
    }
    RpYaz(StrPrint("  %s%04x:%04x  %s\n", RpDoldur(RpUretici(UsbGet(i, 0)), 10), UsbGet(i, 0), UsbGet(i, 1), tur));
  }
}

U0 Rapor()
{
  Free(NetInfo);  // ağ kartı henüz aranmadıysa arar
  RpMetin = StrPrint("");
  RpYaz(StrPrint("KatharsisOS %s donanım raporu, %02d.%02d.%d\n\n", SysInfo(9), TimeGet(2), TimeGet(1), TimeGet(0)));
  RpSatir("Bilgisayar", RpEkle(RpEkle(SysInfo(0), SysInfo(1)), SysInfo(2)));
  RpSatir("Anakart", RpEkle(SysInfo(3), SysInfo(4)));
  RpSatir("BIOS", RpEkle(RpEkle(SysInfo(5), SysInfo(6)), SysInfo(7)));
  RpSatir("İşlemci", SysInfo(8));
  RpSatir("Saat", SysInfo(10));
  U8 *takili = "";
  if (RamTotal) takili = StrPrint("%d MB takılı, ", RamTotal);
  RpSatir("Bellek", StrPrint("%s%d MB KatharsisOS'un", takili, MemTotal / 1048576));
  RpSatir("Ekran", StrPrint("%dx%d, çalışma alanı %s", ScrW, ScrH, ScrOptName(-1)));
  RpSatir("Dosyalar", HomeDsk ? "kalıcı diskte" : "yalnız bellekte");
  if (*PilMsg) {
    U8 *pil = PilMsg;
    if (PilGet(5) > 0) pil = StrPrint("%s, %d / %d Wh (yeniyken %d)", pil, PilGet(3) / 1000, PilGet(4) / 1000, PilGet(5) / 1000);
    RpSatir("Pil", pil);
  } else
    RpSatir("Pil", "yok");
  RpSatir("Ağ", NetUp ? "bağlı" : "bağlı değil");
  RpPci;
  RpUsb;
  if (FileWrite(RpDosya, RpMetin, StrLen(RpMetin)) < 0)
    "\nDosyaya yazılamadı: %s\n", RpDosya;
  else {
    "\nKaydedildi: %s\n", RpDosya;
    if (!HomeDsk) "Kalıcı disk yok: dosya kapanınca silinir. Ekran görüntüsünü çek ya da USB bellekten aç.\n";
  }
  "Raporda parola, Wi-Fi adı, MAC ve IP adresi, seri numarası yoktur.\n";
  Free(RpMetin);
  RpMetin = NULL;
}
