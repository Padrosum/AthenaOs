export type Dil = "tr" | "en";

/** Yayındaki sürüm. Yeni sürüm GitHub'a yüklenince burayı da değiştir. */
export const SURUM = "1.0.0";
export const DEPO = "https://github.com/Padrosum/KatharsisOS";
const indir = `${DEPO}/releases/download/v${SURUM}`;
// 1.0.0 eski adla yayımlandı; sonraki sürümde dosyalar KatharsisOS- ile başlar.
export const USB = `AthenaOs-${SURUM}-usb.img.xz`;
export const ISO = `AthenaOs-${SURUM}.iso`;
export const USB_URL = `${indir}/${USB}`;
export const ISO_URL = `${indir}/${ISO}`;

const cizgi = (yorum: string) => `// ${yorum}
I64 x1 = 40, y1 = 60, x2 = 300, y2 = 200;
I64 a1 = 5, b1 = 3, a2 = -4, b2 = 6, i;

GrRect(0, 0, 640, 480, 0);
for (i = 0; i < 280; i++) {
  x1 += a1; y1 += b1; x2 += a2; y2 += b2;
  if (x1 < 0 || x1 > 639) a1 = -a1;
  if (x2 < 0 || x2 > 639) a2 = -a2;
  if (y1 < 0 || y1 > 479) b1 = -b1;
  if (y2 < 0 || y2 > 479) b2 = -b2;
  GrLine(x1, y1, x2, y2, 9 + i / 24 % 7);
  GrFlip;
  Sleep(16);
}`;
const cember = `I64 r;

GrRect(0, 0, 640, 480, 0);
for (r = 8; r < 232; r += 4) {
  GrCircle(320, 240, r, 9 + r / 16 % 7);
  GrFlip;
  Sleep(30);
}
GrPrint(276, 236, "KatharsisOS", 15);`;
const fib = `I64 Fib(I64 n)
{
  if (n < 2)
    return n;
  return Fib(n - 1) + Fib(n - 2);
}

I64 i;
for (i = 0; i <= 20; i++)
  "%d ", Fib(i);
"\\n";`;
const carpim = (yorum: string) => `// ${yorum}
I64 i;
for (i = 1; i <= 10; i++)
  "%d x 7 = %d\\n", i, i * 7;`;

export const metin = {
  tr: {
    baslik: "KatharsisOS: USB bellekten açılan küçük işletim sistemi",
    aciklama:
      "KatharsisOS, Rust ile sıfırdan yazılmış, HolyP kabuklu, TempleOs-Like bir işletim sistemi. USB bellekten açılır; içinde editör, tarayıcı, oyunlar ve dersler var.",
    atla: "İçeriğe geç",
    oteki: { ad: "English", dil: "en" as Dil },
    menu: { ekranlar: "İçinde ne var", paketler: "Paketler", donanim: "Donanım", indir: "İndir" },
    hero: {
      h1: ["Yazdığın satır", "hemen çalışır."],
      alt: "KatharsisOS, USB bellekten açılan, TempleOs-Like küçük bir işletim sistemi.",
      indir: "KatharsisOS'u indir",
      kod: "Kaynak kodu",
    },
    dene: {
      ornekler: "Örnek programlar",
      kod: "HolyP programı",
      calistir: "Çalıştır",
      durdur: "Durdur",
      ekran: "Programın çizdiği ekran",
      cikti: "Program çıktısı",
      yukleniyor: "HolyP yükleniyor",
      yuklenemedi: "HolyP yüklenemedi. Sayfayı yenileyip yeniden dene.",
      coktu: "Program HolyP'yi düşürdü; oturum baştan başladı.",
      durdu: "Durduruldu.",
      sessiz: "Program bitti, çıktı yok.",
      not: "Kodu değiştir, yeniden çalıştır. Sistemdeki HolyP derleyicisi burada tarayıcının içinde çalışıyor; dosya, ses ve klavye işlevleri yalnız KatharsisOS'ta var.",
      liste: [
        { ad: "Çizgi", kod: cizgi("Seken çizgi. Sayıları değiştirip yeniden dene.") },
        { ad: "Çember", kod: cember },
        { ad: "Çarpım", kod: carpim("Tek başına duran yazı ekrana basılır.") },
        { ad: "Fibonacci", kod: fib },
      ],
    },
    ekranlar: {
      h2: "Açınca karşına çıkanlar",
      alt: "Editör, tarayıcı ve oyunlar HolyP ile yazıldı. Kodları sistemin içinde durur, açıp değiştirebilirsin.",
      buyut: "Büyüt",
      kapat: "Kapat",
      liste: [
        { ad: "Yılan", resim: "yilan", yazi: "Dahili oyun. Rekorun /Home klasöründe saklanır.", alt: "Yılan oyunu: siyah alanda yeşil yılan, üstte puan ve rekor" },
        { ad: "Satranç", resim: "satranc", yazi: "Bilgisayara karşı, üç zorlukta. Paket deposundan kurulur.", alt: "Satranç tahtası: e4 e5 oynanmış, sıra oyuncuda" },
        { ad: "İstila", resim: "istila", yazi: "Uzaylı gemilerini vur. Paket deposundan kurulur.", alt: "İstila oyunu: üç renk uzaylı sırası, altta siperler ve gemi" },
        { ad: "Tarayıcı", resim: "tarayici", yazi: "Vikipedi gibi sade sayfaları HTTPS ile açar. JavaScript, resim ve video yok.", alt: "Tarayıcıda Vikipedi'nin Arkeoloji maddesi" },
        { ad: "pvim", resim: "pvim", yazi: "Vim benzeri editör. F5 yazdığın programı çalıştırır.", alt: "pvim editöründe renklendirilmiş HolyP kodu" },
        { ad: "Rehber", resim: "giris", yazi: "Kabuğa giris yaz: beş dakikada dosyalar, editör ve ilk programın.", alt: "5 Dakikada KatharsisOS'a Giriş belgesi" },
      ],
    },
    arkheos: {
      h2: "Arkheos: Türkçe betik dili",
      alt: "Dosya, metin ve internet işleri için küçük araçlar yazarsın. Sekiz derslik öğreticisi sistemin içinde.",
      dosya: "Buyukler.motorice",
      tablo: ["Arkheos", "Ne yapar"],
      sozluk: [
        ["her d içinde …", "listedeki her öğe için yineler"],
        ["eğer … son", "koşul doğruysa çalışır"],
        ["yaz", "ekrana yazar"],
        ["$(ls)", "bir kabuk komutunun çıktısını alır"],
      ],
    },
    paketler: {
      h2: "Tek komutla paket kur",
      alt: "HolyPKG'deki her paketi Alihan okuyup ekler.",
      depo: "Paket deposunu gör",
      liste: [
        ["satranc", "Üç zorlukta satranç"],
        ["istila", "Uzaylı gemilerini vur"],
        ["bloklar", "Düşen blokları yerleştir"],
        ["mayin", "Mayın tarlası"],
        ["yasam", "Conway'in Yaşam Oyunu"],
        ["ressam", "Fareyle 16 renkli resim"],
        ["piyano", "Klavyeyle çalınan piyano"],
        ["viki", "Vikipedi'de ara, özetini oku"],
        ["saat", "Akrepli yelkovanlı saat"],
        ["zar", "Zar atar"],
        ["gunluk", "Tarihli günlük tutar"],
        ["sayac", "Satır ve sözcük sayar"],
      ],
    },
    indir: {
      h2: "İndir ve başlat",
      usb: {
        ad: "USB bellek",
        dugme: "USB imajını indir (1,9 MB)",
        yazi: "512 MB ya da daha büyük bir bellek yeter. Dosyaların bellekte kalır.",
        uyari: "Bu işlem seçtiğin bellekteki her şeyi siler.",
        adimlar: [
          "İmajı balenaEtcher ile belleğe yaz.",
          "BIOS ayarlarından Secure Boot'u kapat. Windows'ta BitLocker açıksa önce kurtarma anahtarını yanına al.",
          "Önyükleme menüsünü aç (ThinkPad'de F12) ve belleği seç.",
        ],
        komut: "Linux'ta komutla (sdX yerine belleğin adını yaz)",
      },
      vm: {
        ad: "Sanal makine",
        dugme: "ISO'yu indir (5,7 MB)",
        yazi: "Kısa bir deneme için. Yaptıkların kapatınca silinir.",
        adimlar: ["Makineyi UEFI (OVMF) ile kur ve Secure Boot'u kapat.", "En az 512 MB bellek ver, ISO'yu tak."],
        komut: "QEMU ile",
      },
      kopyala: "Komutu kopyala",
      kopyalandi: "Kopyalandı",
      ozet: "SHA-256 özetleri ve eski sürümler",
    },
    donanim: {
      h2: "Nerede çalışıyor?",
      alt: "Şimdiye dek tek bir gerçek bilgisayarda denendi: ThinkPad E16 Gen 1 (AMD). Kalanı QEMU'da sınandı.",
      tablo: ["Parça", "Durum"],
      satirlar: [
        ["İşlemci ve açılış", "64 bit x86, UEFI"],
        ["Klavye ve fare", "PS/2, USB, TrackPoint"],
        ["Dokunmatik yüzey", "I2C olanlar çalışmaz, USB fare gerekir"],
        ["Wi-Fi", "Yalnız MediaTek MT7921"],
        ["Kablolu ağ", "Realtek RTL8168, Intel e1000 ve e1000e"],
        ["Bilgisayarın kendi diski", "USB'den açılınca dokunulmaz"],
      ],
      sinirlar: [
        ["Windows ya da Linux'un yerini tutmaz.", "Programlama öğrenmek ve bilgisayarın içini kurcalamak içindir."],
        ["Önemli parolalarını burada kullanma.", "Şifrelemenin bir bölümü bağımsız denetimden geçmedi, programlar yalıtılmaz."],
        ["Arayüzü ve dersleri Türkçe.", "HolyP'nin anahtar sözcükleri C'deki gibi İngilizce."],
      ],
      bildir: "Denediysen sonucu bildir",
    },
    alt: {
      yazi: "KatharsisOS'u Alihan (Padros) yazıyor.",
      lisans: "GPL-3.0 ya da sonrası. Başlıklardaki yazı tipi sistemin kendi 8x8 yazı tipidir ve kamu malıdır. Tarayıcı görüntüsündeki yazı Vikipedi'dendir (CC BY-SA 4.0).",
      baglar: [
        ["Kaynak kodu", DEPO],
        ["HolyP dili", "https://github.com/Padrosum/holyp"],
        ["HolyPKG", "https://github.com/Padrosum/HolyPKG"],
        ["Yol haritası", `${DEPO}/blob/main/ROADMAP.md`],
        ["Hata bildir", `${DEPO}/issues`],
      ],
    },
  },
  en: {
    baslik: "KatharsisOS: a small operating system that boots from USB",
    aciklama:
      "KatharsisOS is a TempleOs-Like operating system written from scratch in Rust, with a HolyP shell. It boots from a USB stick and comes with an editor, a browser, games and lessons.",
    atla: "Skip to content",
    oteki: { ad: "Türkçe", dil: "tr" as Dil },
    menu: { ekranlar: "What's inside", paketler: "Packages", donanim: "Hardware", indir: "Download" },
    hero: {
      h1: ["Type a line,", "and it runs."],
      alt: "KatharsisOS is a small TempleOs-Like operating system that boots from a USB stick.",
      indir: "Download KatharsisOS",
      kod: "Source code",
    },
    dene: {
      ornekler: "Example programs",
      kod: "HolyP program",
      calistir: "Run",
      durdur: "Stop",
      ekran: "The screen the program draws on",
      cikti: "Program output",
      yukleniyor: "Loading HolyP",
      yuklenemedi: "HolyP could not load. Refresh the page and try again.",
      coktu: "The program crashed HolyP, so the session started over.",
      durdu: "Stopped.",
      sessiz: "The program finished without output.",
      not: "Change the code and run it again. This is the system's own HolyP compiler, running inside your browser; file, sound and keyboard functions only exist in KatharsisOS.",
      liste: [
        { ad: "Lines", kod: cizgi("A bouncing line. Change the numbers and run it again.") },
        { ad: "Circles", kod: cember },
        { ad: "Times table", kod: carpim("A string on its own prints itself.") },
        { ad: "Fibonacci", kod: fib },
      ],
    },
    ekranlar: {
      h2: "What you find inside",
      alt: "The editor, the browser and the games are written in HolyP. Their source ships with the system, so you can open it and change it.",
      buyut: "Enlarge",
      kapat: "Close",
      liste: [
        { ad: "Snake", resim: "yilan", yazi: "Built in. Your high score is kept in /Home.", alt: "Snake: a green snake on a black field, score and high score on top" },
        { ad: "Chess", resim: "satranc", yazi: "Play the computer at three levels. Installs from the package repository.", alt: "Chess board after e4 e5, the player to move" },
        { ad: "Invaders", resim: "istila", yazi: "Shoot down the alien ships. Installs from the package repository.", alt: "Invaders: rows of aliens in three colours above shields and a ship" },
        { ad: "Browser", resim: "tarayici", yazi: "Opens plain pages such as Wikipedia over HTTPS. No JavaScript, pictures or video.", alt: "The Turkish Wikipedia article on archaeology in the browser" },
        { ad: "pvim", resim: "pvim", yazi: "A Vim-like editor. F5 runs the program you are writing.", alt: "Highlighted HolyP code in the pvim editor" },
        { ad: "Guide", resim: "giris", yazi: "Type giris in the shell for files, the editor and a first program in five minutes. It is in Turkish.", alt: "The built-in five minute guide, in Turkish" },
      ],
    },
    arkheos: {
      h2: "Arkheos, scripting in Turkish",
      alt: "A script language for small file, text and network tools. Its keywords are Turkish, and an eight-lesson tutorial is built in.",
      dosya: "Buyukler.motorice",
      tablo: ["Arkheos", "In English"],
      sozluk: [
        ["her d içinde …", "for each d in …"],
        ["eğer … son", "if … end"],
        ["yaz", "print"],
        ["$(ls)", "takes the output of a shell command"],
      ],
    },
    paketler: {
      h2: "One command per package",
      alt: "Alihan reads every package before adding it to HolyPKG.",
      depo: "See the package repository",
      liste: [
        ["satranc", "Chess at three levels"],
        ["istila", "Shoot the alien ships"],
        ["bloklar", "Fit the falling blocks"],
        ["mayin", "Minesweeper"],
        ["yasam", "Conway's Game of Life"],
        ["ressam", "Mouse painting in 16 colours"],
        ["piyano", "A piano on your keyboard"],
        ["viki", "Search Wikipedia, read the summary"],
        ["saat", "A clock with hands"],
        ["zar", "Rolls dice"],
        ["gunluk", "Keeps a dated journal"],
        ["sayac", "Counts lines and words"],
      ],
    },
    indir: {
      h2: "Download and boot",
      usb: {
        ad: "USB stick",
        dugme: "Get the USB image (1.9 MB)",
        yazi: "Any stick of 512 MB or more will do. Your files stay on it.",
        uyari: "This erases everything on the stick you choose.",
        adimlar: [
          "Write the image to the stick with balenaEtcher.",
          "Turn off Secure Boot in the BIOS settings. If Windows uses BitLocker, have your recovery key at hand first.",
          "Open the boot menu (F12 on a ThinkPad) and pick the stick.",
        ],
        komut: "From a Linux terminal (replace sdX with your stick)",
      },
      vm: {
        ad: "Virtual machine",
        dugme: "Get the ISO (5.7 MB)",
        yazi: "For a quick look. Everything you do is gone when you shut it down.",
        adimlar: ["Set the machine to UEFI (OVMF) and turn off Secure Boot.", "Give it at least 512 MB of memory and attach the ISO."],
        komut: "With QEMU",
      },
      kopyala: "Copy command",
      kopyalandi: "Copied",
      ozet: "SHA-256 sums and older releases",
    },
    donanim: {
      h2: "Where does it run?",
      alt: "So far on one real computer: a ThinkPad E16 Gen 1 (AMD). The rest has been tested in QEMU.",
      tablo: ["Part", "Status"],
      satirlar: [
        ["Processor and boot", "64-bit x86, UEFI"],
        ["Keyboard and mouse", "PS/2, USB, TrackPoint"],
        ["Touchpad", "I2C touchpads do not work, use a USB mouse"],
        ["Wi-Fi", "MediaTek MT7921 only"],
        ["Wired network", "Realtek RTL8168, Intel e1000 and e1000e"],
        ["The computer's own disk", "Left untouched when booted from USB"],
      ],
      sinirlar: [
        ["It does not replace Windows or Linux.", "It is for learning to program and for poking around inside a computer."],
        ["Keep important passwords out of it.", "Parts of the encryption are unaudited, and programs are not isolated from each other."],
        ["The interface and lessons are in Turkish.", "HolyP keywords are English, as in C."],
      ],
      bildir: "Tell us how it ran for you",
    },
    alt: {
      yazi: "KatharsisOS is written by Alihan (Padros).",
      lisans: "GPL-3.0 or later. The headings use the system's own 8x8 font, which is in the public domain. The text in the browser screenshot is from Wikipedia (CC BY-SA 4.0).",
      baglar: [
        ["Source code", DEPO],
        ["HolyP language", "https://github.com/Padrosum/holyp"],
        ["HolyPKG", "https://github.com/Padrosum/HolyPKG"],
        ["Roadmap", `${DEPO}/blob/main/ROADMAP.md`],
        ["Report a bug", `${DEPO}/issues`],
      ],
    },
  },
} as const;

export type Metin = (typeof metin)[Dil];
