#!/usr/bin/env python3
"""Çekirdeği QEMU'da açar, klavyeden yazar, seri çıktıyı ve ekranı denetler.

Kullanım: tools/qemu_dene.py [ekran görüntüsü klasörü] [--iso dosya]
QEMU_EK: her makineye eklenecek seçenekler, ör. "-netdev user,id=a -device e1000e,netdev=a".
"""
import concurrent.futures, contextlib, math, operator, wave, zlib, gzip, hashlib, http.server, json, os, pathlib, re, shutil, signal, socket, ssl, subprocess, sys, struct, tempfile, threading, time, array

ROOT = pathlib.Path(__file__).resolve().parent.parent
args = sys.argv[1:]
iso = None
if "--iso" in args:
    i = args.index("--iso")
    iso = str(pathlib.Path(args[i + 1]).resolve())
    del args[i:i + 2]
shots = pathlib.Path(args[0] if args else ROOT / "target/ekran").resolve()
shots.mkdir(parents=True, exist_ok=True)
FW = pathlib.Path(os.environ.get("OVMF", "/usr/share/edk2/x64/OVMF_CODE.4m.fd"))
KVM = ["-enable-kvm", "-cpu", "host"] if os.access("/dev/kvm", os.W_OK) else []

# Türkçe Q: karakter -> QEMU tuşları
K = {" ": "spc", "\n": "ret", "0": "0", "*": "minus", "-": "equal", ".": "slash", ",": "backslash",
     "ı": "i", "ğ": "bracket_left", "ü": "bracket_right", "ş": "semicolon", "i": "apostrophe",
     "ö": "comma", "ç": "dot", '"': "grave_accent", "<": "less",
     "=": "shift-0", "/": "shift-7", "(": "shift-8", ")": "shift-9", "_": "shift-equal",
     "?": "shift-minus", ";": "shift-backslash", ":": "shift-slash", ">": "shift-less", "İ": "shift-apostrophe",
     "I": "shift-i", "+": "shift-4", "%": "shift-5", "&": "shift-6", "!": "shift-1", "'": "shift-2",
     "#": "alt_r-3", "$": "alt_r-4", "{": "alt_r-7", "[": "alt_r-8", "]": "alt_r-9", "}": "alt_r-0",
     "\\": "alt_r-minus", "|": "alt_r-equal"}
KEYS = {}
for c, k in K.items():
    KEYS[c] = k.split("-")



class Rapor:
    """Bir grubun sonuç satırları ve hata sayısı."""

    def __init__(self, name):
        self.name, self.fails, self.lines = name, 0, []

    def say(self, s):
        self.lines.append(f"  [{self.name}] {s}")

    def denetle(self, name, ok, ayrinti=""):
        self.fails += not ok
        self.say(f"tamam  {name}" if ok else f"HATA   {name}: {ayrinti}")

    def close(self):
        pass


class Vm(Rapor):
    """Kendi QEMU'su olan bağımsız bir oturum."""

    istem = "/> "  # komut bitince beklenen istem

    def __init__(self, name, diskler=(), ek=(), kart=("-vga", "std"), bellek="512M", bekle="/> ", esp=True):
        super().__init__(name)
        self.tmp = tmp = pathlib.Path(tempfile.mkdtemp(prefix=f"rt-{name}-"))
        shutil.copy(str(FW).replace("_CODE", "_VARS"), tmp / "vars.fd")
        if not esp:  # açılış diskini `ek` veriyor
            disk = []
        elif iso:
            disk = ["-device", "virtio-scsi-pci", "-drive", f"if=none,id=cd,media=cdrom,readonly=on,file={iso}",
                    "-device", "scsi-cd,drive=cd"]
        else:
            (tmp / "esp/EFI/BOOT").mkdir(parents=True)
            shutil.copy(ROOT / "target/x86_64-unknown-uefi/release/katharsisos.efi", tmp / "esp/EFI/BOOT/BOOTX64.EFI")
            disk = ["-drive", f"if=virtio,format=raw,file=fat:rw:{tmp}/esp"]
        for d in diskler:
            disk += ["-drive", f"if=virtio,format=raw,file={d}"]
        self.log = tmp / "serial.log"
        # Disk virtio: OVMF, QEMU 11'in ATA/SATA diskinde çekirdeğe gelmeden takılabiliyor.
        self.q = subprocess.Popen(
            ["qemu-system-x86_64", "-M", "q35,pcspk-audiodev=ses", "-audiodev", f"wav,id=ses,path={tmp}/ses.wav", "-nodefaults", *kart, "-m", bellek, *KVM, "-display", "none", "-net", "none",
             "-drive", f"if=pflash,format=raw,readonly=on,file={FW}",
             "-drive", f"if=pflash,format=raw,file={tmp}/vars.fd", *disk,
             "-serial", f"file:{self.log}", *ek, *os.environ.get("QEMU_EK", "").split(), "-qmp", f"unix:{tmp}/qmp,server=on,wait=off"])
        for _ in range(100):
            try:
                self.s = socket.socket(socket.AF_UNIX)
                self.s.connect(f"{tmp}/qmp")
                break
            except OSError:
                time.sleep(0.05)
        self.f = self.s.makefile("rw")
        self.f.readline()
        self("qmp_capabilities")
        t0 = time.time()
        try:
            self.wait(bekle, t=60 if KVM else 120)  # bütün gruplar birlikte açılırken yavaşlar
        except AssertionError:
            for c in ("info registers",):
                self.say(self("human-monitor-command", **{"command-line": c})[:420])
            self.shot("acilis-hatasi")
            raise
        self.say(f"açılış {time.time() - t0:.1f} sn")

    def __call__(self, cmd, **a):
        self.f.write(json.dumps({"execute": cmd, "arguments": a}) + "\n")
        self.f.flush()
        while True:
            r = json.loads(self.f.readline())
            if "error" in r:
                raise RuntimeError(f"QMP: {r}")
            if "return" in r:
                return r["return"]

    def key(self, *ks):
        def ev(k, down):
            return {"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": k}}}
        self("input-send-event", events=[ev(k, True) for k in ks])
        time.sleep(0.008)
        self("input-send-event", events=[ev(k, False) for k in reversed(ks)])
        time.sleep(0.008)

    def type(self, text):
        for c in text:
            self.key(*(KEYS.get(c) or (["shift", *KEYS.get(c.lower(), [c.lower()])] if c.isupper() else [c])))

    def shot(self, name):
        time.sleep(0.15)
        self("screendump", filename=str(shots / f"{name}.png"), format="png")

    def out(self):
        return self.log.read_text(errors="replace") if self.log.exists() else ""

    def wait(self, text, start=0, t=8):
        end = time.time() + t
        while time.time() < end and self.q.poll() is None:
            if text in self.out()[start:]:
                return
            time.sleep(0.03)
        assert text in self.out()[start:], f"gelmedi: {text!r}\n--- seri çıktı:\n{self.out()[start:]}"

    def check(self, name, act, *want, t=8, no=(), skip=0):
        """act'i yapar; beklenenler ve yeni istem gelmeli."""
        start = len(self.out())
        try:
            act()
            for w in (*want, self.istem):
                self.wait(w, start + skip, t)
            for w in no:
                assert w not in self.out()[start + skip:], f"olmamalıydı: {w!r}\n{self.out()[start:]}"
            self.say(f"tamam  {name}")
        except AssertionError as e:
            self.fails += 1
            self.shot(f"hata-{self.name}-{self.fails}")
            self.say(f"HATA   {name}: {e}")

    def case(self, name, line, *want, **kw):
        # Yankılanan satır beklenen metin sayılmasın.
        self.check(name, lambda: self.type(line + "\n"), *want, skip=len(line), **kw)

    def tones(self):
        """Makineyi kapatır, hoparlör kaydını (hz, ms) dizisine çevirir."""
        self("quit")
        self.q.wait(10)
        # QEMU başlıktaki uzunluğu 0 bırakabiliyor, bu yüzden `wave` modülü okuyamıyor.
        raw = (self.tmp / "ses.wav").read_bytes()
        ch, rate = struct.unpack_from("<HI", raw, 22)
        body = raw[44:]
        a = array.array("h", body[:len(body) // 2 * 2])[::ch]
        n = rate // 50  # 20 ms'lik pencereler
        out = []
        for i in range(0, len(a) - n, n):
            b = a[i:i + n]
            mid = (max(b) + min(b)) / 2
            up = [j for j in range(1, n) if b[j - 1] <= mid < b[j]]
            quiet = max(b) - min(b) < 500 or len(up) < 2
            hz = 0 if quiet else rate * (len(up) - 1) / (up[-1] - up[0])
            if out and abs(out[-1][-1] - hz) <= max(6, hz * 0.03):
                out[-1].append(hz)
            else:
                out.append([hz])
        # Ortanca: ilk pencere iki notanın sınırına denk gelebilir.
        return [(round(sorted(h)[len(h) // 2]), 20 * len(h)) for h in out if len(h) >= 3]

    def close(self):
        if self.q.poll() is None:
            self.q.kill()
        self.q.wait()
        # Kapanan makineye yazılan son tuş tamponda kalabiliyor; hatası burada yutulur.
        with contextlib.suppress(OSError):
            self.f.close()
        self.s.close()
        if self.log.exists():
            shutil.copy(self.log, shots / f"seri-{self.name}.log")
        shutil.rmtree(self.tmp)


def dil(vm):
    vm.shot("1-acilis")
    vm.case("merhaba", '"Merhaba %d\\n", 6*7;', "Merhaba 42\n")
    vm.case("ifade", "6*7", "ans=42")
    vm.case("türkçe", '"ığüşiöç İĞÜŞÖÇ\\n";', "ığüşiöç İĞÜŞÖÇ\n")
    vm.case("işlev kalıcı", "I64 Sq(I64 x) { return x*x; }", no=["error"])
    vm.case("işlev çağrısı", "Sq(12)", "ans=144")
    vm.case("işlevi yeniden tanımla", "I64 Sq(I64 x) { return x*x*x; }", no=["error"])
    vm.case("yeni tanım geçerli", "Sq(3)", "ans=27")
    vm.case("değişken", "I64 a = 5;", no=["error"])
    vm.case("değişken kalıcı", "a+1", "ans=6")
    vm.case("çok satır", "I64 Top(I64 n) {\nI64 t=0,i;\nfor(i=1;i<=n;i++) t+=i;\nreturn t;\n}\nTop(100)", "ans=5050")
    vm.case("f64", "Sqrt(2.0)", "ans=1.4142135623730951")
    vm.case("söz dizimi hatası", "I64 x = ;", "error: ")
    vm.case("sıfıra bölme", "1/0", "division by zero")
    vm.case("sonsuz özyineleme", "I64 R(I64 x) { return R(x+1); }", no=["error"])
    vm.case("yığın sınırı", "R(0);", "stack overflow")
    vm.case("exit çekirdeği kapatmaz", "Exit(3);", no=["error"])


def dosya(vm):
    vm.case("prelude", '#include "Prelude.HC"', no=["error"])
    vm.case("prelude işlevi", 'Str2I64("77")', "ans=77")
    vm.case("fib", '#include "Fib.HC"', "987 1597 2584 4181 6765")
    vm.case("fib ikinci kez", '#include "Fib.HC"', "4181 6765", no=["error"])
    vm.case("ls", 'Ls("/Demo");', "Cizgi.HC\nDers\nFib.HC")
    vm.case("dosya", 'FileWrite("/Home/a.txt","selam",5); Type("/Home/a.txt");', "selam\n")
    vm.case("getS", 'U8 *s = GetS; "<%s>\\n", s;\nsoru', "<soru>")
    vm.case("help", "HelpText;", "Ctrl+Alt+C")
    vm.shot("2-kabuk")


def duzenleyici(vm):
    def sol():
        vm.type("1+3")
        vm.key("left"); vm.type("5"); vm.key("home"); vm.type("9"); vm.key("delete"); vm.key("ret")
    vm.check("araya yazma ve silme", sol, "ans=62")  # 9+53

    def gecmis():
        vm.key("up"); vm.key("ret")
    vm.check("geçmiş", gecmis, "ans=62")

    def dongu():
        vm.type("while(1);\n")
        time.sleep(0.5)
        vm.key("ctrl", "alt", "c")
    vm.check("Ctrl+Alt+C", dongu, "interrupted")
    vm.case("dolar kodu", '"$FG,4$kırmızı$FG$ $$5\\n";', "kırmızı $5")
    vm.case("ABD klavyesi", "KbdUS(1);")
    vm.check("ABD klavyesinde i", lambda: [vm.key(k) for k in ("6", "slash", "2", "ret")], "ans=3")


def grafik(vm):
    def cizgi():
        vm.type('#include "Cizgi.HC"\n')
        time.sleep(4)
        vm.shot("3-cizgi")
        vm.type(" ")
    vm.check("çizgi gösterisi", cizgi, no=["error"])
    vm("input-send-event", events=[{"type": "rel", "data": {"axis": "x", "value": 60}},
                                   {"type": "rel", "data": {"axis": "y", "value": -40}}])
    vm.case("fare", '"%d %d\\n", MsX, MsY;', "380 200")
    vm.case("hız", "I64 k,z=0; for(k=0;k<3000000;k++) z+=k; \"z=%d\\n\", z;", "z=4499998500000", t=30)
    vm.case("hız ölçümü", "I64 t=Ticks; for(k=0;k<3000000;k++) z+=k; \"%d ms\\n\", Ticks-t;", " ms", t=30)
    vm.case("bellek geri dönüyor",
            "I64 m=MemUsed; for(k=0;k<20;k++) Free(MAlloc(1000000)); \"fark %d\\n\", MemUsed-m<4000000;", "fark 1")
    vm.shot("4-son")
    kapat(vm)


def kapat(vm):
    try:
        vm.type("ShutDown;\n")
    except (OSError, ValueError):
        pass  # makine son tuş bırakılmadan kapandı
    except RuntimeError as e:
        if "VM not running" not in str(e):
            raise
    vm.q.wait(10)
    vm.say("tamam  kapanış")


def komutlar(vm):
    vm.case("Clear", "Clear;", no=["error"])
    vm.case("Ver", "Ver;", "KatharsisOS " + re.search(r'^version = "(.+)"', (ROOT / "Cargo.toml").read_text(), re.M)[1])
    vm.case("Date", "Date;", ".2026 " if time.gmtime().tm_year == 2026 else ":")
    vm.case("Uptime", "Uptime;", "0 sa 0 dk")
    vm.case("Mem", "Mem;", "KB toplam")
    vm.case("Write ve Append", 'Write("/Home/n.txt","bir"); Append("/Home/n.txt","iki"); Type("/Home/n.txt");', "biriki\n")
    vm.case("Cp Mv Rm", 'Cp("/Home/n.txt","/Home/m.txt"); Mv("/Home/m.txt","/Home/k.txt"); Rm("/Home/n.txt"); Ls("/Home");', "k.txt\n", no=["n.txt", "m.txt"])
    vm.case("Rm yok", 'Rm("/yok");', "Silinemedi: /yok")
    vm.case("Tree", "Tree;", "Demo/Fib.HC", "Lib/Ses.HC")
    vm.case("Find", 'Find("F*.HC");', "Demo/Fib.HC", no=["Cizgi"])
    vm.case("Hex", 'Hex("/Home/k.txt");', "0000  62 69 72 69 6B 69")
    vm.case("History", "History;", "Uptime;")
    vm.case("F64 dizi", 'F64 v[2]; v[1]=2.5; "%.2f\\n", v[1]*2;', "5.00")
    vm.case("Color hatalı", "Color(3,3);", "iki farklı renk")
    vm.case("Color", "Color(14,1);", no=["error"])
    vm.case("Help", "HelpText;", "Ctrl+Alt+K kısayollar")
    ipucu(vm)
    vm.shot("5-tema")
    vm.case("Color geri", "Color(1,15);", no=["error"])


def ipucu(vm):
    """Yanlış yazılan satırda doğru komut, yakın ad ya da işlevin kullanımı."""
    for satir, want in (("open Ayarlar.HC", "Şunu dene:  ed Ayarlar.HC"), ("vim /Home/k.txt", "Şunu dene:  pvim /Home/k.txt"),
                        ("cd..", "Şunu dene:  cd .."), ("clera", "Şunu dene:  clear"), ("mkdri Yeni", "Şunu dene:  mkdir Yeni"),
                        ("cp a b", 'Şunu dene:  Cp("a", "b");')):
        vm.case(f"ipucu: {satir}", satir, "diye bir komut yok", want, no=["error"])
    for satir, *want in (("GrPlot;", "error: too few", "Kullanım:  GrPlot(x, y,", "/Doc/Cizim.DD"), ('Cp("a");', "Kullanım:  Cp(U8 *src, U8 *dst)"),
                         ("WinMax;", "Kullanım:  WinMax(tam)"), ("GrPolt(1,2,3);", "error: undefined", "demek istedin:  GrPlot(x, y,"),
                         ("ver;", "demek istedin:  Ver;"), ("I64 q = Tikcs;", "demek istedin:  Ticks")):
        vm.case(f"ipucu: {satir}", satir, *want)
    # Yakını olmayan ad, sözdizimi hatası ve kendi değişkeni için ipucu uydurulmaz.
    vm.case("ipucu yok: uzak ad", "zzqqxx;", "error: undefined", no=["İpucu"])
    vm.case("ipucu yok: sözdizimi", "I64 2x;", "error", no=["İpucu"])
    vm.case("kendi adı", 'I64 top = 5; top; "%d\\n", top;', "5\n", no=["İpucu", "error"])
    vm.shot("5-ipucu")
    belge = "".join(p.read_text() for p in sorted((ROOT / "disk/Doc").glob("*.DD")))
    belge = re.sub(r"\$[A-Z]+[^$\n]*\$", "", belge)
    eksik = [ad for ad, n in re.findall(r'^    "(\w+)", ([1-9]\d*), ', (ROOT / "kernel/src/api.rs").read_text(), re.M)
             if not any(len(p.split(",")) == int(n) and all(re.fullmatch(r"\s*[^\W\d][\w ]*", a) for a in p.split(","))
                        for p in re.findall(rf"\b{ad}\(([^)\n]*)\)", belge))]
    vm.denetle("her çekirdek işlevinin imzası belgede", not eksik, str(eksik))


def ses(vm):
    vm.case("Play hatalı", 'Play("4qAX");', "4. karakter anlaşılmadı: 'X'")
    # Müzik kabuğu bekletmez; program bitince de sürer.
    vm.case("Play", 'Tempo(120); Play("4hA5C4qRhE"); "calan %d\\n", Playing;', "calan 1")
    vm.case("PlayWait", 'PlayWait; "calan %d\\n", Playing;', "calan 0")
    # Efekt müziğin önüne geçer, müzik kaldığı yerden değil ilerlemiş olarak döner.
    vm.case("efekt", 'Play("3wA"); Sleep(500); Sweep(1500,1500,400); PlayWait;')
    vm.case("Snd", "Snd(700); Sleep(400);")
    vm.case("Mute", 'Mute(1); Play("6qA"); PlayWait; Mute(0);')
    vm.case("PlayStop", 'Play("7wAAAA"); PlayStop; "calan %d\\n", Playing;', "calan 0")
    vm.case("örnek müzik", '#include "Muzik.HC"', "Çalıyor", no=["error"])
    vm.case("durdur", "PlayStop; Coin; Sleep(400);")
    got = vm.tones()
    want = [440, 523, 330, 220, 1500, 220, 700]  # QEMU sessizliği kaydetmez
    it = iter(got)
    ok = all(any(abs(h - w) <= max(4, w * 0.02) for h, _ in it) for w in want)
    ok &= not any(1700 < h < 1820 or 3400 < h for h, _ in got)  # susturulan ve durdurulan
    ok &= any(abs(h - 1319) < 27 for h, _ in got)  # Coin'in ikinci sesi
    ok &= any(abs(h - 440) < 9 and 860 <= ms <= 940 for h, ms in got)  # 1000 ms, onda biri sessiz
    vm.fails += not ok
    vm.say(f"{'tamam ' if ok else 'HATA  '} hoparlör kaydı {got if not ok else ''}")


def linux(*cmd, girdi=None, cwd=None):
    """Linux tarafı araçları; uzun Türkçe adlar için mtools UTF-8 yerel ayar ister."""
    return subprocess.run(cmd, input=girdi, cwd=cwd, capture_output=True, encoding="utf-8", errors="replace",
                          env={**os.environ, "LC_ALL": "C.UTF-8"}, timeout=60)


def yeni_disk(img, *mb, ad_sor=False):
    r = linux(str(ROOT / "tools/disk.sh"), str(img), *mb)
    assert r.returncode == 0, f"disk.sh: {r.stderr}"
    if not ad_sor:  # ad sorulmuş sayılır; yoksa ilk açılış istemden önce adı bekler
        linux("mcopy", "-i", f"{img}@@1M", "-", "::Kullanici.txt", girdi="")
    return f"{img}@@1M"  # mtools: bölüm 1 MiB'ta başlar


def ozet(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def fsck(r, name, img):
    # fsck.fat konum almaz; bölüm ayrı dosyaya kopyalanır.
    bolum = img.with_suffix(".bolum")
    linux("dd", f"if={img}", f"of={bolum}", "bs=1M", "skip=1", "conv=sparse")
    c = linux("fsck.fat", "-n", str(bolum))
    bolum.unlink()
    r.denetle(name, c.returncode == 0, c.stdout + c.stderr)


def icerik(r, part, yol, want):
    c = linux("mcopy", "-i", part, f"::{yol}", "-")
    r.denetle(f"Linux okuyor: {yol}", c.returncode == 0 and c.stdout == want,
              f"beklenen {want!r}, gelen {c.stdout!r} {c.stderr.strip()}")


@contextlib.contextmanager
def makine(r, name, *diskler, ek=(), dene=1, **kw):
    """Grubun içinde bir açılış; hatası gruba yazılır, sonraki senaryo yine çalışır.
    `dene`: OVMF, USB'den açarken dört seferde bir çekirdeğe gelmeden takılıyor (systemd-boot ile de)."""
    vm = Vm.__new__(Vm)
    try:
        for kalan in reversed(range(dene)):
            try:
                vm.__init__(name, diskler, ek, **kw)
                break
            except AssertionError:
                if not kalan or "KatharsisOS" in vm.out():
                    raise
                vm.close()
        yield vm
    except Exception as e:
        vm.fails += 1
        vm.say(f"HATA   {type(e).__name__}: {e}")
    finally:
        vm.close()
        r.fails += vm.fails
        r.lines += vm.lines


def kalici(r):
    with tempfile.TemporaryDirectory(prefix="rt-disk-") as d:
        d = pathlib.Path(d)

        # 1) Yaz, kapat, Linux'tan denetle ve dosya ekle, yeniden aç.
        img = d / "home.img"
        part = yeni_disk(img)
        once = ozet(img)
        c = linux(str(ROOT / "tools/disk.sh"), str(img))
        r.denetle("disk.sh var olan imaja dokunmuyor", c.returncode != 0 and ozet(img) == once, c.stdout)
        fsck(r, "yeni imaj fsck", img)
        tr = "İğde çiçeği ışık.txt"
        yok = ["Yazılamadı", "Kopyalanamadı", "Silinemedi", "error"]
        with makine(r, "kalici-yaz", img) as vm:
            vm.case("Write ve Append", 'Write("/Home/a.txt","selam"); Append("/Home/a.txt"," dünya");', no=yok)
            vm.case("MkDir", 'MkDir("/Home/Klasor");', "ans=0")
            vm.case("klasöre yazma", 'Write("/Home/Klasor/ic.txt","iç dosya");', no=yok)
            vm.case("Cp", 'Cp("/Home/a.txt","/Home/Klasor/kopya.txt");', no=yok)
            vm.case("Rm", 'Write("/Home/sil.txt","x"); Rm("/Home/sil.txt");', no=yok)
            vm.case("Türkçe ad", f'Write("/Home/{tr}","ağaç");', no=yok)
            kapat(vm)
        fsck(r, "kapanış sonrası fsck", img)
        for yol, want in (("a.txt", "selam dünya"), ("Klasor/ic.txt", "iç dosya"),
                          ("Klasor/kopya.txt", "selam dünya"), (tr, "ağaç")):
            icerik(r, part, yol, want)
        c = linux("mdir", "-i", part, "-b", "-/", "::")
        r.denetle("silinen dosya diskte yok", c.returncode == 0 and "sil.txt" not in c.stdout, c.stdout + c.stderr)
        c = linux("mcopy", "-i", part, "-", "::Linux güncesi.txt", girdi="Linux'tan selam: şöğüt")
        r.denetle("Linux'tan dosya ekleme", c.returncode == 0, c.stderr)
        with makine(r, "kalici-oku", img) as vm:
            vm.case("Ls", 'Ls("/Home");', "Klasor", "a.txt", tr, no=["sil.txt"])
            vm.case("a.txt duruyor", 'Type("/Home/a.txt");', "selam dünya\n")
            vm.case("klasör duruyor", 'Type("/Home/Klasor/ic.txt");', "iç dosya\n")
            vm.case("kopya duruyor", 'Type("/Home/Klasor/kopya.txt");', "selam dünya\n")
            vm.case("Türkçe adlı duruyor", f'Type("/Home/{tr}");', "ağaç\n")
            vm.case("silinen yok", 'Type("/Home/sil.txt");', "Dosya yok")
            vm.case("Linux'un dosyası", 'Type("/Home/Linux güncesi.txt");', "Linux'tan selam: şöğüt\n")
            kapat(vm)
        fsck(r, "ikinci kapanış sonrası fsck", img)

        # 2) Komut isteme döner dönmez makine öldürülür; dosya diskte olmalı. Disk bu kez GPT'li,
        #    önünde de başka etiketli bir bölüm var.
        img = d / "oldur.img"
        with open(img, "wb") as f:
            f.truncate(200 << 20)
        c = linux("sfdisk", "-q", str(img), girdi="label: gpt\nstart=2048,size=80M\nstart=167936,size=80M\n")
        assert c.returncode == 0, c.stderr
        for bas, ad in ((2048, "BASKA"), (167936, "ATHENAOS")):
            c = linux("mkfs.fat", "-F32", "-n", ad, "--offset", str(bas), str(img), "81920")
            assert c.returncode == 0, c.stderr
        part = f"{img}@@82M"
        assert linux("mcopy", "-i", f"{part}", "-", "::Kullanici.txt", girdi="").returncode == 0  # ad sorulmasın
        with makine(r, "kalici-oldur", img) as vm:
            vm.case("öldürmeden önce Write", 'Write("/Home/ani.txt","hemen");', no=["Yazılamadı", "error"])
            vm.case("SysOpen ile yazma", 'I64 fd=SysOpen("/Home/fd.txt",1); SysWrite(fd,"tanıtıcı",11); SysClose(fd);', no=["error"])
            vm.q.kill()
            vm.q.wait()
        icerik(r, part, "ani.txt", "hemen")
        icerik(r, part, "fd.txt", "tanıtıcı")
        c = linux("mdir", "-i", f"{img}@@1M", "-b", "::")
        r.denetle("GPT'deki öteki bölüm boş kaldı", "txt" not in c.stdout, c.stdout)

        # 3) Etiketi başka olan FAT32 diske tek bayt yazılmamalı.
        img = d / "baska.img"
        part = yeni_disk(img, "64")
        for cmd in (("mlabel", "-i", part, "::ATHENAOS2"), ("mcopy", "-i", part, "-", "::benim.txt")):
            c = linux(*cmd, girdi="dokunma")
            assert c.returncode == 0, f"{cmd[0]}: {c.stderr}"
        with open(img, "rb") as f:
            f.seek((1 << 20) + 71)  # BPB'deki birim etiketi
            assert f.read(11) == b"ATHENAOS2  ", "etiket değişmedi"
        once = ozet(img)
        with makine(r, "kalici-baska", img) as vm:
            vm.case("başka diskle Write", 'Write("/Home/n.txt","bir"); Type("/Home/n.txt");', "bir\n")
            vm.case("başka diskin dosyası görünmüyor", 'Type("/Home/benim.txt");', "Dosya yok")
            kapat(vm)
        r.denetle("başka etiketli disk bayt bayt aynı", ozet(img) == once, "imaj değişmiş")


def kurulum(r):
    """tools/kurulum.rb'nin imajı USB bellek olarak açılır: sistem ondan başlar, /Home onda kalır."""
    arac = ["ruby", str(ROOT / "tools/kurulum.rb")]
    efi = ROOT / "target/x86_64-unknown-uefi/release/katharsisos.efi"

    def calistir(name, *args):
        c = linux(*arac, *args)
        r.denetle(name, c.returncode == 0, c.stdout + c.stderr)

    with tempfile.TemporaryDirectory(prefix="rt-kurulum-") as d:
        d = pathlib.Path(d)
        img, koy, al = d / "bellek.img", d / "koy", d / "al"
        # Kısa Türkçe adlar: mtools'un bozduğu, aracın korumak zorunda olduğu adlar.
        dosyalar = {"ş.txt": "kısa ad", "ışık": "noktasız", "Klasör/İğde çiçeği.txt": "ağaç"}
        for ad, metin in dosyalar.items():
            (koy / ad).parent.mkdir(parents=True, exist_ok=True)
            (koy / ad).write_text(metin, encoding="utf-8")
        calistir("imaj", "imaj", str(img), "--boyut", "256", "--efi", str(efi))
        calistir("geri-yukle", "geri-yukle", str(img), str(koy))

        usb = ["-device", "qemu-xhci,id=x", "-drive", f"if=none,id=s,format=raw,file={img}",
               "-device", "usb-storage,drive=s,bus=x.0,bootindex=0"]
        sor = "boş bırakabilirsin): "  # yeni bellekte ilk açılış adı sorar
        with makine(r, "kurulum-usb", ek=usb, esp=False, dene=5, bekle=sor) as vm:
            vm.check("ad sorusu boş geçilir", lambda: vm.type("\n"), "Kullanıcı'dan", no=["Hoş geldin", "error"])
            vm.case("/Home bellekte", "DskInfo;", "Kalıcı disk: ATHENAOS")
            for ad, metin in dosyalar.items():
                vm.case(f"çekirdek okuyor: {ad}", f'Type("/Home/{ad}");', metin + "\n")
            vm.case("yazma", 'Write("/Home/yeni.txt","bellekte kalır");', no=["Yazılamadı", "error"])
            kapat(vm)
        calistir("denetle", "denetle", str(img))
        calistir("yedekle", "yedekle", str(img), str(al))
        for ad, metin in {**dosyalar, "yeni.txt": "bellekte kalır"}.items():
            yol = al / ad
            r.denetle(f"bellekte: {ad}", yol.is_file() and yol.read_text(encoding="utf-8") == metin, "yok ya da farklı")

        # Şifreli bellek; yanında ATHENAOS etiketli bir "ana SSD" (NVMe) dururken ona dokunulmaz.
        gizli, ssd, parola = d / "gizli.img", d / "ssd.img", "Şifre ığüşöç 1"
        yeni_disk(ssd, "64")
        ssd_once = ozet(ssd)
        c = linux(*arac, "imaj", str(gizli), "--boyut", "256", "--efi", str(efi), "--sifreli", girdi=f"{parola}\n{parola}\n")
        r.denetle("şifreli imaj", c.returncode == 0, c.stdout + c.stderr)
        usb2 = [a.replace(str(img), str(gizli)) for a in usb]
        usb2 += ["-drive", f"if=none,id=nv,format=raw,file={ssd}", "-device", "nvme,drive=nv,serial=ana"]
        with makine(r, "sifreli", ek=usb2, esp=False, dene=5, bekle="Parola: ") as vm:
            vm.shot("p1-parola")
            vm.type("yanlış parola\n")
            vm.wait("parola yanlış", 0, 15)
            vm.type("abc")
            tus(vm, "backspace", "backspace", "backspace")
            vm.shot("p2-yanlis")
            t = time.time()
            vm.type(parola + "\n")
            vm.wait("Kalıcı disk: ATHENAOS (şifreli)", 0, 20)
            r.say(f"parola {time.time() - t:.1f} sn")
            vm.wait(sor, 0, 20)
            vm.check("doğru parola, sonra ad", lambda: vm.type("Işıl\n"), "Hoş geldin, Işıl.", no=["RAM"])
            vm.shot("p3-acildi")
            vm.case("şifreliye yazma", 'Write("/Home/sır.txt","CokGizliMetin"); Append("/Demo/Fib.HC","// CokGizliMetin\\n");', no=["Yazılamadı", "error"])
            r.denetle("parola seri çıktıda yok", "ığüş" not in vm.out(), "sızdı")
            kapat(vm)
        with makine(r, "sifreli2", ek=usb2, esp=False, dene=5, bekle="Parola: ") as vm:
            vm.check("yeniden açılış", lambda: vm.type(parola + "\n"), "(şifreli)", t=20)
            vm.case("dosya duruyor", 'Type("/Home/sır.txt"); "fark=%d\\n", SysDiff;', "CokGizliMetin\n", "fark=1\n")
            kapat(vm)
        with makine(r, "sifreli3", ek=usb2, esp=False, dene=5, bekle="Parola: ") as vm:
            vm.check("Esc ile RAM'de", lambda: tus(vm, "esc"), "dosyalar RAM'de")
            vm.case("dosya görünmüyor", 'Type("/Home/sır.txt");', "Dosya yok")
            kapat(vm)
        r.denetle("düz metin bellekte yok", b"CokGizliMetin" not in gizli.read_bytes(), "sızdı")
        r.denetle("ana SSD aynı", ozet(ssd) == ssd_once, "değişmiş")
        c = linux(*arac, "denetle", str(gizli), girdi=f"{parola}\n")
        r.denetle("şifreli denetle", c.returncode == 0, c.stdout + c.stderr)
        c = linux(*arac, "yedekle", str(gizli), str(d / "al2"), girdi=f"{parola}\n")
        r.denetle("şifreli yedek", c.returncode == 0 and (d / "al2/sır.txt").read_text() == "CokGizliMetin", c.stderr)

        # `dene` salt okunur dosyayla da açılmalı ve tek bayt değiştirmemeli.
        once = ozet(img)
        img.chmod(0o444)
        for _ in range(4):  # OVMF takılması, bkz. makine
            with open(d / "dene.log", "w+b") as log:
                q = subprocess.Popen([*arac, "dene", str(img), "--ekransiz"], stdin=subprocess.DEVNULL,
                                     stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
                son = time.time() + (12 if KVM else 180)
                while time.time() < son and q.poll() is None and b"/> " not in (d / "dene.log").read_bytes():
                    time.sleep(0.2)
                with contextlib.suppress(ProcessLookupError):
                    os.killpg(q.pid, signal.SIGTERM)  # yalnız bu başlatılan süreç öbeği
                q.wait(10)
            if b"/> " in (d / "dene.log").read_bytes():
                break
        r.denetle("dene açılıyor", b"/> " in (d / "dene.log").read_bytes(),
                  (d / "dene.log").read_text(errors="replace"))
        r.denetle("dene imajı değiştirmedi", ozet(img) == once, "imaj değişmiş")


def sistem(r):
    """/Home dışındaki değişiklikler, FileReset, bozuk Adam.HC, eski disk ve birden çok disk."""
    yok = ["Yazılamadı", "Silinemedi", "Taşınamadı", "Kopyalanamadı", "error"]
    demo = (ROOT / "disk/Demo/Fib.HC").read_text()
    with tempfile.TemporaryDirectory(prefix="rt-sistem-") as d:
        d = pathlib.Path(d)

        # 1) Yalnız /Home dosyaları olan eski disk; bağlamak hiçbir şey yazmaz.
        img = d / "home.img"
        part = yeni_disk(img)
        assert linux("mlabel", "-i", part, "::RUSTTEMPLE").returncode == 0
        assert linux("mcopy", "-i", part, "-", "::eski.txt", girdi="eski").returncode == 0
        once = ozet(img)
        with makine(r, "sistem-eski", img) as vm:
            vm.case("eski dosya duruyor", 'Type("/Home/eski.txt"); "fark=%d\\n", SysDiff;', "eski\n", "fark=0\n")
            kapat(vm)
        r.denetle("değişiklik yoksa disk aynı", ozet(img) == once, "imaj değişmiş")

        # 2) Değiştir, sil, taşı, yeni klasör; Linux'tan denetle.
        assert linux("mlabel", "-i", part, "::KATHARSISOS").returncode == 0  # yeni ad da tanınır
        with makine(r, "sistem-yaz", img) as vm:
            vm.case("değiştir", 'Append("/demo/fib.hc","// benim\\n");', no=yok)
            vm.case("sil", 'Rm("/Doc/Terry.DD");', no=yok)
            vm.case("taşı", 'Mv("/Lib","/Kitap");', no=yok)
            vm.case("yeni klasör", 'MkDir("/Yeni"); Write("/Yeni/a.txt","ağaç");', no=yok)
            vm.case("ayrılmış ad", '"r=%d\\n", MkDir("/Home/sistem");', "r=-1\n")
            vm.case("fark", '"fark=%d\\n", SysDiff;', "fark=9\n")
            vm.case("yanlış geri alma", 'FileReset("/Yeni/a.txt");', "sistemle gelen bir yol değil")
            vm.case("boş yol", 'FileReset("");', "sistemle gelen bir yol değil")
            vm.q.kill()
            vm.q.wait()
        fsck(r, "öldürme sonrası fsck", img)
        icerik(r, part, "Sistem/Demo/Fib.HC", demo + "// benim\n")
        icerik(r, part, "Sistem/Yeni/a.txt", "ağaç")
        icerik(r, part, "Sistem/Kitap/Ses.HC", (ROOT / "disk/Lib/Ses.HC").read_text())
        c = linux("mtype", "-i", part, "::Sistem/.athenaos")
        r.denetle("silinenler listesi", c.stdout.split("\n")[1:] == ["/Doc/Terry.DD", "/Lib", "/Lib/Pkg.HC", "/Lib/Rapor.HC", "/Lib/Ses.HC", ""], c.stdout)

        # 3) Yeniden açılış. Lib taşındığı için Adam.HC yüklenemez; kabuk yine çalışır.
        with makine(r, "sistem-oku", img) as vm:
            r.denetle("Adam.HC uyarısı", "FileReset" in vm.out(), vm.out()[-600:])
            vm.case("geri taşı", 'Move("/Kitap","/Lib");', no=yok)
            vm.case("Adam.HC yeniden", '#include "/Adam.HC"', no=["error"])
            vm.case("değişen", 'Type("/Demo/Fib.HC");', "// benim\n")
            vm.case("silinen", 'Type("/Doc/Terry.DD");', "Dosya yok")
            vm.case("yeni", 'Type("/Yeni/a.txt");', "ağaç\n")
            vm.case("Sistem görünmez", 'Ls("/Home");', "eski.txt", no=["Sistem"])
            vm.case("geri al", 'FileReset("/Demo"); FileReset("/doc/terry.dd"); "fark=%d\\n", SysDiff;', "fark=1\n")
            vm.case("Adam.HC bozuldu", 'Write("/Adam.HC","bozuk((");', no=yok)
            kapat(vm)
        c = linux("mdir", "-i", part, "-b", "-/", "::Sistem")
        r.denetle("geri alınanın kopyası kalmaz", "Fib" not in c.stdout and "Kitap" not in c.stdout and "Adam.HC" in c.stdout, c.stdout)

        # 4) Bozuk Adam.HC kilitlemez; F5 ve Ayarlar da çalışır.
        with makine(r, "sistem-bozuk", img) as vm:
            r.denetle("ne yapılacağı yazıyor", 'FileReset("/Adam.HC")' in vm.out(), vm.out()[-600:])
            vm.case("program yaz", 'FileWrite("/Home/p.HC","\\"cali%d\\\\n\\",7*6;",15);', no=["error"])
            bas = len(vm.out())
            vm.type('EdOpen("/Home/p.HC");\n')
            time.sleep(1)
            tus(vm, "f5")
            vm.wait("cali42", bas)
            vm.shot("s1-f5-bozuk-adam")
            tus(vm, "esc")
            time.sleep(0.5)
            tus(vm, "esc")
            time.sleep(0.5)
            vm.case("geri al", 'FileReset("/Adam.HC");', no=["error"])
            vm.case("Adam.HC yeniden", '#include "/Adam.HC"', no=["error"])
            vm.case("komutlar döndü", 'Rm("/Adam.HC");', no=yok)
            kapat(vm)
        with makine(r, "sistem-silinmis", img) as vm:
            r.denetle("silinmiş Adam.HC", 'FileReset("/Adam.HC")' in vm.out(), vm.out()[-600:])
            vm.case("geri al", 'FileReset("/Adam.HC");', no=["error"])
            vm.case("Ayarlar bozuldu", 'FileWrite("/Ayarlar.HC","((",2);', no=["error"])
            bas = len(vm.out())
            vm.type("CfgOpen;\n")
            vm.wait("Bir sistem dosyası", bas)
            tus(vm, "esc")
            time.sleep(0.5)
            vm.case("Ayarlar geri", 'FileReset("/Ayarlar.HC"); "fark=%d\\n", SysDiff;', "fark=1\n")
            kapat(vm)

        # 5) Sürüm güncellemesi: eski sürümden kalan kopya, silinmiş ama artık olmayan dosya,
        #    yeni sürümde klasör olan yolda kullanıcının dosyası.
        assert linux("mdeltree", "-i", part, "::Sistem").returncode == 0
        assert linux("mmd", "-i", part, "::Sistem", "::Sistem/Demo", "::Sistem/doc").returncode == 0
        for yol, veri in ((".athenaos", "not\n/Eski.HC\n/Demo\n/Doc/Ses.DD\n"), ("Demo/Fib.HC", "eskisi"), ("doc/Kabuk.DD", "benimki"), ("Lib", "dosya")):
            c = linux("mcopy", "-i", part, "-", f"::Sistem/{yol}", girdi=veri)
            assert c.returncode == 0, c.stderr
        with makine(r, "sistem-guncel", img) as vm:
            vm.case("kullanıcınınki kalır", '"%s %s %s\\n", FileRead("/Demo/Fib.HC"), FileRead("/Doc/Kabuk.DD"), FileRead("/Lib");', "eskisi benimki dosya\n")
            vm.case("değişmeyen yenilenir, silinen dönmez", '"%d %d %d\\n", FileExists("/Demo/Yilan.HC"), FileExists("/Doc/Home.DD"), FileExists("/Doc/Ses.DD");', "1 1 0\n")
            vm.case("tür çakışması", 'FileReset("/Lib");', "önce onu silin")
            vm.case("çöz", 'Del("/Lib"); FileReset("/Lib");', no=["error"])
            vm.case("Adam.HC yeniden", '#include "/Adam.HC"', no=["error"])
            kapat(vm)
        fsck(r, "güncelleme sonrası fsck", img)

        # 6) Kurulum aracının düzeni (1: ATHENAOS, 2: EFI) ve önünde başka bir ATHENAOS diski.
        usb = d / "usb.img"
        with open(usb, "wb") as f:
            f.truncate(200 << 20)
        c = linux("sfdisk", "-q", str(usb), girdi="label: gpt\nstart=2048,size=80M\nstart=167936,size=80M,type=uefi\n")
        assert c.returncode == 0, c.stderr
        for bas, ad in ((2048, "ATHENAOS"), (167936, "ATHENA_EFI")):
            c = linux("mkfs.fat", "-F32", "-n", ad, "--offset", str(bas), str(usb), "81920")
            assert c.returncode == 0, c.stderr
        efi = ROOT / "target/x86_64-unknown-uefi/release/katharsisos.efi"
        assert linux("mmd", "-i", f"{usb}@@82M", "::EFI", "::EFI/BOOT").returncode == 0
        assert linux("mcopy", "-i", f"{usb}@@82M", str(efi), "::EFI/BOOT/BOOTX64.EFI").returncode == 0
        assert linux("mcopy", "-i", f"{usb}@@1M", "-", "::Kullanici.txt", girdi="").returncode == 0  # ad sorulmasın
        baska = d / "baska.img"
        yeni_disk(baska)
        once = ozet(baska)
        ek = ("-device", "qemu-xhci", "-drive", f"if=none,id=u,format=raw,file={usb}", "-device", "usb-storage,drive=u,bootindex=0")
        with makine(r, "sistem-usb", baska, ek=ek, dene=5) as vm:
            r.denetle("disk seçimi sessiz", "Birden çok" not in vm.out(), vm.out()[-600:])
            vm.case("USB'ye yaz", 'Write("/Demo/usb.txt","usb");', no=yok)
            kapat(vm)
        icerik(r, f"{usb}@@1M", "Sistem/Demo/usb.txt", "usb")
        r.denetle("öteki ATHENAOS diski aynı", ozet(baska) == once, "imaj değişmiş")
        ikinci = d / "ikinci.img"
        yeni_disk(ikinci)
        with makine(r, "sistem-iki", baska, ikinci) as vm:
            r.denetle("belirsiz seçim bildirilir", "Birden çok ATHENAOS" in vm.out(), vm.out()[-600:])


def oyun(vm):
    n = int(os.environ.get("KARE", 600))  # 10 dakika: KARE=36000 GRUP=oyun
    def oyna():
        vm.type(f'I64 YilanOto = {n}; #include "Yilan.HC"\n')
        time.sleep(7)
        vm.shot("6-yilan")
    start = len(vm.out())
    vm.check("yılan kendi kendine", oyna, f"YILAN kare={n} ", t=20 + n / 50, no=["error"])
    m = re.search(r"YILAN kare=(\d+) ms=(\d+) bellek=(-?\d+) puan=(\d+)", vm.out()[start:])
    if m:
        kare, ms, bellek, puan = map(int, m.groups())
        fps = kare * 1000 / ms
        vm.denetle(f"kare hızı {fps:.1f}/sn", fps >= 55, f"{kare} kare {ms} ms")
        vm.denetle(f"bellek artışı {bellek} bayt", bellek < 200 * 1024, "sınır 200 KB")
        vm.denetle(f"yem yeniyor (puan {puan})", puan > 0, "puan 0")
    # F5 ile defalarca çalıştırma: eski tanımlar birikmemeli.
    vm.case("tekrar için hazırlık", 'YilanOto = 1; #include "Yilan.HC"', "YILAN kare=1 ")
    vm.case("ölçüm başı", "I64 m0 = MemUsed;")
    for i in range(4):
        vm.case(f"yeniden include {i + 1}", '#include "Yilan.HC"', "YILAN kare=1 ", no=["error"])
    vm.case("include birikmiyor", '"artan %d\\n", MemUsed - m0 < 200000;', "artan 1")
    vm.case("artış", '"bayt %d\\n", MemUsed - m0;', "bayt ")
    vm.case("sınıf sonraki satırda", "class Q1 { I64 a; };")
    vm.case("sınıf kullanımı", 'Q1 q1; I64 Al(Q1 *q) { return q->a; } q1.a = 7; "a=%d\\n", Al(&q1);', "a=7")
    vm.case("kaçışlı Türkçe harf", '"\\ş\\n";', "ş")


def ppm(vm, name):
    """Ekranın ham hali: (en, boy, RGB baytları)."""
    f = vm.tmp / f"{name}.ppm"
    vm("screendump", filename=str(f))
    for _ in range(100):
        time.sleep(0.05)
        if f.exists() and (b := f.read_bytes()).startswith(b"P6"):
            _, wh, _, px = b.split(b"\n", 3)
            w, h = map(int, wh.split())
            if len(px) == w * h * 3:
                return w, h, px
    raise AssertionError("ekran alınamadı")


def motor(vm):
    vm.case("sprite ve ayna", 'U8 s[4]; s[0]=1; s[1]=2; s[2]=255; s[3]=4; GrSprite(10,10,2,2,s,0); GrSprite(20,10,2,2,s,1); GrSprite(30,10,2,2,s,2); '
            '"%d %d %d %d|%d %d|%d %d\\n", GrPeek(10,10),GrPeek(11,10),GrPeek(10,11),GrPeek(11,11),GrPeek(20,10),GrPeek(21,10),GrPeek(30,10),GrPeek(31,11);',
            "1 2 -1 4|2 1|-1 2")
    vm.case("kenarda kırpma", 'GrCls; GrSprite(-1,-1,2,2,s,0); GrSprite(639,479,2,2,s,0); GrSprite(1<<63,5,2,2,s,3); GrSprite((1<<63)-1,5,2,2,s,3); "%d %d %d\\n", GrPeek(0,0),GrPeek(639,479),GrPeek(640,0);', "4 1 -1")
    vm.case("bozuk gösterici", "GrSprite(0,0,640,480,s,0);", "error")
    vm.case("NULL gösterici", "GrSprite(0,0,2,2,NULL,0);", "error")
    vm.case("bozuk boy", "GrSprite(0,0,0,2,s,0);", "genişlik 1-640")
    vm.case("doldurma", 'GrCls; GrRect(100,100,50,50,3); GrFill(0,0,9); "%d %d %d\\n", GrPeek(639,479),GrPeek(120,120),GrPeek(149,99); GrFill(120,120,5); "%d %d\\n", GrPeek(120,120),GrPeek(1<<62,-9);',
            "9 3 9\n", "5 -1")
    vm.case("kaydırma", 'GrCls; GrPlot(5,5,7); GrScroll(3,-2); "%d %d ", GrPeek(8,3),GrPeek(5,5); GrScroll(1<<63,0); "%d\\n", GrPeek(8,3);', "7 -1 -1")

    def tuslar():
        vm.type('while(KeyEvent); while(KeyScan); Sleep(1500); I64 e; while(e=KeyEvent) "[%d]",e; while(KeyScan);\n')
        time.sleep(0.4)
        olay = lambda down: vm("input-send-event", events=[{"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": "up"}}}])
        for down in (True, True, True, False):  # basılı tutma yinelemesi tek basma sayılır
            olay(down)
            time.sleep(0.05)
        vm.key("a")
    vm.check("basma ve bırakma olayları", tuslar, "[200][456][30][286]")

    # Parça parça güncellenen ekran, baştan çizilenle aynı olmalı.
    vm.case("çizim hazırlığı", "U0 Rs(){I64 i; for(i=0;i<400;i++){GrRect(Rand%640,Rand%480,Rand%60,Rand%40,Rand%17); GrLine(Rand%640,Rand%480,Rand%640,Rand%480,Rand%16); if(i%9==0) GrFlip; if(i%50==0) GrScroll(3,-5);} GrFlip;}")
    vm.case("yedek", "U8 *yd=MAlloc(307200); U0 Yd(){I64 x,y; for(y=0;y<480;y++) for(x=0;x<640;x++) yd[y*640+x]=GrPeek(x,y);}")
    start = len(vm.out())
    vm.type('GrCls; Rs; Yd; "HAZIR1\\n"; GrFlip; while(!KeyScan); GrRect(0,0,640,480,0); GrFlip; GrRect(0,0,640,480,15); GrFlip; GrCls; GrFlip; GrSprite(0,0,640,480,yd,0); GrFlip; "HAZIR2\\n"; while(!KeyScan);\n')
    vm.wait("HAZIR1\n", start, 20)
    time.sleep(0.3)
    w, h, a = ppm(vm, "a")
    vm.key("spc")
    vm.wait("HAZIR2\n", start, 20)
    time.sleep(0.3)
    _, _, b = ppm(vm, "b")
    vm.key("spc")
    vm.shot("7-motor")
    k = min(w // 640, h // 480)
    ust = (h - 480 * k) // 2 + 8 * k  # durum satırındaki saat değişir
    fark = [(i // 3 % w, i // 3 // w) for i in range(ust * w * 3, len(a), 3) if a[i:i + 3] != b[i:i + 3]]
    xs, ys = [x for x, _ in fark] or [0], [y for _, y in fark] or [0]
    vm.denetle("parçalı çizim tam çizimle aynı", max(xs) - min(xs) < 8 * k and max(ys) - min(ys) < 8 * k,  # yalnız imleç yanıp sönebilir
               f"{len(fark)} piksel, x {min(xs)}-{max(xs)} y {min(ys)}-{max(ys)}")
    vm.case("temizlik", "GrCls;")

    def gosteri():
        vm.type('#include "Sprite.HC"\n')
        time.sleep(1.5)
        vm.shot("8-sprite")
        vm.type(" ")
    vm.check("sprite gösterisi", gosteri, no=["error"])


def adim(m, name, act, *want, no=(), t=8):
    """act'i yapar; beklenenler seri çıktıda görünmeli. `Vm.check`ten farkı istem beklememesi."""
    start = len(m.out())
    try:
        act()
        for w in want:
            m.wait(w, start, t)
        for w in no:
            assert w not in m.out()[start:], f"olmamalıydı: {w!r}"
        m.say(f"tamam  {name}")
    except AssertionError as e:
        m.fails += 1
        m.shot(f"hata-{m.name}-{m.fails}")
        m.say(f"HATA   {name}: {e}")


def editor(vm):
    # Editör kendi penceresindedir; ilerleme "[Ed] ..." satırlarından izlenir.
    def bas(*tuslar):
        for t in tuslar:
            vm.key(*t.split("-"))

    def f5(name, *want, donus, no=()):
        adim(vm, name, lambda: bas("f5"), *want, "bir tuşa bas]", f"[Ed] {donus}", no=no)
        bas("spc")  # çalıştırma penceresi kapanır, odak editöre döner
        time.sleep(0.1)

    def cik(name, *tuslar):
        """Editörü kapatır; kabuk kaldığı yerde olmalı."""
        bas(*tuslar)
        vm.case(name, '"kabuk\\n";', "kabuk\n")

    oyun = 'Ed("/Home/Oyun.HC");\n'
    adim(vm, "yeni dosya", lambda: vm.type(oyun), "[Ed] Yeni dosya")

    def yaz():
        # Girintiyi ve `}` hizasını editör koyar.
        vm.type("// Türkçe açıklama: ığüşöç\nI64 Kare(I64 x)\n{\nreturn x * y;\n}\n")
        vm.type('"kare %d\\n", Kare(7);\n')
        bas("ctrl-s")
    adim(vm, "yazma ve kaydetme", yaz, "[Ed] Kaydedildi: 7 satır")
    f5("F5 hatayı gösteriyor", "undefined", "return x * y;", donus="4:14 undefined", no=["Terry"])
    vm.shot("6-editor")
    # İmleç `y`nin üstünde: silip doğrusunu yazmak yeterli olmalı.
    adim(vm, "hata yerinde düzeltme", lambda: (bas("delete"), vm.type("x"), bas("ctrl-s")), "[Ed] Kaydedildi")
    f5("F5 çalıştırıyor", "kare 49\n", donus="Program bitti", no=["error"])
    f5("F5 ikinci kez", "kare 49\n", donus="Program bitti", no=["error"])

    def ara():
        bas("ctrl-home", "ctrl-f")
        vm.type("AÇIKLAMA\nnot")
        bas("ctrl-s")
    adim(vm, "Türkçe arama", ara, "[Ed] Kaydedildi")
    adim(vm, "bulunamayan", lambda: (bas("ctrl-f"), vm.type("yokki\n")), "[Ed] Bulunamadı")

    def geri():
        vm.type("silinecek")
        bas("ctrl-z", "ctrl-g")
        vm.type("6\n")
        bas("shift-end", "ctrl-c", "end", "ret", "ctrl-v", "ctrl-s")
    adim(vm, "geri alma, satıra gitme, kopyalama", geri, "[Ed] Kaydedildi: 8 satır")
    cik("Esc kabuğa döner", "esc")
    vm.case("kabuktan okuma", 'Type("/Home/Oyun.HC");',
            "// Türkçe not: ığüşöç\nI64 Kare(I64 x)\n{\n  return x * x;\n}\n"
            '"kare %d\\n", Kare(7);\n"kare %d\\n", Kare(7);\n', no=["silinecek"])
    vm.case("kabuk oturumu ayrı", "I64 Kare = 5;", no=["error"])

    vm.case("bellek ölçüsü", "I64 m0=MemUsed;", no=["error"])
    vm.type(oyun)
    for _ in range(10):
        start = len(vm.out())
        bas("f5")
        vm.wait("bir tuşa bas]", start)
        vm.wait("[Ed] Program bitti", start)
        bas("spc")
        time.sleep(0.1)
    cik("on kez F5", "esc")
    vm.case("F5 bellek biriktirmiyor", '"artan %d KB\\n", (MemUsed-m0)/1024; "%d\\n", MemUsed-m0<500000;', "\n1\n")

    # İçe alınan dosyadaki hata o dosyanın adıyla bildirilir, imleç oynamaz.
    vm.case("bozuk ek dosya", 'Write("/Home/Ek.HC","I64 Ek()\\n{\\n  return yok;\\n}\\n");', no=["error"])
    adim(vm, "ikinci dosya", lambda: vm.type('Ed("Ana.HC");\n'), "[Ed] Yeni dosya")
    vm.type('#include "Ek.HC"\nEk;\n')
    f5("içe alınan dosyada hata", "undefined", donus="/Home/Ek.HC:3 undefined")

    # Takılan program ve ekrana çizen program editörü bozmaz.
    vm.type("GrRect(0,0,640,480,4); while(1);")
    def kes():
        bas("ctrl-home", "shift-down", "shift-down", "delete", "f5")
        time.sleep(1)
        vm.key("ctrl", "alt", "c")
    adim(vm, "takılan program kesiliyor", kes, "[Ed] 1:30 interrupted", "bir tuşa bas]")
    bas("spc")
    time.sleep(0.1)

    # Kaydetmeden çıkış: vazgeç, sonra at.
    adim(vm, "çıkışta vazgeçme", lambda: (vm.type("zzz"), bas("esc", "v", "ctrl-z", "ctrl-s")), "[Ed] Kaydedildi")
    vm.type("zzz")
    cik("çıkışta atma", "esc", "a")
    vm.case("atılan yazılmadı", 'Type("/Home/Ana.HC");', "while(1);\n", no=["zzz"])

    def fare():
        vm.type(oyun)
        time.sleep(0.3)
        # İmleç (320,240)'ta başlar; 1. metin satırının 4. sütununa götürülür.
        for dx, dy in ((-200, -200), (-80, -12)):
            vm("input-send-event", events=[{"type": "rel", "data": {"axis": "x", "value": dx}},
                                           {"type": "rel", "data": {"axis": "y", "value": dy}}])
            time.sleep(0.05)
        for down in (True, False):
            vm("input-send-event", events=[{"type": "btn", "data": {"down": down, "button": "left"}}])
            time.sleep(0.1)
        vm.type("F")
        bas("ctrl-s", "esc")
    adim(vm, "fareyle imleç", fare, "[Ed] Kaydedildi")
    vm.case("fareyle konan harf", 'Type("/Home/Oyun.HC");', "// TFürkçe not")

    # Bayt bayt koruma: CRLF, son satır sonu yok, yazı tipinde olmayan karakter.
    vm.case("CRLF dosya", 'U8 *q=MAlloc(16); StrCpy(q,"a\\r\\nb...\\r\\nc"); q[4]=0xE2; q[5]=0x86; q[6]=0x92; FileWrite("/Home/crlf.txt",q,10);', no=["error"])
    adim(vm, "CRLF düzenleme", lambda: (vm.type('Ed("/Home/crlf.txt");\n'), time.sleep(0.3), vm.type("x\n"),
                                       bas("ctrl-s", "esc")), "[Ed] Kaydedildi: 4 satır")
    vm.case("CRLF korundu", 'Hex("/Home/crlf.txt");', "0000  78 0D 0A 61 0D 0A 62 E2 86 92 0D 0A 63\n")

    vm.case("olmayan klasör", 'Ed("/Yok/a.HC");', "Ed: Klasör yok: /Yok")
    vm.case("ikili dosya", 'q[0]=0xFF; FileWrite("/Home/i.bin",q,3); Ed("/Home/i.bin");', "Ed: Metin dosyası değil")
    vm.case("klasör açılmaz", 'Ed("/Home");', "Ed: Bu bir klasör")

    # 10.000 satır: sonda yazmak küçük dosyadakinden belirgin yavaş olmamalı.
    vm.case("büyük dosya", 'I64 i; U8 *b=MAlloc(400000); *b=0; U8 *p=b; for(i=0;i<10000;i++) { StrCpy(p,"  x = 1; /* a */\\n"); p+=17; }'
            ' FileWrite("/Home/b.HC",b,170000);', no=["error"], t=30)
    vm.type('Ed("/Home/b.HC");\n')
    time.sleep(0.5)

    def buyuk():
        vm.type("/*")
        bas("ctrl-end")
        vm.type("son satir")
        bas("ctrl-s")
    t0 = time.time()
    adim(vm, "10.000 satırda yazma", buyuk, "[Ed] Kaydedildi: 10001 satır")
    vm.say(f"10.000 satır, 14 tuş: {(time.time() - t0) * 1000:.0f} ms")
    vm.shot("7-editor-buyuk")

    def surukle():
        # Düğme basılı, fare alt kenarda: seçim ekran boyunu (58 satır) aşana kadar kaymalı.
        def dugme(down):
            vm("input-send-event", events=[{"type": "btn", "data": {"down": down, "button": "left"}}])
        bas("ctrl-home")
        dugme(True)
        time.sleep(0.1)
        for _ in range(4):
            vm("input-send-event", events=[{"type": "rel", "data": {"axis": "y", "value": 120}}])
            time.sleep(0.05)
        time.sleep(1.5)
        dugme(False)
        time.sleep(0.1)
        bas("delete", "ctrl-s")
    adim(vm, "kenarda sürükleyince kayıyor", surukle, "[Ed] Kaydedildi: ")
    kalan = int(vm.out().rsplit("[Ed] Kaydedildi: ", 1)[1].split()[0])
    vm.denetle("sürükleme bir ekrandan çok seçti", 5000 < kalan < 10001 - 70, kalan)
    cik("büyük dosyadan çıkış", "esc")
    vm.case("adsız çağrı ve koyu tema", "Color(14,1);", no=["error"])
    adim(vm, "Ed;", lambda: vm.type("Ed;\n"), "[Ed] Yeni dosya")
    # Uzun satır yatay kayar.
    vm.type("// koyu tema\nI64 a = 42;\n" + "0123456789" * 9)
    vm.shot("8-editor-uzun")
    bas("shift-up")
    vm.shot("8-editor-koyu")
    cik("Ed; çıkış", "esc", "a")

    # Disk dolunca kayıt başarısız olur, metin durur; yer açılınca kaydedilir.
    with tempfile.TemporaryDirectory(prefix="rt-editor-") as d:
        img = pathlib.Path(d) / "dolu.img"
        part = yeni_disk(img, "64")
        dolgu = pathlib.Path(d) / "dolgu"
        for boy in (1 << 20, 1 << 16, 1 << 12, 1):  # son küme de dolana kadar
            dolgu.write_bytes(bytes(boy))
            n = 0
            while linux("mcopy", "-i", part, str(dolgu), f"::d{boy}-{n}").returncode == 0:
                n += 1
        with makine(vm, "editor-dolu", img) as m:
            adim(m, "dolu diskte açma", lambda: m.type('Ed("/Home/dolu.txt");\n'), "[Ed] Yeni dosya")
            adim(m, "dolu diske kayıt", lambda: (m.type("kaybolmasin"), m.key("ctrl", "s")), "[Ed] Diske yazılamadı!")
            m.shot("9-editor-dolu")
            adim(m, "metin duruyor, atıp çıkılıyor", lambda: (m.key("esc"), m.key("a"), m.type("1+1\n")), "ans=2")
            adim(m, "yer açıp yeniden kaydetme", lambda: (m.type('Rm("/Home/d1048576-0");\nEd("/Home/dolu.txt");\n'),
                 time.sleep(0.5), m.type("a"), m.key("ctrl", "s")), "[Ed] Kaydedildi")
            m.q.kill()
            m.q.wait()
        icerik(vm, part, "dolu.txt", "akaybolmasin")


def tus(vm, *tuslar):
    for t in tuslar:
        vm.key(*t.split("-"))
    time.sleep(0.15)


def olay(vm, tur, **veri):
    vm("input-send-event", events=[{"type": tur, "data": veri}])
    time.sleep(0.03)


def git(vm, x, y, geri=3):
    """Fareyi ekran pikseline götürür: önce sol üst köşe, sonra adım adım."""
    adimlar = [(-240, -240)] * geri  # 640x480'e üç yeter
    while x or y:
        dx, dy = min(x, 200), min(y, 200)
        adimlar.append((dx, dy))
        x, y = x - dx, y - dy
    for dx, dy in adimlar:
        vm("input-send-event", events=[{"type": "rel", "data": {"axis": "x", "value": dx}},
                                       {"type": "rel", "data": {"axis": "y", "value": dy}}])
        time.sleep(0.02)


def tikla(vm, x, y, *surukle):
    """Sol düğmeye basar, verildiyse `surukle` noktasına kadar götürür, bırakır."""
    git(vm, x, y)
    olay(vm, "btn", down=True, button="left")
    if surukle:
        git(vm, *surukle)
    time.sleep(0.07)  # programlar düğmeye 20-30 ms'de bir bakar; yük altında kısa tıklama kaçar
    olay(vm, "btn", down=False, button="left")
    time.sleep(0.1)


def pencereler(vm):
    """TaskRep'ten [(odakta mı, numara, işlemci ms, yığın KB, ad)]."""
    n = len(vm.out())
    vm.type("TaskRep;\n")
    vm.wait("Pencere\n", n)
    vm.wait("/> ", n + 10)
    satir = re.findall(r"^([* ]) (\d+) +(\d+) +(\d+)KB +\S+ +(.*)$", vm.out()[n:], re.M)
    return [(o == "*", int(no), int(ms), int(kb), ad) for o, no, ms, kb, ad in satir]


def tek_kalsin(vm):
    """Odaktakinden başka bütün pencereleri kapatır."""
    for odak, no, *_ in pencereler(vm):
        if not odak:
            vm.type(f"Kill({no});\n")
    time.sleep(0.2)
    kalan = pencereler(vm)
    vm.denetle("ötekiler kapandı", len(kalan) == 1, kalan)


YENI, SONRA, KAPAT, KES, TAM = "ctrl-alt-t", "alt-tab", "ctrl-alt-x", "ctrl-alt-c", "ctrl-alt-f"
BOY = r'"%d %d\n", WinW, WinH;'


def pencere(vm):
    def yeni(sn):
        """`sn` saniyede seri hatta gelenler."""
        n = len(vm.out())
        time.sleep(sn)
        return vm.out()[n:]

    vm.case("tek pencere bütün ekran", BOY, "640 480\n")
    vm.case("ilk pencerenin değişkeni", "I64 benim = 1;")
    adim(vm, "ikinci uçbirim", lambda: vm.key("ctrl", "alt", "t"), "/> ")
    vm.case("yan yana iç alan", BOY, "304 456\n")
    vm.case("ayrı oturum", "benim", "undefined")
    vm.case("çizim", r'GrRect(0,0,640,480,4); "%d\n", GrPeek(300,300);', "4\n")
    vm.shot("p1-iki")
    tus(vm, SONRA)
    vm.case("odak ilk pencerede", "benim", "ans=1")
    vm.case("ötekinin çizimi görünmüyor", r'"%d\n", GrPeek(300,300);', "-1\n")

    # İki pencere aynı anda hesap yapar; Ctrl+Alt+C yalnız odaktakini keser.
    dongu = 'I64 i; for(i=1;;i++) if(!(i%%200000)) "%s%%d\\n", i/200000;\n'
    vm.type(dongu % "A")
    tus(vm, SONRA)
    vm.type("GrCls;\n" + dongu % "B")
    time.sleep(0.5)
    o = yeni(2)
    a, b = len(re.findall(r"A\d+\n", o)), len(re.findall(r"B\d+\n", o))
    vm.denetle(f"ikisi de ilerliyor (A {a}, B {b})", min(a, b) > 5 and max(a, b) < 2 * min(a, b), o[-300:])
    tus(vm, KES)
    o = yeni(1)
    vm.denetle("yalnız odaktaki program kesildi", re.search(r"A\d", o) and not re.search(r"B\d", o), o[-300:])
    tus(vm, SONRA, KES)
    vm.case("öteki de kesildi", "benim", "ans=1")
    # Kesmeyi yakalayan program da kapanır.
    tus(vm, SONRA)
    vm.type("while(1) { try { while(1); } catch 1; }\n")
    time.sleep(0.2)
    tus(vm, KAPAT)
    kalan = pencereler(vm)
    vm.denetle("takılan pencere kapandı", len(kalan) == 1, kalan)

    # Takılan programın yanında editör ve F5.
    vm.case("Spawn", 'Spawn("while(1);", "Takılan");', "ans=")
    tus(vm, SONRA)
    adim(vm, "editör açılıyor", lambda: vm.type('Ed("Yan.HC");\n'), "[Ed] Yeni dosya", "/> ")

    def yaz():
        vm.type('"yan %d\\n", 6*7;\n')
        vm.key("ctrl", "s")
    adim(vm, "takılan programın yanında yazma", yaz, "[Ed] Kaydedildi: 2 satır", t=2)
    adim(vm, "F5", lambda: vm.key("f5"), "yan 42\n", "[Ed] Program bitti", "bir tuşa bas]", t=3)
    vm.shot("p2-f5")
    tus(vm, "spc")
    # Süren program: editöre dönüp düzeltince F5 aynı pencerede onu keser, yenisini çalıştırır.
    tus(vm, "ctrl-home")
    vm.type("while(1);\n")
    tus(vm, "f5")
    tikla(vm, 100, 20)  # altta kalan uçbirimin görünen şeridi
    kalan = [w[4] for w in pencereler(vm)]
    vm.denetle("süren programın penceresi", kalan.count("Program") == 1, kalan)
    vm.shot("p3-suren")

    def duzelt():
        tikla(vm, 500, 300)
        tus(vm, "ctrl-home", "shift-down", "delete", "f5")
    adim(vm, "yeniden F5 eskisini kesiyor", duzelt, "yan 42\n", "[Ed] Program bitti", no=["PANİ"])
    tikla(vm, 100, 20)
    kalan = [w[4] for w in pencereler(vm)]
    vm.denetle("aynı pencere kullanıldı", kalan.count("Program") == 1, kalan)
    tek_kalsin(vm)

    # Kaydedilmemiş editör sorar; aynı dosya ikinci kez açılmaz.
    adim(vm, "ikinci dosya", lambda: vm.type('Ed("Soru.HC");\n'), "[Ed] Yeni dosya", "/> ")
    vm.type("abc")
    tus(vm, KAPAT)
    vm.shot("p4-soru")
    adim(vm, "kapatırken soruyor, vazgeçilince duruyor", lambda: tus(vm, "v", "ctrl-s"), "[Ed] Kaydedildi: 1 satır")
    tus(vm, SONRA)
    adim(vm, "aynı dosya açık pencereye götürüyor", lambda: (vm.type('Ed("/Demo/../Home/Soru.HC");\n'),
         time.sleep(0.2), vm.type("d"), vm.key("ctrl", "s")), "[Ed] Kaydedildi: 1 satır", no=["Yeni dosya"])
    vm.type("e")
    tus(vm, SONRA)
    vm.case("dosya", 'Type("/Home/Soru.HC");', "abcd\n")
    vm.case("kapanış kaydedilmemişi haber veriyor", "ShutDown;", "kaydedilmemiş metin")
    tus(vm, SONRA, KAPAT, "a")
    kalan = pencereler(vm)
    vm.denetle("atınca kapandı", len(kalan) == 1, kalan)

    # Fare. İlk pencere sol yarıda; yenisi sağda: x 320-639, y 8-479.
    tus(vm, YENI)
    git(vm, 400, 200)
    vm.case("fare pencereye göre", r'"%d %d\n", MsX, MsY;', "72 184\n")
    tikla(vm, 400, 12, 240, 12)
    git(vm, 400, 200)
    vm.case("başlıktan taşındı", r'"%d %d\n", MsX, MsY;', "232 184\n")
    tikla(vm, 476, 300, 556, 300)
    vm.case("sağ kenardan büyüdü", BOY, "384 456\n")
    tikla(vm, 164, 476, 100, 236)
    vm.case("sol alt köşeden boyutlandı", BOY, "448 216\n")
    tikla(vm, 556, 236, 0, 0)
    vm.case("en küçük boy", BOY, "112 32\n")
    tikla(vm, 556, 50, 639, 50)  # artık orada kenar yok, bir şey olmamalı
    tus(vm, SONRA)
    tus(vm, SONRA)
    vm.case("boy değişmedi", BOY, "112 32\n")
    vm.shot("p5-kucuk")
    tikla(vm, 40, 460)
    vm.case("tıklama öne alıyor", "benim", "ans=1")
    tus(vm, TAM)
    vm.case("tam pencere", BOY, "640 480\n")
    vm.case("tam pencereden dönüş", r'WinMax(0); "%d\n", WinW;', "304\n")
    tus(vm, SONRA, TAM)
    tikla(vm, 616, 12)
    vm.case("[X] kapatıyor", "benim", "ans=1")
    kalan = pencereler(vm)
    vm.denetle("tek pencere kaldı", len(kalan) == 1, kalan)

    # Odak gidince basılı tuş bırakılır, sonrası yalnız yeni pencereye gider.
    vm.type('I64 k; while(KeyEvent); while(1) { k=KeyEvent; if(k) "[%d]\\n",k; if(MsBtn) "[fare]\\n"; Sleep(5); }\n')
    time.sleep(0.4)
    n = len(vm.out())
    qk = lambda ad, down: olay(vm, "key", down=down, key={"type": "qcode", "data": ad})
    for ad in ("f1", "ctrl", "alt", "t"):
        qk(ad, True)
    time.sleep(0.3)
    for ad in ("t", "alt", "ctrl"):
        qk(ad, False)
    o = vm.out()[n:]
    vm.denetle("odak gidince tuş bırakıldı", "[59]" in o and "[315]" in o and "[20]" not in o, o)
    n = len(vm.out())
    vm.case("basılı tuş yeni pencerede sayılmıyor", r'"kd %d\n", KeyDown(59);', "kd 0\n")
    qk("f1", False)
    tikla(vm, 500, 300)
    o = vm.out()[n:]
    vm.denetle("odaksız program bir şey görmedi", not re.search(r"^\[(\d+|fare)\]", o, re.M), o)
    tikla(vm, 100, 300)
    vm.denetle("tıklanan program fareyi gördü", "[fare]" in vm.out()[n:], vm.out()[n:])
    tus(vm, KES)

    # Müziği yalnız sahibinin Ctrl+Alt+C'si keser.
    vm.case("müzik başladı", 'Play("5wAAAAAAAA");')
    tus(vm, SONRA, KES)
    vm.case("öteki pencerenin müziği sürüyor", r'"calan %d\n", Playing;', "calan 1\n")
    tus(vm, SONRA, KES)
    vm.case("sahibi kesti", r'"calan %d\n", Playing;', "calan 0\n")

    # Hatalı bağımsız değişkenler.
    vm.case("bozuk değerler", r'WinTitle(NULL); WinTitle(5); WinMax(1<<63); "%d%d%d%d\n", Kill(-1), Kill(0), Kill(1<<40), Kill(1<<63);', "\n", no=["error"])
    vm.case("uzun başlık", 'U8 *u=MAlloc(5001); MemSet(u,65,5000); u[5000]=0; WinTitle(u); WinMax(0); Sleep(50); WinTitle("Uçbirim");', no=["error"])
    vm.case("sayıyla açma", "I64 sp=WinOpen(3,NULL); Sleep(100); Kill(sp);", no=["error"])
    vm.case("derin kaynak yığını taşırmıyor", "(" * 300 + "1" + ")" * 300 + ";", "iç içe")
    tek_kalsin(vm)

    # Sınır ve bellek.
    vm.case("en çok 8 pencere", 'I64 w; for(w=0;w<9;w++) Spawn("", "Çok");', "En çok 8 pencere")
    adim(vm, "kısayolla da açılmıyor", lambda: tus(vm, YENI), "[Pencere] En çok 8")
    vm.shot("p6-sekiz")
    tek_kalsin(vm)
    vm.case("aç kapa", 'U0 Ac(I64 n) { I64 i,p; for(i=0;i<n;i++) { p=Spawn("GrPlot(1,1,1); while(1);"); Sleep(40); Kill(p); Sleep(20); } }', no=["error"])
    # Açılan pencere odağı alır; bitince odak geri gelir.
    vm.case("ısınma", "Ac(2); I64 m1=MemUsed;", t=15)
    vm.case("30 aç kapa", r'Ac(30); "artan %d bayt\n", MemUsed-m1; "geri %d\n", MemUsed-m1<100000;', "geri 1\n", t=20)
    vm.say(re.findall(r"artan -?\d+ bayt", vm.out())[-1])
    kalan = pencereler(vm)
    vm.denetle("yalnız ilk pencere kaldı", len(kalan) == 1, kalan)
    adim(vm, "son pencere kapanınca yenisi açılıyor", lambda: (tus(vm, KAPAT), vm.type("2+3\n")), "ans=5")


def pencere2(vm):
    """Solda oyun, sağda kullanılan editör; ikinci turda bir de takılmış program."""
    def yaz(ad, n):
        satir, t0 = 0, time.time()
        while time.time() - t0 < 8:
            vm.type("yazı yazıyorum\n")
            satir += 1
        vm.shot(f"p7-{ad}")
        vm.wait("YILAN kare=600 ", n, 40)
        m = re.search(r"kare=(\d+) ms=(\d+)", vm.out()[n:])
        fps = int(m[1]) * 1000 / int(m[2])
        vm.denetle(f"{ad}: {fps:.1f} kare/sn, bu sırada {satir} satır yazıldı", fps >= 55, m[0])
        adim(vm, f"{ad}: yazılanlar editörde", lambda: vm.key("ctrl", "s"), f"[Ed] Kaydedildi: {satir + 1} satır")
        tus(vm, "ctrl-a", "delete")

    tus(vm, YENI)
    tikla(vm, 100, 300)
    adim(vm, "editör sağda", lambda: vm.type('Ed("Yaz.txt");\n'), "[Ed] Yeni dosya", "/> ")
    tikla(vm, 500, 20)  # sağda altta kalan uçbirim
    n = len(vm.out())
    vm.type('Spawn("I64 YilanOto=600; #include \\"Yilan.HC\\"");\n')
    time.sleep(0.3)
    tikla(vm, 500, 20)
    tus(vm, KAPAT)
    tikla(vm, 500, 300)
    yaz("oyun ve editör", n)

    tikla(vm, 100, 20)
    vm.type("while(1);\n")
    tus(vm, SONRA)  # en alttaki: oyunun penceresi
    n = len(vm.out())
    vm.type('#include "Yilan.HC"\n')
    tikla(vm, 500, 300)
    yaz("takılan program da varken", n)


def diskler(r):
    """/Home AHCI, NVMe ve USB diskte. Başka etiketli ikinci disk aynı kalmalı."""
    def aygit(tur, img, ad, port):
        surucu = ["-drive", f"if=none,id={ad},format=raw,file={img}", "-device"]
        # q35'in yerleşik AHCI denetleyicisinde her porta bir disk.
        return surucu + [{"ahci": f"ide-hd,drive={ad},bus=ide.{port}", "nvme": f"nvme,drive={ad},serial={ad}",
                          "usb": f"usb-storage,drive={ad},id=u{ad},bus=x.0,port={port + 1}"}[tur]]

    def dene(tur, d):
        img, baska = d / f"{tur}.img", d / f"{tur}-baska.img"
        part = yeni_disk(img)
        c = linux("mlabel", "-i", yeni_disk(baska, "64"), "::BASKA")
        assert c.returncode == 0, c.stderr
        once = ozet(baska)
        # Başka etiketli disk önde: sürücü onu okuyup geçmeli. Açılış diski virtio kalır ve
        # ilk sıradadır (bootindex=0), yoksa OVMF sınama disklerinden açmaya uğraşabiliyor.
        ek = ["-device", "qemu-xhci,id=x"] if tur == "usb" else []
        ek += aygit(tur, baska, "d0", 0) + aygit(tur, img, "d1", 1)
        ek += ["-global", "virtio-blk-pci.bootindex=0"]
        metin = f"{tur} diski: ığüşiöç"
        yok = ["Yazılamadı", "error"]
        with makine(r, f"diskler-{tur}-yaz", ek=ek) as vm:
            vm.case(f"{tur} yazma", f'Write("/Home/d.txt","{metin}");', no=yok)
            # 200 KB: tek komuta sığmayan aktarım.
            vm.case(f"{tur} büyük yazma",
                    'U8 *b=MAlloc(200000); I64 i; for(i=0;i<200000;i++) b[i]=\'a\'+i%23; FileWrite("/Home/b.txt",b,200000);',
                    no=yok)
            kapat(vm)
        fsck(r, f"{tur} fsck", img)
        icerik(r, part, "d.txt", metin)
        icerik(r, part, "b.txt", "".join(chr(97 + i % 23) for i in range(200000)))
        with makine(r, f"diskler-{tur}-oku", ek=ek) as vm:
            vm.case(f"{tur} yeniden açınca", 'Type("/Home/d.txt");', metin + "\n")
            kapat(vm)
        fsck(r, f"{tur} ikinci fsck", img)
        r.denetle(f"{tur}: başka etiketli disk bayt bayt aynı", ozet(baska) == once, "imaj değişmiş")

    def degisen_bellek(d):
        """Açıkken çıkarılan belleğin yerine takılana, etiketi aynı olsa da, yazılmamalı."""
        img, yeni = d / "ilk.img", d / "yeni.img"
        part = yeni_disk(img)
        yeni_disk(yeni)
        once = ozet(yeni)
        ek = ["-device", "qemu-xhci,id=x", *aygit("usb", img, "d0", 0), "-global", "virtio-blk-pci.bootindex=0",
              "-drive", f"if=none,id=d9,format=raw,file={yeni}"]
        with makine(r, "diskler-usb-degisen", ek=ek) as vm:
            vm.case("ilk belleğe yazma", 'Write("/Home/a.txt","bir");', no=["Yazılamadı", "yazılamadı", "error"])
            vm("device_del", id="ud0")
            time.sleep(1)
            vm("device_add", driver="usb-storage", id="u9", drive="d9", bus="x.0", port="1")
            time.sleep(1.5)
            vm.case("çıkarılan belleğe yazma hata verir", 'Write("/Home/b.txt","iki");', "yazılamadı", t=20)
            vm.case("sistem çalışmayı sürdürür", '"%d\\n", 6*7;', "42\n")
        r.denetle("yeni bellek bayt bayt aynı", ozet(yeni) == once, "imaj değişmiş")
        icerik(r, part, "a.txt", "bir")

    with tempfile.TemporaryDirectory(prefix="rt-disk-") as d, concurrent.futures.ThreadPoolExecutor(4) as ex:
        isler = [ex.submit(dene, tur, pathlib.Path(d)) for tur in ("ahci", "nvme", "usb")]
        for i in [*isler, ex.submit(degisen_bellek, pathlib.Path(d))]:
            i.result()


def redsea(r):
    """Gerçek TempleOS diskini okur: TEMPLEOS_ISO=dosya GRUP=redsea. Depoda ISO yok."""
    iso = os.environ.get("TEMPLEOS_ISO")
    if not iso:
        return r.say("atlandı: TEMPLEOS_ISO verilmedi")
    once = ozet(iso)
    with contextlib.closing(Vm("redsea", [f"{iso},readonly=on"])) as vm:
        r.lines, r.fails = vm.lines, vm.fails
        vm.case("dosyalar kopyalanıyor", "RedSea;", "652 dosya /TempleOS", t=30)
        vm.case("sıkıştırılmış kaynak açılıyor", '"%d\\n", StrLen(FileRead("/TempleOS/Kernel/Compress.HC")) > 5000;', "1\n")
        vm.case("bellek", "Mem;", "KB dolu")
        r.fails = vm.fails
    r.denetle("disk değişmedi", ozet(iso) == once, "imaj değişmiş")


def usb(r):
    """USB klavye ve fare. PS/2 denetleyicisi kapalı: basılan her tuş USB'den gelmek zorunda."""
    ps2yok = ["-machine", "i8042=off"]
    hc = ["-device", "qemu-xhci,id=x"]
    kbd, mouse = ["-device", "usb-kbd,id=k,bus=x.0,port=1"], ["-device", "usb-mouse,id=m,bus=x.0,port=2"]

    def yazi(vm, ad):
        vm.case(f"{ad}: yazma", '"ığüşöçİ %d {[]}\\n", 6*7;', "ığüşöçİ 42 {[]}\n")

    def dogrudan():
        with makine(r, "usb-dogrudan", ek=ps2yok + hc + kbd + mouse) as vm:
            yazi(vm, "kök port")
            vm("input-send-event", events=[{"type": "rel", "data": {"axis": a, "value": v}} for a, v in (("x", 40), ("y", -30))])
            vm("input-send-event", events=[{"type": "btn", "data": {"down": True, "button": "left"}}])
            time.sleep(0.2)
            vm.case("fare", '"%d %d %d\\n", MsX, MsY, MsBtn;', "360 210 1\n")
            vm("input-send-event", events=[{"type": "btn", "data": {"down": False, "button": "left"}}])
            time.sleep(0.2)
            vm.case("fare bırakma", '"%d\\n", MsBtn;', "0\n")
            # Basılı tutma: yaklaşık 400 ms sonra saniyede 30 yineleme; bırakınca durmalı.
            def basili():
                ev = lambda d: vm("input-send-event", events=[{"type": "key", "data": {"down": d, "key": {"type": "qcode", "data": "x"}}}])
                vm.type('"n=%d\\n", StrLen("')
                ev(True); time.sleep(1.4); ev(False); time.sleep(0.6)
                vm.type('");\n')
            vm.check("basılı tutma", basili, "\nn=")
            say = int(re.findall(r"\nn=(\d+)", vm.out())[-1])
            vm.denetle("yineleme sayısı", 20 <= say <= 40, say)

    def tak_cikar():
        with makine(r, "usb-tak", ek=ps2yok + hc + kbd) as vm:
            for i in range(3):
                vm("device_del", id="k")
                time.sleep(0.8)
                vm("device_add", driver="usb-kbd", id="k", bus="x.0", port="1")
                time.sleep(1.2)
                yazi(vm, f"tak çıkar {i + 1}")
            # Basılıyken çıkarılan tuş basılı kalmamalı.
            vm("input-send-event", events=[{"type": "key", "data": {"down": True, "key": {"type": "qcode", "data": "shift"}}}])
            time.sleep(0.1)
            vm("device_del", id="k")
            time.sleep(0.8)
            vm("device_add", driver="usb-kbd", id="k", bus="x.0", port="1")
            time.sleep(1.2)
            vm.case("asılı tuş yok", '"%d\\n", KeyDown(0x2A);', "0\n")

    def hub():
        ek = ["-device", "usb-hub,id=h1,bus=x.0,port=1", "-device", "usb-hub,id=h2,bus=x.0,port=1.1",
              "-device", "usb-kbd,id=k,bus=x.0,port=1.1.2", "-device", "usb-mouse,id=m,bus=x.0,port=1.3"]
        with makine(r, "usb-hub", ek=ps2yok + hc + ek) as vm:
            yazi(vm, "iç içe hub")
            vm("device_del", id="k")
            time.sleep(1.5)
            vm("device_add", driver="usb-kbd", id="k", bus="x.0", port="1.2")
            time.sleep(2)
            yazi(vm, "hub'da başka port")

    def ikinci():
        # Klavye ikinci denetleyicide; tablet mutlak konum bildirir.
        ek = ["-device", "qemu-xhci,id=x", "-device", "nec-usb-xhci,id=y",
              "-device", "usb-tablet,bus=x.0", "-device", "usb-kbd,bus=y.0"]
        with makine(r, "usb-ikinci", ek=ps2yok + ek) as vm:
            yazi(vm, "ikinci denetleyici")
            vm("input-send-event", events=[{"type": "abs", "data": {"axis": a, "value": 16384}} for a in "xy"])
            time.sleep(0.2)
            vm.case("tablet", '"%d %d\\n", MsX/10, MsY/10;', "31 23\n")

    with concurrent.futures.ThreadPoolExecutor(4) as ex:
        for f in [ex.submit(f) for f in (dogrudan, tak_cikar, hub, ikinci)]:
            f.result()


def tekerlek(r):
    """Fare tekerleği PS/2 ve USB'den: kabuk, belge, editör, pvim, odaksız pencere."""
    def don(vm, n):
        """n adım; aşağı artı."""
        ad = "wheel-down" if n > 0 else "wheel-up"
        for _ in range(abs(n)):
            for down in (True, False):
                vm("input-send-event", events=[{"type": "btn", "data": {"down": down, "button": ad}}])
            time.sleep(0.03)
        time.sleep(0.25)

    def kare(vm, ad, x0=0, x1=640):
        """Durum çubuğu dışındaki görüntü (saat değişir)."""
        vm.shot(f"tek-{vm.name}-{ad}")
        time.sleep(0.1)
        w, h, px = ppm(vm, "t")
        k = min(w // 640, h // 480)
        ox, oy = (w - 640 * k) // 2, (h - 480 * k) // 2
        return b"".join(px[(y * w + ox + x0 * k) * 3:(y * w + ox + x1 * k) * 3] for y in range(oy + 24 * k, oy + 440 * k))

    def biri(ad, ek):
        alt = Rapor(ad)
        with makine(alt, f"tek-{ad}", ek=ek) as m:
            m.type('while(KeyScan); while(!KeyScan) Sleep(5); "tek=%d\\n", MsWheel;\n')
            time.sleep(0.4)
            don(m, 5); don(m, -2)
            olay(m, "rel", axis="x", value=7)
            m.key("a")
            m.wait("tek=3\n", 0)
            m.say("tamam  MsWheel: 5 aşağı 2 yukarı")
            time.sleep(0.2)
            m.case("hareket bozulmadı", '"%d %d %d\\n", MsX, MsY, MsBtn;', "327 240 0\n")
            m.case("uzun çıktı", 'I64 i; for(i=0;i<150;i++) "satir %d\\n", i;', "satir 149\n")
            alt_ = kare(m, "kabuk-alt")
            don(m, -10)
            ust = kare(m, "kabuk-ust")
            don(m, 40)
            m.denetle("kabuk kayar ve döner", ust != alt_ and kare(m, "kabuk-geri") == alt_)
            for prog, komut in (("belge", 'DocOpen("/Doc/Kabuk.DD");'), ("editor", 'Ed("/Demo/Yilan.HC");')):
                m.type(komut + "\n")
                time.sleep(0.8)
                bas = kare(m, f"{prog}-bas")
                don(m, 4)
                asagi = kare(m, f"{prog}-asagi")
                don(m, -9)
                # Editörde imleç yanıp söner: birkaç kare denenir.
                geri = any(kare(m, f"{prog}-geri") == bas for _ in range(6))
                m.denetle(f"{prog} kayar ve döner", asagi != bas and geri)
                don(m, 500 if prog == "belge" else 60)
                m.shot(f"tek-{m.name}-{prog}-son")
                if prog == "editor":  # tuş, görünümü imlece döndürür
                    tus(m, "right", "left")
                    m.denetle("editör tuşla imlece döner", any(kare(m, "editor-tus") == bas for _ in range(6)))
                m.key("ctrl", "alt", "x")
                time.sleep(0.4)
            # Odak solda, fare sağdaki pencerenin üstünde: yalnız sağdaki kayar.
            m.type('Spawn("for(I64 i=0;i<150;i++) \\"sag %d\\\\n\\", i;","sag");\n')
            time.sleep(1)
            m.key("alt", "tab")
            git(m, 480, 200)
            sol, sag = kare(m, "iki-sol", 0, 316), kare(m, "iki-sag", 330, 470)
            don(m, -8)
            m.denetle("fare altındaki pencere kayar", kare(m, "iki-sag2", 330, 470) != sag)
            m.denetle("odaktaki yerinde", any(kare(m, "iki-sol2", 0, 316) == sol for _ in range(6)))
        return alt

    def programlar(_):
        alt = Rapor("programlar")
        with makine(alt, "tek-prog") as m:
            for prog, komut, cik in (("pvim", "pvim /Demo/Yilan.HC", ":q\n"),):
                m.type(komut + "\n")
                time.sleep(3)
                bas = kare(m, f"{prog}-bas")
                don(m, 2)
                asagi = kare(m, f"{prog}-asagi")
                don(m, -5)
                geri = kare(m, f"{prog}-geri")
                m.denetle(f"{prog} kayar", asagi != bas, "görüntü değişmedi")
                m.denetle(f"{prog} başa döner", asagi != geri)
                m.type(cik)
                time.sleep(0.6)
                m.case(f"{prog} kapandı", "6*7", "ans=42")
        return alt

    usbli = ["-machine", "i8042=off", "-device", "qemu-xhci,id=x", "-device", "usb-kbd,bus=x.0", "-device", "usb-mouse,bus=x.0"]
    with concurrent.futures.ThreadPoolExecutor(3) as ex:
        isler = [ex.submit(biri, "ps2", ()), ex.submit(biri, "usb", usbli), ex.submit(programlar, 0)]
        for m in [i.result() for i in isler]:
            r.fails += m.fails
            r.lines += m.lines


def acilis(vm):
    pass


def hda_kaydi(dosya):
    """Kart kaydında tepe genlik ve düz 1000 Hz bölümündeki bozuk (48 örnek sürmeyen) evre sayısı."""
    a = array.array("h", dosya.read_bytes()[44:])[::2]
    up = [j for j in range(1, len(a)) if a[j - 1] <= 0 < a[j]]
    boy = [y - x for x, y in zip(up, up[1:])]
    bin_ = [i for i, p in enumerate(boy) if p == 48]
    bozuk = sum(p != 48 for p in boy[bin_[0]:bin_[-1]]) if bin_ else -1
    return max(map(abs, a), default=0), len(bin_), bozuk


def hda(vm):
    # Kartsız makine: sürücü susar, hoparlör çalışır.
    vm.case("kartsız", "Snd(440); Sleep(300); Snd(0);")
    vm.denetle("kartsız seri çıktı", "hda:" not in vm.out(), vm.out())
    got = vm.tones()
    vm.denetle("kartsız hoparlör", any(abs(h - 440) < 9 for h, _ in got), got)
    kartlar = {
        "ich6": ["-device", "intel-hda", "-device", "hda-duplex,audiodev=kart"],
        # İlk denetleyicide codec yok: sıradakine geçilmeli.
        "ich9": ["-device", "intel-hda", "-device", "ich9-intel-hda,id=k",
                 "-device", "hda-output,bus=k.0,audiodev=kart"],
    }
    for ad, ek in kartlar.items():
        with tempfile.TemporaryDirectory(prefix="rt-hda-") as d:
            d = pathlib.Path(d)
            m = Vm.__new__(Vm)
            try:
                m.__init__(f"hda-{ad}", ek=["-audiodev", f"wav,id=kart,path={d}/ses.wav,out.frequency=48000", *ek])
                m.denetle("kart hazır", re.search(r"hda: .* hazır, 1 çıkış", m.out()), m.out())
                if ad == "ich9":
                    m.denetle("codec'siz denetleyici geçildi", "kullanılabilir çıkış yok" in m.out(), m.out())
                m.case("Play", 'Tempo(120); Play("4hA5C4qRhE"); PlayWait;')
                m.case("Snd", "Snd(1000); Sleep(600); Snd(2000); Sleep(400); Snd(0); Sleep(200);")
                m.case("yarım düzey", 'CfgSet("duzey",50); Snd(1500); Sleep(500); Snd(0); Sleep(200); CfgSet("duzey",100);')
                asil, m.tmp = m.tmp, d  # tones() kartın kaydını okusun
                got = m.tones()
                m.tmp = asil
                sesli = [(h, ms) for h, ms in got if h]
                want = [(440, 900), (523, 900), (330, 900), (1000, 600), (2000, 400), (1500, 500)]
                ok = len(sesli) == len(want) and all(
                    abs(h - w) <= w * 0.01 and abs(ms - t) <= 60 for (h, ms), (w, t) in zip(sesli, want))
                m.denetle("perde ve süre", ok, got)
                tepe, evre, bozuk = hda_kaydi(d / "ses.wav")
                m.denetle("genlik tam ölçeğin dörtte biri", 7500 <= tepe <= 8300, tepe)
                ham = array.array("h", (d / "ses.wav").read_bytes()[44:])
                yarim = round(max(guc(ham[::2], 1500)))  # kare dalganın temel bileşeni genliğin 4/π katıdır
                m.denetle("yarım düzey dörtte bir genlik", 2200 <= yarim <= 2800, yarim)
                m.denetle("kesintisiz dalga", evre > 500 and bozuk <= 2, f"{evre} evre, {bozuk} bozuk")
                m.say(f"kayıt {sesli}, tepe {tepe}, 1000 Hz: {evre} evre, {bozuk} bozuk")
            except Exception as e:
                m.fails += 1
                m.say(f"HATA   {type(e).__name__}: {e}")
            finally:
                m.close()
            vm.fails += m.fails
            vm.lines += m.lines


def pil(r):
    """Pil: sahte bir ACPI tablosundan. İlk okumada doluyor, sonra azalmış; üst çubuk, Ayarlar, rapor, uyarı."""
    ek = ["-acpitable", f"file={ROOT}/crates/pil/tests/tablo/qemu.aml"]
    with makine(r, "pil", ek=ek) as vm:
        vm.case("doluyor", '"p=%d %d %d <%s>\\n", PilGet(0), PilGet(1), PilGet(7), PilMsg;', "p=83 2 1 <%83, doluyor>\n")
        tikla(vm, 512, 3)
        time.sleep(1)
        vm.shot("p1-ana")
        tus(vm, "left")
        time.sleep(0.3)
        vm.shot("p2-sistem")
        tus(vm, "esc", "esc")
        vm.case("azaldı", 'while (PilGet(0) != 9) Sleep(100); "p=%d dk=%d <%s> %d\\n", PilGet(1), PilGet(2), PilMsg, PilGet(99);', "p=1 dk=38 <%9, boşalıyor> -1\n", t=20)
        vm.shot("p3-uyari")
        vm.case("raporda", "rapor", "Pil           %9, boşalıyor, 3 / 42 Wh (yeniyken 48)\n", no=["error"], t=15)
        time.sleep(4)
        vm.shot("p4-cubuk")


def paylasim(r):
    """paylas: telefonun yerine Python; indirme, gönderme, kod, klasör dışına çıkma, yarım ve büyük dosya."""
    import http.client
    import urllib.parse
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        kapi = s.getsockname()[1]

    def iste(yol, govde=None, t=20):
        b = http.client.HTTPConnection("127.0.0.1", kapi, timeout=t)
        try:
            b.request("GET" if govde is None else "POST", yol, body=govde)
            y = b.getresponse()
            return y.status, y.read(), dict(y.getheaders())
        finally:
            b.close()

    def bak(ad, ok, ayrinti=""):
        r.denetle(ad, ok, str(ayrinti)[:300])

    ek = ("-netdev", f"user,id=ag,hostfwd=tcp:127.0.0.1:{kapi}-:8080", "-device", "virtio-net-pci,netdev=ag,romfile=")
    with makine(r, "paylas", ek=ek) as vm:
        vm.case("hazırlık", 'NewDir("/Home/Pay"); NewDir("/Home/Pay/Alt"); Write("/Home/Pay/şarkı 1.txt", "merhaba"); Write("/Home/Pay/Alt/ic.txt", "iç"); Write("/Home/gizli.txt", "x"); Write("/Home/Pay/WifiAglar2.txt", "y");')
        vm.case("büyük dosya", 'U8 *bb = MAlloc(3000000); I64 bi; for (bi = 0; bi < 3000000; bi++) bb[bi] = bi * 7 + bi / 251; "%d\\n", FileWrite("/Home/Pay/buyuk.bin", bb, 3000000); Free(bb);', "3000000\n", t=40)
        vm.case("olmayan yol", '"<%s>\\n", ShareOpen("/Home/yok");', "<Dosya ya da klasör yok: /Home/yok>\n")
        vm.case("açılıyor", '"<%s>\\n", ShareOpen("/Home/Pay");', "<>\n", t=15)
        vm.case("ikincisi olmaz", '"<%s>\\n", ShareOpen("/Home");', "<Başka bir pencerede paylaşım açık")
        vm.case("adres", 'while (ShareGet(0) == 1) Sleep(50); "%d %s qr=%d %d\\n", ShareGet(0), ShareStr(0), ShareQr(-1, 0) > 20, ShareQr(0, 0);', "2 http://10.0.2.15:8080 qr=1 1\n", t=20)
        n = len(vm.out())
        vm.case("kod", '"kod=%s.\\n", ShareStr(1);', "kod=")
        kod = re.search(r"kod=(\d{6})\.\r?\n", vm.out()[n:]).group(1)
        d, g, _ = iste("/")
        bak("kod sorulur", d == 200 and b"6 haneli" not in g and b"name=k" in g and b"Pay" not in g, g)
        d, g, h = iste(f"/gir?k={kod}")
        bak("kodla girilir", d == 303 and h.get("Location") == f"/{kod}/", (d, h))
        yanlis = f"{(int(kod) + 1) % 1000000:06d}"
        bak("yanlış kod", [iste(y)[0] for y in (f"/gir?k={yanlis}", f"/{yanlis}/", f"/{yanlis}/d/buyuk.bin")] == [403] * 3)
        d, g, _ = iste(f"/{kod}/")
        g = g.decode()
        bak("liste", d == 200 and all(a in g for a in ("şarkı 1.txt", "buyuk.bin", "2,8 MB", f"/{kod}/k/Alt'")) and "gizli.txt" not in g, g[-1500:])
        bak("alt klasör", "ic.txt" in iste(f"/{kod}/k/Alt")[1].decode())
        d, g, h = iste(f"/{kod}/d/" + urllib.parse.quote("şarkı 1.txt"))
        bak("indirme", (d, g) == (200, b"merhaba") and "attachment" in h["Content-Disposition"], (d, g, h))
        tam = bytes((i * 7 + i // 251) & 255 for i in range(3000000))
        t0 = time.time()
        d, g, _ = iste(f"/{kod}/d/buyuk.bin", t=40)
        bak("büyük indirme", d == 200 and g == tam, (d, len(g)))
        r.say(f"3 MB indirme {time.time() - t0:.1f} sn")
        kotu = ("../gizli.txt", "%2e%2e/gizli.txt", "Alt/..%2f..%2fgizli.txt", "/Home/gizli.txt", "Alt", "%00")
        bak("klasörden çıkılmaz", [iste(f"/{kod}/d/{k}")[0] for k in kotu] == [404] * len(kotu))
        # Telefondan gönderme
        t0 = time.time()
        d, g, _ = iste(f"/{kod}/g?ad=" + urllib.parse.quote("Fotoğraf.jpg"), tam, t=40)
        bak("gönderme", (d, g.decode()) == (200, "gönderildi"), (d, g))
        r.say(f"3 MB gönderme {time.time() - t0:.1f} sn")
        bak("aynı ad", iste(f"/{kod}/g?ad=" + urllib.parse.quote("Fotoğraf.jpg"), b"ikinci")[0] == 200)
        bak("ad temizlenir", iste(f"/{kod}/g?ad=..%2F..%2FAdam.HC", b"zararli")[0] == 200)
        bak("boş dosya", iste(f"/{kod}/g?ad=bos.txt", b"")[0] == 200)
        bak("gizli ada yazılmaz", iste(f"/{kod}/g?ad=WifiAglar.txt", b"x")[0] == 507)
        with socket.create_connection(("127.0.0.1", kapi), 10) as s:
            s.sendall(f"POST /{kod}/g?ad=dev.bin HTTP/1.1\r\nContent-Length: 99999999999\r\n\r\n".encode())
            bak("çok büyük", b" 413 " in s.recv(4096))
        with socket.create_connection(("127.0.0.1", kapi), 10) as s:
            s.sendall(f"POST /{kod}/g?ad=yarim.bin HTTP/1.1\r\nContent-Length: 1000\r\n\r\nabc".encode())
        with socket.create_connection(("127.0.0.1", kapi), 10) as s:
            s.sendall(b"\x16\x03\x01\x00\r\n\r\n")
            bak("anlamsız istek", b" 400 " in s.recv(4096))
        vm.case("gelenler", '"%d %d <%s> %d %d %d\\n", FileSize("/Home/Gelen/Fotoğraf.jpg"), FileSize("/Home/Gelen/bos.txt"), FileRead("/Home/Gelen/Fotoğraf (2).jpg"), FileExists("/Home/Gelen/yarim.bin"), FileExists("/Home/Gelen/WifiAglar.txt"), FileSize("/Adam.HC") > 1000;', "3000000 0 <ikinci> 0 0 1\n")
        vm.case("gelen içerik", 'U8 *gb = FileRead("/Home/Gelen/Fotoğraf.jpg"); "%s\\n", Sha256(gb, 3000000); Free(gb);', __import__("hashlib").sha256(tam).hexdigest())
        # Aynı anda birkaç bağlantı; ikisi boş duruyor, tarayıcıların önceden açtıkları gibi.
        bos = [socket.create_connection(("127.0.0.1", kapi), 10) for _ in range(2)]
        with concurrent.futures.ThreadPoolExecutor(3) as ex:
            s = list(ex.map(lambda _: iste(f"/{kod}/d/buyuk.bin", t=60)[1] == tam, range(3)))
        for b in bos:
            b.close()
        bak("aynı anda üç indirme", s == [True] * 3, s)
        vm.case("sayılar", '"%d %d %d\\n", ShareGet(1), ShareGet(2), ShareGet(3);', "5 4 3\n")
        vm.case("kapanır", 'ShareClose; Sleep(300); "%d <%s>\\n", ShareGet(0), ShareStr(1);', "0 <>\n")
        try:
            d = iste(f"/{kod}/", t=3)[0]
        except OSError as e:
            d = type(e).__name__
        except http.client.HTTPException as e:
            d = type(e).__name__
        bak("kapalıyken yanıt yok", isinstance(d, str), d)
        # 20 yanlış kod
        n = len(vm.out())
        vm.case("yeni kod", '"<%s>", ShareOpen("/Home/gizli.txt"); "kod=%s.\\n", ShareStr(1);', "<>kod=")
        kod = re.search(r"kod=(\d{6})\.\r?\n", vm.out()[n:]).group(1)
        bak("tek dosya", iste(f"/{kod}/d/gizli.txt")[1] == b"x" and iste(f"/{kod}/d/Pay")[0] == 404 and iste(f"/{kod}/k/Pay")[0] == 404)
        for i in range(20):
            iste(f"/{(int(kod) + 1 + i) % 1000000:06d}/")
        vm.case("deneme sınırı", 'Sleep(300); "%d <%s>\\n", ShareGet(0), ShareStr(2);', "0 <20 kez yanlış kod denendi")
        # Pencere: göreli yol, karekod, Esc
        vm.type("cd /Home\n")
        vm.type("paylas Pay\n")
        time.sleep(5)
        vm.shot("y1-pencere")
        d, g, _ = iste("/")
        bak("pencere paylaşıyor", d == 200, d)
        tus(vm, "esc")
        time.sleep(1.5)
        vm.type("cd /\n")
        vm.case("Esc kapatır", '"%d\\n", ShareGet(0);', "0\n")
        vm.type("paylas /Home/yok\n")
        time.sleep(3)
        vm.shot("y2-hata")
        tus(vm, "esc")
        time.sleep(1)
        vm.type("paylas\n")
        time.sleep(3)
        vm.shot("y3-yalniz-alma")


def kasa_kilit(r):
    """Beş dakika dokunulmayan kasa kilitlenir. Yalnız UZUN=1 ile."""
    with tempfile.TemporaryDirectory(prefix="rt-kilit-") as d:
        img = pathlib.Path(d) / "home.img"
        linux("mcopy", "-i", yeni_disk(img, "64"), str(ROOT / "crates/kdbx/tests/veri/agir.kdbx"), "::Kasa.kdbx")
        with makine(r, "kilit", img) as vm:
            vm.type("kasa\n")
            time.sleep(1)
            vm.type("p\n")
            vm.wait("[Kasa] açıldı\n", t=40)
            time.sleep(285)
            r.denetle("süre dolmadan açık", bellekte(vm, "p299-ğ")[0] != (0, 0))
            time.sleep(25)
            r.denetle("beş dakikada kilitlendi", bellekte(vm, "p299-ğ")[0] == (0, 0))
            vm.shot("v12-kendi-kilidi")
            tus(vm, "esc")
            kapat(vm)


def bellekte(vm, *sozler):
    """Makinenin bütün belleğini döker; sözlerin UTF-8 ve UTF-32 hâllerinin geçiş sayıları."""
    f = vm.tmp / "bellek.bin"
    vm("pmemsave", val=0, size=512 << 20, filename=str(f))
    b = f.read_bytes()
    f.unlink()
    return [(b.count(s.encode()), b.count(s.encode("utf-32-le"))) for s in sozler]


def kasa(r):
    """KeePass kasası: yanlış parola, arama, gösterme, kopyalama, panonun silinmesi, kapanınca belleğin temizliği."""
    veri = ROOT / "crates/kdbx/tests/veri"
    GIZLI, NOT, ANA = "Il1O0-zQx#9v{Kd}", "Kart kaybolursa", "deneme123"

    def ac(vm, parola, sonuc="açıldı"):
        t = len(vm.out())
        vm.type(parola + "\n")
        vm.wait(f"[Kasa] {sonuc}\n", t, 40)
        time.sleep(0.4)

    with tempfile.TemporaryDirectory(prefix="rt-kasa-") as d:
        img = pathlib.Path(d) / "home.img"
        part = yeni_disk(img, "64")
        linux("mcopy", "-i", part, str(veri / "ornek.kdbx"), "::Kasa.kdbx")
        linux("mcopy", "-i", part, str(veri / "agir.kdbx"), "::agir.kdbx")
        with makine(r, "kasa1", img) as vm:
            vm.type("kasa\n")
            time.sleep(1)
            ac(vm, "yanlis", "açılmadı")
            vm.shot("v1-yanlis")
            vm.type(ANA)
            vm.shot("v2-parola")
            ac(vm, "")
            vm.shot("v3-acik")
            vm.type("banka")
            tus(vm, "ret", "down", "down", "down", "spc")
            time.sleep(0.4)
            vm.shot("v4-not")
            var = bellekte(vm, NOT)
            r.denetle("ölçü çalışıyor: açıkken not bellekte", sum(var[0]) > 0, str(var))
            tus(vm, "esc", "esc")
            vm.type("git")
            tus(vm, "ret", "down", "spc")
            time.sleep(0.4)
            vm.shot("v5-parola-acik")
            tus(vm, "ret")
            vm.shot("v6-kopya")
            tus(vm, "esc", "esc", "ctrl-l")
            time.sleep(0.4)
            vm.shot("v7-kilit")
            tus(vm, "esc")
            time.sleep(0.4)
            # Panodaki değer yapıştırılabiliyor: orta düğme.
            git(vm, 200, 300)
            t = len(vm.out())
            vm.type('"')
            olay(vm, "btn", down=True, button="middle")
            time.sleep(0.1)
            olay(vm, "btn", down=False, button="middle")
            time.sleep(0.3)
            vm.type('\\n";\n')
            time.sleep(0.5)
            r.denetle("parola yapıştırıldı", vm.out()[t:].count(GIZLI) == 2, vm.out()[t:])
            kapat(vm)
        with makine(r, "kasa2", img) as vm:
            vm.type("kasa\n")
            time.sleep(1)
            ac(vm, ANA)
            vm.type("git")
            tus(vm, "ctrl-c", "ret", "down", "spc")
            time.sleep(0.3)
            pano = bellekte(vm, GIZLI)[0]
            r.denetle("pano dolu", pano[1] > 0, str(pano))
            tus(vm, "esc", "esc", "esc")
            time.sleep(21)
            kalan = bellekte(vm, GIZLI, NOT, ANA, "mavi-kaplan-71")
            r.denetle("kapanınca bellekte parola kalmadı", kalan == [(0, 0)] * 4, str(kalan))
            vm.type("kasa agir.kdbx\n")  # 64 MB, 14 tur
            time.sleep(1)
            t0 = time.time()
            ac(vm, "p")
            r.say(f"ağır kasa {time.time() - t0:.1f} sn")
            vm.shot("v9-agir")
            tus(vm, "esc", "esc")
            time.sleep(0.5)
            vm.type("kasa /Home/Kullanici.txt\n")
            time.sleep(1)
            ac(vm, "p", "açılmadı")
            vm.shot("v10-yabanci")
            tus(vm, "esc")
            vm.type("kasa yok.kdbx\n")
            time.sleep(1)
            vm.shot("v11-yok")
            tus(vm, "esc")
            time.sleep(0.5)
            vm.case("pencere kapandı", "TaskRep;", "Uçbirim", no=["Kasa", "error"])
            kapat(vm)
        r.denetle("dosya değişmedi", subprocess.run(["mcopy", "-i", part, "::Kasa.kdbx", "-"], capture_output=True).stdout == (veri / "ornek.kdbx").read_bytes())


def kuran(r):
    """Kur'an okuma: sure listesi, ayete gitme, mealde arama, kaldığın yer, görünüm, yumuşak yazı."""
    with tempfile.TemporaryDirectory(prefix="rt-kuran-") as d:
        img = pathlib.Path(d) / "home.img"
        part = yeni_disk(img, "64")
        kayit = lambda: linux("mcopy", "-i", part, "::Kuran.txt", "-").stdout.split()
        with makine(r, "kuran1", img) as vm:
            vm.case("yer bulma", '"[%d %d %d %d %d]\\n", QuranPlace("2:255"), QuranPlace("yasin"), QuranPlace("Ali Imran 7"), QuranPlace("2:287"), QuranPlace("yok");', "[2255 36001 3007 0 0]", t=20)
            vm.case("arama sırayla gider", 'I64 k1 = QuranFind("SABR", 0); "[%d %d %d %d]\\n", k1 > 0, QuranFind("SABR", k1) > k1, QuranFind("ne gaflet basar", 0), QuranFind("", 0);', "[1 1 2255 0]")
            vm.case("yanlış yer boş", 'U8 *k2 = QuranStr(2, 115, 1); "[%d %d %d]\\n", StrLen(k2), QuranGet(1, 0), QuranGet(1, 114);', "[0 0 6]")
            vm.case("GrText ölçer ve çizer", 'I64 k3 = GrText(0, 0, 300, 20, "bir iki", -1, 0); "[%d %d %d]\\n", k3 == GrText(0, 0, 300, 20, "bir iki", 16, 0), GrText(0, 0, 30, 20, "bir iki", -1, 0) > k3, GrMix(16, 15) != GrMix(16, 0); GrCls;', "[1 1 1]")
            vm.type("kuran\n")
            time.sleep(2)
            vm.shot("k1-liste")
            tus(vm, "ret")
            time.sleep(1)
            vm.shot("k2-fatiha")
            tus(vm, "esc")
            vm.type("bakara 255")
            time.sleep(0.8)
            vm.shot("k3-git")
            tus(vm, "ret")
            time.sleep(1)
            vm.shot("k4-ayet")
            tus(vm, "pgdn")
            time.sleep(1)
            vm.shot("k5-kaydi")
            tus(vm, "m")
            time.sleep(1)
            vm.shot("k6-arapca")
            tus(vm, "m", "m", "esc")
            vm.type("sabr")
            time.sleep(1.2)
            vm.shot("k7-arama")
            tus(vm, "down", "down", "ret")
            time.sleep(1)
            vm.shot("k8-sonuc")
            tus(vm, "esc", "esc")
            time.sleep(0.5)
            vm.case("pencere kapandı", 'Type("/Home/Kuran.txt"); TaskRep;', "Uçbirim", no=["Kuran.HC", "error"])
            kapat(vm)
        son = kayit()
        r.denetle("kaldığın yer saklandı", len(son) == 4 and son[2:] == ["30", "0"] and son[0] != "2", str(son))
        with makine(r, "kuran2", img) as vm:
            vm.type("kuran\n")
            time.sleep(2)
            vm.shot("k9-kaldigin-yer")
            tus(vm, "ret", "end")
            time.sleep(1)
            vm.shot("k10-sure-sonu")
            tus(vm, "esc", "esc")
            vm.type("kuran nas\n")
            time.sleep(1.5)
            vm.shot("k11-nas")
            tus(vm, "pgdn")
            time.sleep(1)
            vm.shot("k12-nas-son")
            tus(vm, "esc", "esc")
            time.sleep(0.5)
            vm.case("ikinci kez de kapandı", "TaskRep;", "Uçbirim", no=["Kuran.HC", "error"])
            kapat(vm)
        r.denetle("yeni yer saklandı", kayit()[0] == "114", str(kayit()))


def notlar(r):
    """Not defteri: kısayol, birden çok not, kendiliğinden kayıt, silme, yeniden açılış, büyük ve bozuk dosya."""
    with tempfile.TemporaryDirectory(prefix="rt-not-") as d:
        img = pathlib.Path(d) / "home.img"
        part = yeni_disk(img, "64")
        yaz = lambda vm, s: [vm.key(*k) for k in s]
        with makine(r, "not1", img) as vm:
            tus(vm, "ctrl-alt-n")
            time.sleep(1.2)
            vm.shot("n1-bos")
            vm.type("Alisveris\nsut, ekmek\n")
            tus(vm, "ctrl-n")
            vm.type("Ikinci not\nbu uzun bir satir ve pencereye sigmadigi icin sozcuk ortasindan bolunmeden alt satira gecmesi gerekiyor\n")
            tus(vm, "ctrl-n")
            vm.type("silinecek")
            time.sleep(0.8)
            vm.shot("n2-uc-not")
            tus(vm, "ctrl-d")
            vm.shot("n3-sor")
            tus(vm, "e", "ctrl-down")
            vm.type("yumurta")
            tus(vm, "ctrl-home", "end")
            vm.type("!")
            tus(vm, "ctrl-alt-n")  # açıkken ikincisi açılmaz
            time.sleep(0.8)
            vm.shot("n4-duzelt")
            tikla(vm, 60, 28)  # listedeki ilk not
            tikla(vm, 184 + 8 + 16, 28)  # adın içinde ikinci harften sonraya
            tus(vm, "delete")
            time.sleep(0.3)
            vm.shot("n5-tikla")
            tus(vm, "ctrl-n", "esc")  # boş not iz bırakmaz
            time.sleep(0.5)
            vm.case("iki dosya kaldı", 'Ls("/Home/Notlar"); TaskRep;', ".txt", no=["Notlar\n", "error"])
            kapat(vm)
        (pathlib.Path(d) / "eski.txt").write_text("Linux notu ğüş\n\tsekmeli\r\nson")
        (pathlib.Path(d) / "buyuk.txt").write_text("x" * 40000)
        (pathlib.Path(d) / "ikili.txt").write_bytes(b"a\0b" * 9)
        ad = linux("mdir", "-b", "-i", part, "::Notlar/").stdout.split()
        icler = [linux("mcopy", "-i", part, a, "-").stdout for a in ad]
        beklenen = ["Alisveris!\nsut, ekmek\nyumurta", "Iknci not\nbu uzun bir satir ve pencereye sigmadigi icin sozcuk ortasindan bolunmeden alt satira gecmesi gerekiyor\n"]
        r.denetle("dosyaların içi", sorted(icler) == sorted(beklenen), f"{ad} {icler}")
        linux("mcopy", "-i", part, *(f"{d}/{a}.txt" for a in ("eski", "buyuk", "ikili")), "::Notlar/")
        (pathlib.Path(d) / "a-uzun.txt").write_text("uzun bir notun sozcukleri " * 1200)
        linux("mcopy", "-i", part, f"{d}/a-uzun.txt", "::Notlar/")
        with makine(r, "not2", img) as vm:
            vm.type("not\n")
            time.sleep(1.5)
            vm.shot("n6-acilis")  # en yeni tarihli not açık, elle konanlar altta
            tus(vm, "ctrl-down", "ctrl-down", "ctrl-down")
            vm.type("yazilmaz")
            vm.shot("n7-ikinci")
            tus(vm, "ctrl-down")
            vm.shot("n8-buyuk")
            tus(vm, "ctrl-down")
            tus(vm, "ctrl-home")
            vm.type("yirmi harflik yazi..")
            time.sleep(0.8)
            vm.shot("n8b-uzun")
            tus(vm, "ctrl-alt-t")
            time.sleep(0.6)
            bas = len(vm.out())
            vm.type("TaskRep;\n")
            time.sleep(0.5)
            m = re.search(r"(\d+) +\d+KB[^\n]*Notlar\n", vm.out()[bas:])
            r.denetle("31 KB'lık notta yazmak hızlı", m and int(m[1]) < 2500, m and m[0])
            r.say(f"uzun not: {m and m[0].strip()}")
            tus(vm, "ctrl-alt-x")
            time.sleep(0.4)
            tus(vm, "tab", *["up"] * 4, "ret", "ctrl-end")
            vm.type("+")
            time.sleep(0.8)
            vm.shot("n9-liste")
            tus(vm, "esc")
            time.sleep(0.5)
            vm.case("dokunulmayanlar", '"%d %d\\n", FileSize("/Home/Notlar/buyuk.txt"), FileSize("/Home/Notlar/ikili.txt");', "40000 27\n")
            vm.case("eklenenler", 'Type("/Home/Notlar/eski.txt");', "sonyazilmaz")
            vm.case("pencere kapandı", "TaskRep;", no=["Notlar\n"])
            kapat(vm)
        icler = [linux("mcopy", "-i", part, a, "-").stdout for a in ad]
        r.denetle("eski not büyüdü", "Alisveris!\nsut, ekmek\nyumurta+" in icler, str(icler))


def wav_yaz(yol, hiz, frekanslar, sn, bit=16):
    """Her kanalda ayrı frekansta sinüs."""
    with wave.open(str(yol), "wb") as f:
        f.setparams((len(frekanslar), bit // 8, hiz, 0, "NONE", ""))
        ornek = lambda i, hz: math.sin(2 * math.pi * hz * i / hiz) * 0.3
        kodla = (lambda x: int(128 + x * 127).to_bytes(1)) if bit == 8 else (lambda x: int(x * 32767).to_bytes(2, "little", signed=True))
        f.writeframes(b"".join(kodla(ornek(i, hz)) for i in range(int(hiz * sn)) for hz in frekanslar))


def guc(kanal, hz, n=4800):
    """100 ms'lik dilimlerde `hz` frekansının genliği (Goertzel yerine doğrudan izdüşüm)."""
    c = [math.cos(2 * math.pi * hz * i / 48000) for i in range(n)]
    s = [math.sin(2 * math.pi * hz * i / 48000) for i in range(n)]
    return [2 / n * math.hypot(sum(map(operator.mul, kanal[j:j + n], c)), sum(map(operator.mul, kanal[j:j + n], s)))
            for j in range(0, len(kanal) - n, n)]


def wavlar(r):
    """WAV dosyaları: hız dönüşümü, iki kanal, karışma, kesme, bozuk dosya, kartsız makine."""
    with tempfile.TemporaryDirectory(prefix="rt-wav-") as d:
        d = pathlib.Path(d)
        img = d / "home.img"
        part = yeni_disk(img, "64")
        wav_yaz(d / "iki.wav", 44100, (600, 900), 1)
        wav_yaz(d / "sekiz.wav", 11025, (1500,), 1, 8)
        wav_yaz(d / "uzun.wav", 22050, (2100,), 20)
        (d / "bozuk.wav").write_bytes(b"ID3 bu bir mp3")
        c = linux("mcopy", "-i", part, *(str(d / f"{a}.wav") for a in ("iki", "sekiz", "uzun", "bozuk")), "::")
        assert c.returncode == 0, c.stderr
        kart = ["-audiodev", f"wav,id=kart,path={d}/kart.wav,out.frequency=48000", "-device", "intel-hda", "-device", "hda-output,audiodev=kart"]
        with makine(r, "wav", img, ek=kart) as vm:
            vm.case("bozuk dosya", 'WavPlay("/Home/bozuk.wav");', "/Home/bozuk.wav: WAV dosyası değil")
            vm.case("olmayan dosya", "wav yok.wav", "yok.wav: ")
            vm.case("çalar ve biter", 'I64 k = WavPlay("/Home/iki.wav"), t = Ticks; while (WavOn(k)) Sleep(5); t = Ticks - t; "sure %d\\n", t >= 990 && t < 1060;', "sure 1\n")
            # Nota WAV'ı kesmez, ikisi birlikte duyulur.
            vm.case("nota ile birlikte", 'WavPlay("/Home/sekiz.wav"); Snd(300); Sleep(900); Snd(0); Sleep(300);')
            vm.case("dokuzuncu en eskiyi susturur", 'I64 i, a = WavPlay("/Home/uzun.wav"); for (i = 0; i < 8; i++) k = WavPlay("/Home/uzun.wav"); "ayni %d\\n", a == k; WavStop(-1); "calan %d\\n", WavOn(-1);', "ayni 1\n", "calan 0\n")
            vm.case("bellek geri döner", 'I64 m = MemUsed; for (i = 0; i < 40; i++) { WavPlay("/Home/uzun.wav"); WavStop(-1); Sleep(1); } "fark %d\\n", MemUsed - m < 1000000;', "fark 1\n")
            vm.case("susturulunca duyulmaz", 'Mute(1); WavPlay("/Home/uzun.wav"); Sleep(400); PlayStop; Mute(0); "calan %d\\n", WavOn(-1);', "calan 0\n")

            def kes():
                vm.type('Wav("/Home/uzun.wav"); while (1);\n')
                time.sleep(0.7)
                vm.key("ctrl", "alt", "c")
            vm.check("Ctrl+Alt+C WAV'ı da keser", kes, "interrupted")
            vm.case("kesildi", '"calan %d\\n", WavOn(-1);', "calan 0\n")
            vm.case("wav komutu", "wav /Home/uzun.wav", no=["error"])
            vm.case("arkada çalıyor", '"calan %d\\n", WavOn(-1);', "calan 1\n")
            vm.case("wav susturur", "wav", no=["error"])
            vm.case("sustu", '"calan %d\\n", WavOn(-1);', "calan 0\n")
            vm.case("zil örneği", '#include "/Demo/Zil.HC"', no=["error"], t=20)
            vm.case("zil çalıyor", '"calan %d\\n", WavOn(-1); Sleep(500);', "calan 1\n")
            vm("quit")
            vm.q.wait(10)
            ham = array.array("h", (d / "kart.wav").read_bytes()[44:])
            sol, sag = ham[::2], ham[1::2]
            g = {(ad, hz): guc(k, hz) for ad, k in (("sol", sol), ("sag", sag)) for hz in (600, 900)}
            # Yalnız iki.wav çalarken: başka yerde notanın harmonikleri de var.
            an = [i for i, a in enumerate(g["sol", 600]) if a > 5000]
            tepe = {a: round(max(v[i] for i in an)) for a, v in g.items()} if an else dict.fromkeys(g, 0)
            vm.denetle("sol ve sağ ayrı, genlik doğru", all(9000 < tepe[a] < 10500 for a in (("sol", 600), ("sag", 900)))
                       and tepe["sol", 900] < 900 and tepe["sag", 600] < 900, tepe)
            sekiz, nota, uzun = guc(sol, 1500), guc(sol, 300), guc(sol, 2100)
            # 300 Hz kare dalganın beşinci harmoniği de 1500 Hz'dir; eşik onun (~2100) üstündedir.
            birlikte = sum(a > 6000 and b > 9000 for a, b in zip(sekiz, nota))
            vm.denetle("nota ve 8 bit WAV aynı anda", birlikte >= 6, f"{birlikte} dilim")
            vm.denetle("uzun kayıt duyuldu ve kesildi", 5 <= sum(a > 5000 for a in uzun) <= 40, sum(a > 5000 for a in uzun))
        with makine(r, "wav-kartsiz", img) as vm:
            vm.case("kartsız -1", '"no %d\\n", WavPlay("/Home/iki.wav");', "no -1\n")
            vm.case("kartsız komut", "wav /Home/iki.wav", "Ses kartı bulunamadı")


def png_oku(b):
    """Çekirdeğin yazdığı paletli PNG'yi açar: en, boy, RGB baytları. CRC'ler de denetlenir."""
    assert b[:8] == b"\x89PNG\r\n\x1a\n", "imza"
    at, parca = 8, {}
    while at < len(b):
        n = int.from_bytes(b[at:at + 4])
        ad, veri = b[at + 4:at + 8], b[at + 8:at + 8 + n]
        assert zlib.crc32(ad + veri) == int.from_bytes(b[at + 8 + n:at + 12 + n]), f"crc {ad}"
        parca[ad] = veri
        at += 12 + n
    en, boy = struct.unpack(">II", parca[b"IHDR"][:8])
    ham, pal = zlib.decompress(parca[b"IDAT"]), parca[b"PLTE"]
    renk = [pal[i * 3:i * 3 + 3] for i in range(256)]
    return en, boy, b"".join(renk[p] for y in range(boy) for p in ham[y * (en + 1) + 1:(y + 1) * (en + 1)])


def goruntu(r):
    """Ekran görüntüsü: dosya, QEMU'nun gördüğü ekranla nokta nokta aynı olmalı."""
    with tempfile.TemporaryDirectory(prefix="rt-goruntu-") as d:
        d = pathlib.Path(d)
        img = d / "home.img"
        part = yeni_disk(img, "64")
        with makine(r, "goruntu", img) as vm:
            def bas(*tus):
                once = len(re.findall("Ekran görüntüsü: .*png", vm.out()))
                vm.key(*tus)
                bitis = time.time() + 5
                while len(re.findall("Ekran görüntüsü: .*png", vm.out())) == once and time.time() < bitis:
                    time.sleep(0.03)
                yollar = re.findall(r"Ekran görüntüsü: (/Home/ScreenShot/\d{4}-\d\d-\d\d-\d{6}(?:-\d+)?\.png)", vm.out())
                vm.denetle(f"{'+'.join(tus)} kaydeder", len(yollar) == once + 1, vm.out()[-300:])
                return yollar
            vm.case("çizim", "Clear; GrCircle(300, 200, 90, 4); GrRect(40, 300, 200, 60, 14);", no=["error"])
            vm("input-send-event", events=[{"type": "rel", "data": {"axis": "x", "value": 10}}])  # imleç görünsün
            vm.type("abc")
            bas("print")
            yollar = bas("ctrl", "alt", "s")
            vm.key("esc")
            vm.denetle("adlar farklı", len(set(yollar)) == 2, yollar)
            # İkinci görüntüde çubukta ilkinin bildirimi durur; dördüncü saniyeden sonra kalkar.
            time.sleep(4.5)
            vm("screendump", filename=str(d / "qemu.ppm"))
            vm.case("programdan", 'Clear; "yol %s\\n", ScrShot;', "yol /Home/ScreenShot/")
            vm.case("koyu tema", 'CfgSet("tema", 1); GrCls; ScrShot;', no=["error"])
            vm.case("GrFlip kullanan program", 'GrFlip; GrRect(0, 0, 64, 64, 2); GrFlip; "yol %s\\n", ScrShot;', "yol /Home/ScreenShot/")
            vm.case("diske yaz", "Sync;", no=["error"])
            kapat(vm)
        c = subprocess.run(["mcopy", "-s", "-i", part, "::ScreenShot", str(d)], capture_output=True)
        dosyalar = sorted((d / "ScreenShot").glob("*.png"))
        r.denetle("beş dosya kalıcı diskte", len(dosyalar) == 5, f"{dosyalar} {c.stderr}")
        fsck(r, "disk sağlam", img)
        ppm_ham = (d / "qemu.ppm").read_bytes().split(b"\n", 3)
        qen, qboy = map(int, ppm_ham[1].split())
        for i, p in enumerate(dosyalar):
            en, boy, px = png_oku(p.read_bytes())
            r.denetle(f"PNG {i + 1} açılıyor", (en, boy) == (640, 480), f"{en}x{boy}")
            shutil.copy(p, shots / f"goruntu-{i + 1}.png")
            if i == 0:
                kat = min(qen // 640, qboy // 480)
                ox, oy, q = (qen - 640 * kat) // 2, (qboy - 480 * kat) // 2, ppm_ham[3]
                farkli = [(x, y) for y in range(8, 480) for x in range(640)
                          for a, b in [((y * 640 + x) * 3, ((oy + y * kat) * qen + ox + x * kat) * 3)] if px[a:a + 3] != q[b:b + 3]]
                # Yalnız fare imleci (14x16) ve yanıp sönen metin imleci (8x8) ayrılabilir; esc "abc"yi sildi.
                r.denetle("ekranla aynı", len(farkli) <= 14 * 16 + 4 * 64, f"{len(farkli)} nokta, ilk {farkli[:3]}")


def saat(r):
    """Saat dilimi ve saati elle ayarlama: pencere, işlevler, kalıcılık, dosya tarihleri. Donanım saati sabit başlar."""
    rtc = ["-rtc", "base=2026-12-31T22:30:00"]
    with tempfile.TemporaryDirectory(prefix="rt-saat-") as d:
        img = pathlib.Path(d) / "home.img"
        part = yeni_disk(img, "64")
        with makine(r, "saat1", img, ek=rtc) as vm:
            vm.case("başta donanım saati", "Date;", "Per 31.12.2026 22:3")
            vm.type("ayarlar\n")
            time.sleep(1)
            tus(vm, *["right"] * 7)
            time.sleep(0.2)
            vm.shot("saat-1")
            tus(vm, "ret", "ret", "ret")  # UTC+0'dan üç adım: İstanbul
            time.sleep(0.3)
            vm.shot("saat-2-istanbul")
            tus(vm, "esc", "esc")
            time.sleep(0.5)
            # Yılbaşını geçer: gün, ay ve yıl da ilerler.
            vm.case("İstanbul", '"d=%d\\n", CfgGet("dilim"); Date;', "d=180\n", "Cum 01.01.2027 01:3")
            vm.case("Now yerel", '"s=%d\\n", Now / 3600000 % 24;', "s=1\n")
            vm.case("Arkheos yerel", 'Write("/Home/s.motorice", "yaz tarih"); Arkheos("/Home/s.motorice");', "01.01.2027\n")
            vm.type("ayarlar\n")
            time.sleep(1)
            tus(vm, *["right"] * 7, "down", "equal", "equal")  # saat 01 -> 23, gün aynı
            # Fare: dakika satırında [+], sonra yıl satırında [-]
            tikla(vm, 328 + 304 - 30, 16 + 56 + 40)
            tikla(vm, 328 + 120, 16 + 56 + 100)
            time.sleep(0.3)
            vm.shot("saat-3-elle")
            tus(vm, "esc", "esc")
            time.sleep(0.5)
            vm.case("elle ayarlandı", "Date;", "Per 01.01.2026 23:3")
            vm.case("TimeSet", 'TimeSet(2028, 2, 31, 7, 5, 9); Date; "%d\\n", TimeGet(0) + TimeGet(1) + TimeGet(2);', "Sal 29.02.2028 07:05:", "2059\n")
            vm.case("geçersiz saat", "TimeSet(2028, 13, 1, 0, 0, 0);", "TimeSet: yıl 2000-2099")
            vm.case("geçersiz dilim", 'CfgSet("dilim", 900);', "dilim -720-840 arası")
            vm.case("yanlış saat değiştirmedi", 'Date; Write("/Home/t.txt", "x");', "29.02.2028 07:05:")
            vm.case("eksi dilim", 'CfgSet("dilim", -210); Date; CfgSet("dilim", 180);', "29.02.2028 00:35:")
            vm.case("görüntü adı", '"%s\\n", ScrShot;', "/Home/ScreenShot/2028-02-29-0705")
            kapat(vm)
        c = linux("mdir", "-i", part, "::t.txt")
        r.denetle("dosya tarihi yerel", re.search(r"2028-02-29 +7:0[56]", c.stdout), c.stdout + c.stderr)
        with makine(r, "saat2", img, ek=["-rtc", "base=2026-12-31T23:30:00"]) as vm:  # bir saat sonra
            vm.case("yeniden açılışta duruyor", "Date;", "Sal 29.02.2028 08:0")


def muzik(r):
    """Sistemin ezgisi: her satır dört vuruş mu, pencere açılıp kapanıyor mu, açılış ezgisi ayarla çalıyor mu?"""
    kod = (ROOT / "disk/Demo/Arinma.HC").read_text()
    satirlar = re.findall(r'Play\("(.*?)"\)', kod)
    def vurus(s):
        top, boy = 0, 1.0
        for c in s:
            if c in "whqest.":
                boy = {"w": 4, "h": 2, "q": 1, "e": .5, "s": .25, "t": boy * 2 / 3, ".": boy * 1.5}[c]
            elif c in "ABCDEFGR":
                top += boy
        return top
    bozuk = [s for s in satirlar if vurus(s) != 4]
    r.denetle("ölçüler dört vuruş", len(satirlar) == 25 and not bozuk, bozuk)
    def biri(ad, img, *adimlar):
        with tempfile.TemporaryDirectory(prefix="rt-muzik-") as k:
            k = pathlib.Path(k)
            ek = ("-audiodev", f"wav,id=kart,path={k}/ses.wav,out.frequency=48000", "-device", "intel-hda", "-device", "hda-output,audiodev=kart")
            with makine(r, ad, img, ek=ek) as vm:
                for a in adimlar:
                    a(vm)
                vm.tmp, asil = k, vm.tmp
                got = [h for h, _ in vm.tones() if h]
                vm.tmp = asil
                return got
    var = lambda got, *hz: all(any(abs(g - h) <= h * 0.015 for g in got) for h in hz)
    with tempfile.TemporaryDirectory(prefix="rt-muzik-") as d:
        img = pathlib.Path(d) / "home.img"
        yeni_disk(img, "64")
        def ezgi(vm):
            vm.case("başta açılış ezgisi yok", '"c=%d a=%d\\n", Playing, CfgGet("acilis");', "c=0 a=0")
            vm.type("muzik\n")
            time.sleep(4)
            vm.shot("muzik")
            tus(vm, "esc")
            time.sleep(0.6)
            vm.case("tuş durdurur", '"c=%d\\n", Playing; TaskRep;', "c=0", no=["Arınma"])
        def ayar(vm):
            vm.type("ayarlar\n")
            time.sleep(1.2)
            tus(vm, *["right"] * 5, "up", "up", "ret")  # Ses > son satır
            time.sleep(0.3)
            vm.shot("muzik-ayar")
            tus(vm, "esc", "esc")
            time.sleep(0.5)
            vm.case("açılış ezgisi açıldı", '"a=%d s=%d\\n", CfgGet("acilis"), CfgGet("ses");', "a=1 s=1")
            vm.case("Sync", "Sync;")
        r.denetle("ezginin ilk notaları", var(got := biri("muzik1", img, ezgi, ayar), 294, 440, 392), got)
        r.denetle("açılış ezgisi çaldı", var(got := biri("muzik2", img, lambda vm: time.sleep(2)), 1175), got)


def pitsiz(r):
    """Yeni Intel yonga setleri gibi PIT'siz makine: saat yerel APIC'ten gelir. Hız, konağın saatiyle ölçülür."""
    def biri(ad, ses=None):
        alt = Rapor(ad)
        ek = ("-audiodev", "none,id=eski", "-device", "AC97,audiodev=eski", "-audiodev", f"wav,id=kart,path={ses},out.frequency=48000",
              "-device", "intel-hda", "-device", "hda-output,audiodev=kart") if ses else ()
        with makine(alt, ad, ek=("-machine", "pit=off", *ek)) as vm:
            vm.denetle("APIC saati", "yerel APIC kullanılıyor" in vm.out(), vm.out())
            def olc(ms):
                n = len(vm.out())
                vm.type(f'"bas\\n"; Sleep({ms}); "son\\n";\n')
                vm.wait("bas\n", n)
                t = time.time()
                vm.wait("son\n", n, t=ms / 1000 + 8)
                return (time.time() - t) * 1000
            gecen = olc(5000)
            vm.denetle("5 saniye", abs(gecen - 5000) < 150, f"{gecen:.0f} ms")
            vm.say(f"ölçüm  Sleep(5000) {gecen:.0f} ms")
            vm.case("klavye ve sayaç", 'I64 t=Ticks; Sleep(100); "f=%d\\n", Ticks-t>=100 && Ticks-t<130;', "f=1")
            if ses:
                satir = re.findall(r"hda: .*", vm.out())
                vm.denetle("yalnız HD Audio kartı alındı", len(satir) == 1 and "hazır, 1 çıkış" in satir[0], satir)
                vm.case("Snd", "Snd(1000); Sleep(1000); Snd(0); Sleep(200);")
            vm.case("raporda saat", "rapor", "Saat          yerel APIC (PIT kapalı)\n", t=15)
            kapat(vm)
        if ses:
            tepe, evre, bozuk = hda_kaydi(ses)
            alt.denetle("kesintisiz dalga", tepe > 7000 and evre > 900 and bozuk <= 2, f"tepe {tepe}, {evre} evre, {bozuk} bozuk")
        return alt
    with tempfile.TemporaryDirectory(prefix="rt-pitsiz-") as d, concurrent.futures.ThreadPoolExecutor(2) as ex:
        for alt in ex.map(lambda a: biri(*a), [("pitsiz",), ("pitsiz-hda", pathlib.Path(d) / "ses.wav")]):
            r.fails += alt.fails
            r.lines += alt.lines


def donanim_raporu(r):
    """`rapor`: model, PCI ve USB listesi, sürücü durumları; dosyada kimlik bilgisi yok."""
    kimlik = ["-smbios", "type=0,vendor=DeneBios,version=B1.2,date=03/04/2025",
              "-smbios", "type=1,manufacturer=DENEME,product=21JN,version=ThinkPad E16,serial=GIZLISERI,"
                         "uuid=11111111-2222-3333-4444-555555555555,sku=GIZLISKU",
              "-smbios", "type=2,manufacturer=KartYapan,product=K9,serial=GIZLIKART,asset=GIZLIETIKET"]
    mac = "52:54:00:ab:cd:ef"
    # İkinci ağ kartı boşta kalır, codec'siz ses kartı açılamaz, rtl8139'un sürücüsü yoktur.
    dolu = [*kimlik, "-netdev", "user,id=a", "-device", f"virtio-net-pci,netdev=a,mac={mac}", "-device", "e1000e",
            "-device", "rtl8139", "-device", "intel-hda", "-device", "qemu-xhci,id=x", "-device", "usb-kbd,bus=x.0",
            "-device", "usb-mouse,bus=x.0", "-device", "virtio-rng-pci"]

    def tam(vm_r, d):
        img = d / "home.img"
        part = yeni_disk(img, "64")
        with makine(vm_r, "rapor-dolu", img, ek=dolu) as vm:
            vm.case("rapor", "rapor", "Bilgisayar    DENEME 21JN ThinkPad E16\n", "Anakart       KartYapan K9\n",
                    "BIOS          DeneBios B1.2 03/04/2025\n", "512 MB takılı", "Saat          PIT\n", "Dosyalar      kalıcı diskte\n",
                    "Kaydedildi: /Home/Rapor.txt", no=["error", "bilinmiyor"], t=15)
            for ad, desen in {
                "disk": r"Disk +virtio +1af4:10\d\d  virtio-blk  çalışıyor",
                "kullanılan ağ kartı": r"Kablolu ağ +virtio +1af4:10\d\d  virtio-net  çalışıyor",
                "boştaki ağ kartı": r"Kablolu ağ +Intel +8086:10d3  e1000e      sürücü var, kullanılmıyor",
                "sürücüsüz kart": r"Kablolu ağ +Realtek +10ec:8139 +SÜRÜCÜ YOK",
                "açılmayan ses": r"Ses +Intel +8086:2668  hda         BAŞLATILAMADI",
                "xhci": r"USB +QEMU +1b36:000d  xhci        çalışıyor",
                "ekran kartı": r"Ekran kartı +QEMU +1234:1111 +UEFI ekranı",
                "klavye": r"0627:0001  klavye\n", "fare": r"0627:0001  fare\n",
                "öteki aygıt": r"Öteki PCI[^\n]*\n.*1af4:10(05|44)"}.items():
                vm.denetle(ad, re.search(desen, vm.out(), re.S if ad == "öteki aygıt" else 0), vm.out()[-2500:])
            vm.shot("rapor-1")
            vm.case("ikinci kez", "rapor", "Kaydedildi: /Home/Rapor.txt", no=["error"], t=15)
            vm.case("olmayan sıra", '"%d %d %d <%s>\\n", PciGet(999, 0), PciGet(0, 9), UsbGet(-1, 0), PciDrv(-5);', "-1 -1 -1 <>\n")
            kapat(vm)
        c = linux("mcopy", "-i", part, "::Rapor.txt", "-")
        vm_r.denetle("Linux dosyayı okuyor", c.stdout.startswith("KatharsisOS ") and "USB aygıtları\n" in c.stdout, c.stdout + c.stderr)
        gizli = [s for s in ("GIZLI", mac, mac.replace(":", ""), "10.0.2.", "11111111") if s.lower() in c.stdout.lower()]
        vm_r.denetle("kimlik bilgisi yok", c.stdout and not gizli, str(gizli))
        uzun = [s for s in c.stdout.splitlines() if len(s) > 80]
        vm_r.denetle("satırlar 80 sütuna sığıyor", not uzun, str(uzun))

    def bos(vm_r, _):
        with makine(vm_r, "rapor-bos") as vm:
            vm.case("aygıtsız", "rapor", "USB aygıtları\n  yok\n", "Ağ            bağlı değil", "yalnız bellekte",
                    "dosya kapanınca silinir", no=["error"], t=15)

    def usbden(vm_r, d):
        # Kalıcı disk USB bellekte, yanında NVMe; diskin seri numarası rapora girmemeli.
        img = d / "usb.img"
        yeni_disk(img, "64")
        ek = ["-device", "qemu-xhci,id=x", "-drive", f"if=none,id=u,format=raw,file={img}", "-device", "usb-storage,bus=x.0,drive=u",
              "-drive", "if=none,id=n,format=raw,file=null-co://,file.size=64M", "-device", "nvme,serial=GIZLINVME,drive=n"]
        with makine(vm_r, "rapor-usb", ek=ek, dene=4) as vm:
            vm.case("USB bellek ve NVMe", "rapor", "46f4:0001  disk\n", "nvme        çalışıyor", "kalıcı diskte", no=["error", "GIZLI"], t=15)

    with tempfile.TemporaryDirectory(prefix="rt-rapor-") as d, concurrent.futures.ThreadPoolExecutor(3) as ex:
        parca = [Rapor(r.name) for _ in range(3)]
        for p, f in [(p, ex.submit(f, p, pathlib.Path(d))) for p, f in zip(parca, (tam, bos, usbden))]:
            f.result()
            r.fails += p.fails
            r.lines += p.lines


EKRANLAR = {  # ad: (kart, beklenen en, boy, kat)
    "1080p": ("VGA,edid=on,xres=1920,yres=1080", 1920, 1080, 2),
    "4k": ("VGA,vgamem_mb=64,edid=on,xres=3840,yres=2160,xmax=3840,ymax=2160,refresh_rate=50000", 3840, 2160, 4),
    "genis": ("VGA,vgamem_mb=32,edid=on,xres=2560,yres=1080,xmax=2560", 2560, 1080, 2),
    "dikey": ("VGA,vgamem_mb=32,edid=on,xres=1440,yres=2560,ymax=2560", 1440, 2560, 2),
    "bochs": ("bochs-display,edid=on,xres=1366,yres=768", None, None, None),
}


def ekran(r):
    """Her çözünürlük kendi makinesinde: ölçek, ortalama, kenarlar, renkler. Biri de ekransız."""
    def biri(ad):
        kart, en, boy, kat = EKRANLAR[ad]
        m = Vm.__new__(Vm)
        try:
            m.__init__(f"ekran-{ad}", kart=("-device", kart))
            # Bütün ekranı kaplayan 16 renkli dama; metin satırı kalmasın.
            m.type('I64 i; GrRect(0,0,640,480,0); for(i=0;i<16;i++) GrRect(i%4*160,i/4*120,160,120,i); Mem; Sleep(1500);\n')
            m.wait(" kat)\n", 0)
            w, h, s = map(int, re.search(r"Ekran    (\d+)x(\d+), 640x480 \(klasik, (\d+) kat\)", m.out()).groups())
            time.sleep(0.6)
            pw, ph, px = ppm(m, "e")
            m.shot(f"e-{ad}")
            m.denetle(f"kip {w}x{h}, {s} kat", (w, h) == (pw, ph) and s == min(w // 640, h // 480)
                      and (en is None or (w, h, s) == (en, boy, kat)), (pw, ph))
            ox, oy = (w - 640 * s) // 2, (h - 480 * s) // 2
            nokta = lambda x, y: tuple(px[(y * w + x) * 3:][:3])
            renk = [0, 0xAA, 0xAA00, 0xAAAA, 0xAA0000, 0xAA00AA, 0xAA5500, 0xAAAAAA,
                    0x555555, 0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF]
            # Karelerin iç köşeleri: ölçek ve ortalama bir piksel kaysa komşu renk gelir.
            yanlis = []
            for i, c in enumerate(renk):
                x0, y0 = ox + i % 4 * 160 * s, oy + i // 4 * 120 * s
                for x in (x0, x0 + 160 * s - 1):
                    for y in (y0, y0 + 120 * s - 1):
                        if nokta(x, y) != tuple(c.to_bytes(3, "big")):
                            yanlis.append((i, x, y, nokta(x, y)))
            m.denetle("16 renk yerinde", not yanlis, yanlis[:4])
            satir = lambda y, a, b: px[(y * w + a) * 3:(y * w + b) * 3]
            kenar = b"".join(satir(y, 0, w) for y in (*range(oy), *range(oy + 480 * s, h)))
            kenar += b"".join(satir(y, 0, ox) + satir(y, ox + 640 * s, w) for y in range(oy, oy + 480 * s))
            m.denetle("kenarlar siyah", not any(kenar), len(kenar))
        except Exception as e:
            m.fails += 1
            m.say(f"HATA   {type(e).__name__}: {e}")
        finally:
            m.close()
        return m

    def yok(_):
        m = Vm.__new__(Vm)
        try:
            m.__init__("ekran-yok", kart=(), bekle="uygun bir ekran yok")
            m.wait("geri dönülüyor", 0)
            time.sleep(11)
            m.denetle("ürün yazılımına dönüldü", "PANİ" not in m.out() and "panicked" not in m.out() and m.q.poll() is None, m.out()[-300:])
        except Exception as e:
            m.fails += 1
            m.say(f"HATA   {type(e).__name__}: {e}")
        finally:
            m.close()
        return m

    with concurrent.futures.ThreadPoolExecutor(6) as ex:
        isler = [ex.submit(biri, ad) for ad in EKRANLAR] + [ex.submit(yok, 0)]
        for m in [i.result() for i in isler]:
            r.fails += m.fails
            r.lines += m.lines


COZUNURLUK = {  # ad: (panel, beklenen seçenekler: değer, en, boy, yarım kat)
    "e16": ((1920, 1200), [(0, 640, 480, 4), (5, 768, 480, 5), (4, 960, 600, 4), (3, 1280, 800, 3), (2, 1920, 1200, 2)]),
    "1080p": ((1920, 1080), [(0, 640, 480, 4), (4, 960, 536, 4), (3, 1280, 720, 3), (2, 1920, 1080, 2)]),
    "960p": ((1280, 960), [(0, 640, 480, 4), (3, 848, 640, 3), (2, 1280, 960, 2)]),
}


def cozunurluk(r):
    """Ayarlar > Ekran: her seçenek ekranı doğru yere basar; pencereler, fare, kalıcılık."""
    def kart(en, boy):
        return ("-device", f"VGA,vgamem_mb=32,edid=on,xres={en},yres={boy}")

    def biri(ad):
        (en, boy), secenek = COZUNURLUK[ad]
        alt = Rapor(ad)
        with makine(alt, f"coz-{ad}", kart=kart(en, boy)) as m:
            m.case("liste", 'I64 i; for(i=0;ScrOptVal(i)>=0;i++) "[%d %s]",ScrOptVal(i),ScrOptName(i); "\\n";',
                   *(f"[{d} {w}x{h} (" for d, w, h, _ in secenek))
            m.case("dama hazır", "U0 Dama(){I64 k,w=WinW/4,h=WinH/4; GrCls; for(k=0;k<16;k++) GrRect(k%4*w,k/4*h,w,h,k);}", no=["error"])
            # Sonda klasiğe dönülür: küçülme de sınanır.
            for d, w, h, z in secenek[1:] + secenek[:1]:
                m.case(f"seç {w}x{h}", f'CfgSet("cozunurluk",{d}); "%d %d %d\\n", WinW, WinH, CfgGet("cozunurluk");', f"{w} {h} {d}\n")
                n = len(m.out())
                m.type('Dama; "DAMA\\n"; while(!KeyScan) Sleep(5); GrCls;\n')
                m.wait("DAMA\n", n)
                time.sleep(0.4)
                pw, ph, px = ppm(m, "e")
                m.shot(f"coz-{ad}-{w}x{h}")
                m.key("spc")
                m.wait("/> ", n + 50)
                yer = lambda i: i * z // 2
                ox, oy = (en - yer(w)) // 2, (boy - yer(h)) // 2
                nokta = lambda x, y: tuple(px[(y * pw + x) * 3:][:3])
                renk = [0, 0xAA, 0xAA00, 0xAAAA, 0xAA0000, 0xAA00AA, 0xAA5500, 0xAAAAAA,
                        0x555555, 0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF]
                yanlis = []
                for i, c in enumerate(renk):  # karelerin dört iç köşesi
                    x0, y0 = i % 4 * (w // 4), i // 4 * (h // 4)
                    for x in (ox + yer(x0), ox + yer(x0 + w // 4) - 1):
                        for y in (oy + yer(y0), oy + yer(y0 + h // 4) - 1):
                            if nokta(x, y) != tuple(c.to_bytes(3, "big")):
                                yanlis.append((i, x, y, nokta(x, y)))
                m.denetle(f"{w}x{h} yerinde", (pw, ph) == (en, boy) and not yanlis, yanlis[:4])
                satir = lambda y, a, b: px[(y * pw + a) * 3:(y * pw + b) * 3]
                kenar = b"".join(satir(y, 0, pw) for y in (*range(oy), *range(oy + yer(h), ph)))
                kenar += b"".join(satir(y, 0, ox) + satir(y, ox + yer(w), pw) for y in range(oy, oy + yer(h)))
                m.denetle(f"{w}x{h} kenarı siyah", not any(kenar))
            m.case("olmayan değer", 'CfgSet("cozunurluk",1);', "bu ekranda şunlardan biri olmalı: 0 ")
            m.case("hata değiştirmez", '"%d\\n", WinW;', "640\n")
        return alt

    def pencereli(_):
        """Yan yana pencereler, fare, editör, oyun ve Ayarlar'dan seçim; sonra başka ekranda açılış."""
        alt = Rapor("pencereli")
        with tempfile.TemporaryDirectory(prefix="rt-coz-") as d:
            img = pathlib.Path(d) / "home.img"
            yeni_disk(img)
            with makine(alt, "coz-ayar", img, kart=kart(1920, 1200)) as m:
                tikla(m, 512, 3)
                time.sleep(1)
                tus(m, "right", "right", "right", "down", "down", "down")
                m.shot("coz-ayarlar-once")
                n = len(m.out())
                tus(m, "ret")  # 1280x800
                time.sleep(0.6)
                m.shot("coz-ayarlar-sonra")
                tus(m, "esc", "esc")
                time.sleep(0.5)
                m.case("Ayarlar'dan seçildi", '"%d %d %d\\n", WinW, WinH, CfgGet("cozunurluk");', "1280 800 3\n")
                git(m, 1200, 700, 6)
                m.case("fare geniş alanda", '"%d %d\\n", MsX, MsY;', "1200 700\n")
                git(m, 1600, 1000, 6)
                m.case("fare kenarda durur", '"%d %d\\n", MsX, MsY;', "1279 799\n")
                # Yarım pencerede çizim ve boy, sonra ikisi açıkken küçült ve büyüt.
                m.type('Spawn("\\"%d %d IKI\\\\n\\", WinW, WinH;","iki");\n')
                m.wait("624 776 IKI\n", n)
                m.shot("coz-iki-pencere")
                m.type('CfgSet("cozunurluk",0); "%d %d A\\n", WinW, WinH;\n')
                m.wait("304 456 A\n", n)
                m.type('CfgSet("cozunurluk",2); "%d %d B\\n", WinW, WinH;\n')
                m.wait("944 1176 B\n", n)
                m.shot("coz-iki-pencere-1x")
                m.key("ctrl", "alt", "x")
                time.sleep(0.5)
                m.case("tek kalan büyüdü", 'CfgSet("cozunurluk",3); "%d %d C\\n", WinW, WinH;', "1280 800 C\n")
                m.type('Ed("/Demo/Fib.HC");\n')
                time.sleep(0.8)
                m.shot("coz-editor")
                m.key("ctrl", "alt", "x")
                time.sleep(0.4)
                m.type('#include "/Demo/Yilan.HC"\n')
                time.sleep(1.5)
                m.shot("coz-yilan")
                pw, _, px = ppm(m, "y")
                sol = b"".join(px[y * pw * 3:(y * pw + 480) * 3] for y in range(1200))
                m.denetle("oyunun çevresi siyah", not any(sol))
                m.key("esc")
                time.sleep(0.6)
                m.case("oyundan sonra alan geri", '"%d %d\\n", WinW, WinH;', "1280 800\n")
                m.case("sabit alan ortada", 'U0 Al(){WinArea(640,480); "%d %d\\n", WinW, WinH; GrRect(0,0,640,480,4); GrFlip; Sleep(1500);} Al;', "640 480\n")
                m.case("temizle", "GrCls;")
                m.type("pvim /Demo/Yilan.HC\n")
                time.sleep(2.5)
                m.shot("coz-pvim")
                m.type(":q\n")
                time.sleep(0.6)
                m.case("pvim kapandı", "6*7", "ans=42")
                m.type("web\n")
                time.sleep(3)
                m.shot("coz-web")
                m.key("ctrl", "alt", "c")
                time.sleep(0.6)
                m.case("tarayıcı kapandı", "6*8", "ans=48")
                m.case("dosyada", 'Type("/Home/Ayarlar.txt");', "cozunurluk=3\n")
            with makine(alt, "coz-ayni", img, kart=kart(1920, 1200)) as m:
                m.case("açılışta kalıcı", '"%d %d\\n", WinW, WinH;', "1280 800\n")
                m.shot("coz-acilis")
                m.case("en büyük alan", 'CfgSet("cozunurluk",5);', no=["error"])
            with makine(alt, "coz-baska", img, kart=kart(1280, 960)) as m:
                m.case("başka ekranda en yakını", '"%d %d %d\\n", WinW, WinH, CfgGet("cozunurluk");', "848 640 3\n")
                m.case("başka ayar seçimi bozmaz", 'CfgSet("tema",1); Type("/Home/Ayarlar.txt");', "cozunurluk=5\n")
        return alt

    def dar_bellek(_):
        alt = Rapor("dar")
        with makine(alt, "coz-dar", bellek="256M", kart=kart(1920, 1200)) as m:
            m.case("dar bellekte seçim", 'CfgSet("cozunurluk",2); "%d\\n", WinW;', "1920\n")
            # Belleği doldur: büyütme reddedilir, sistem sürer.
            m.case("geri", 'CfgSet("cozunurluk",0); "%d\\n", WinW;', "640\n")
            m.case("doldur", "U8 *dp[400]; I64 dn=0; while(MemTotal-MemUsed>(MemTotal>>3)+(6<<20) && dn<400) dp[dn++]=MAlloc(4<<20);", no=["error"], t=30)
            m.case("bellek durumu", '"bos=%d MB\\n", (MemTotal-MemUsed)>>20;', "bos=")
            m.case("dolu bellekte reddedilir", 'CfgSet("cozunurluk",2);', "bellek yetmiyor")
            m.case("ret hiçbir şeyi değiştirmez", '"en=%d %d\\n", WinW, CfgGet("cozunurluk");', "en=640 0\n")
        return alt

    with concurrent.futures.ThreadPoolExecutor(5) as ex:
        isler = [ex.submit(biri, ad) for ad in COZUNURLUK] + [ex.submit(pencereli, 0), ex.submit(dar_bellek, 0)]
        for m in [i.result() for i in isler]:
            r.fails += m.fails
            r.lines += m.lines


def bellek(r):
    """Programın istediği aşırı bellek o satırda hata olur; öbür pencereler sürer."""
    def biri(mb):
        vm = Vm.__new__(Vm)
        try:
            vm.__init__(f"bellek-{mb}", bellek=f"{mb}M")
            HATA = "Bellek yetmiyor"
            vm.case("dev istek", "U8 *q=MAlloc(1<<40);", HATA, "<repl>:1:")
            vm.case("dev genişlik", '"%2000000000d\\n", 1;', HATA)
            vm.case("dev MemSet", "U8 b[8]; MemSet(b,0,1<<40);", HATA)
            vm.case("dev dizi", "U8 d[5000000000];", "çok büyük")
            vm.case("dev yerel dizi", "U0 F(){U8 a[1000000000];a[0]=1;} F;", HATA)
            vm.case("yakalama", 'try { MAlloc(1<<40); } catch { "tut%d\\n", 1; } "son\\n";', "tut1\n", "son\n")
            # Yanda saniyede on kez yazan pencere hepsi boyunca yaşamalı.
            vm.type('Spawn("I64 i;while(1){\\"C%d\\\\n\\",i++;Sleep(100);}", "Canlı");\n')
            time.sleep(0.5)
            tikla(vm, 100, 20)

            def canli(ad):
                n = len(vm.out())
                time.sleep(0.6)
                vm.denetle(f"öbür pencere yaşıyor: {ad}", re.search(r"C\d+\n", vm.out()[n:]), vm.out()[n:])
            for ad, satir in (("büyük sızıntı", "while(1) MAlloc(1<<20);"),
                              ("küçük sızıntı", "while(1) MAlloc(1);"),
                              ("orta sızıntı", "while(1) MAlloc(5000);"),
                              ("yakalayan sızıntı", "while(1) { try { while(1) MAlloc(100000); } catch break; } MAlloc(1<<40);"),
                              ("açık dosya sızıntısı", 'while(1) SysOpen("/S",1);'),
                              ("büyüyen metin", 'U8 *s="abcdefgh"; while(1) s=StrPrint("%s%s",s,s);'),
                              ("özyineli çerçeve", "U0 R(I64 n){U8 a[2000000];a[0]=n;R(n+1);} R(0);")):
                adim(vm, ad, lambda: vm.type(satir + "\n"), HATA, "/> ", t=60)
                canli(ad)
            # Dolunca FileWrite -1 döner ya da kopyasına yer bulamayıp hata verir.
            vm.type('U8 *k=MAlloc(1<<20); I64 j; U8 *q;\n')
            adim(vm, "dolan RAM disk", lambda: vm.type(
                'try { for(j=0;FileWrite(StrPrint("/T%d",j),k,1<<20)>0;j++); } catch 1; "durdu%d\\n", j>5;\n'),
                "durdu1\n", t=60)
            canli("dolan RAM disk")
            adim(vm, "doluyken silme", lambda: vm.type('for(j=0;Del(StrPrint("/T%d",j))==0;j++); "sil%d\\n", j>5;\n'),
                 "sil1\n", t=30)
            adim(vm, "yer açıldı", lambda: vm.type('q=MAlloc(4<<20); "yer%d\\n", q!=NULL;\n'), "yer1\n")
            tus(vm, "ctrl-alt-t")
            adim(vm, "yeni pencere", lambda: vm.type('"yeni%d\\n", 7;\n'), "yeni7\n")
            adim(vm, "düzenleyici", lambda: vm.type('Ed("Y.HC");\n'), "[Ed] Yeni dosya")
            vm.shot(f"b-{mb}")
            vm.denetle("panik yok", "PANİ" not in vm.out(), vm.out()[-400:])
        except Exception as e:
            vm.fails += 1
            vm.say(f"HATA   {type(e).__name__}: {e}")
        finally:
            vm.close()
        return vm

    with concurrent.futures.ThreadPoolExecutor(2) as ex:
        for m in ex.map(biri, (512, 192)):
            r.fails += m.fails
            r.lines += m.lines


def belge(vm):
    # Biçimin bütün kodları tools/deneme.DD'de; sistemde kalmasın diye her sınamada yazılır.
    dd = (pathlib.Path(__file__).parent / "deneme.DD").read_text().splitlines()
    for i, s in enumerate(dd):
        s = s.replace("\\", "\\\\").replace('"', '\\"').replace("$", "$$")
        vm.type(f'{"Append" if i else "Write"}("/Doc/Deneme.DD", "{s}\\n");\n')
    vm.case("deneme belgesi yazıldı", '"%d\\n", FileSize("/Doc/Deneme.DD");', f"{len(chr(10).join(dd).encode()) + 1}\n")
    # /Doc/Deneme.DD ile belge penceresi: açma, klavye/fare bağlantıları, geri, düğme,
    # ağaç, arama, boyutlandırma, eksik dosya, yeniden açma, editör F5 ve Help;.
    adim(vm, "belge açılıyor", lambda: vm.type('DocOpen("/Doc/Deneme.DD");\n'), "[Belge] açıldı: /Doc/Deneme.DD")
    vm.shot("b1-belge")

    # Klavyeyle bağlantı ve geri (Backspace).
    adim(vm, "klavyeyle bağlantı", lambda: tus(vm, "tab", "ret"), "[Belge] çapa: alt")
    adim(vm, "geri (Backspace)", lambda: tus(vm, "backspace"), "[Belge] geri: /Doc/Deneme.DD")

    # Boş alana tıklama bir şey yapmaz; fareyle bağlantı ve Alt+Left ile geri.
    adim(vm, "boş alana tıklama", lambda: tikla(vm, 400, 28), no=["[Belge]"])
    adim(vm, "fareyle bağlantı", lambda: tikla(vm, 28, 28), "[Belge] çapa: alt")
    adim(vm, "geri (Alt+Left)", lambda: tus(vm, "alt-left"), "[Belge] geri: /Doc/Deneme.DD")

    # Olmayan dosya bağlantısı alt satırda ileti verir, paniklemez.
    adim(vm, "olmayan dosya bağlantısı", lambda: tikla(vm, 164, 28), "[Belge] Dosya yok: /Doc/Yok.DD")

    # Ağaç açma ve kapatma (tıklanan satır yerinde kalır).
    adim(vm, "ağaç açılıyor", lambda: tikla(vm, 44, 44), "[Belge] ağaç: açıldı")
    vm.shot("b2-agac")
    adim(vm, "ağaç kapanıyor", lambda: tikla(vm, 44, 44), "[Belge] ağaç: kapandı")

    # Arama (/ ve Ctrl+F, F3 sonraki, Türkçe harf duyarsız).
    adim(vm, "arama (/)", lambda: vm.type("/IŞIK\n"), "[Belge] Bulundu: satır ")
    adim(vm, "F3 sonraki", lambda: tus(vm, "f3"), "[Belge] Baştan sürdü: satır ")
    adim(vm, "bulunamayan arama", lambda: (tus(vm, "ctrl-f"), vm.type("olmayankelime\n")), "[Belge] Bulunamadı")

    # Düğme kodu yeni uçbirim penceresinde çalıştırır.
    tus(vm, "home")
    adim(vm, "düğme yeni pencerede çalıştırır", lambda: tikla(vm, 44, 36),
         "[Belge] Çalıştırıldı", "belge-sonuc=42\n", "/> ")
    vm.shot("b3-dugme")

    # Yeniden açma aynı pencereyi öne alır.
    adim(vm, "yeniden açma öne alır", lambda: vm.type('DocOpen("/Doc/Deneme.DD");\n'),
         "[Belge] öne alındı: /Doc/Deneme.DD", no=["[Belge] açıldı:"])

    # Boyutlandırma: sol yarıdaki belgenin sağ kenarından daralt.
    tikla(vm, 316, 200, 180, 200)
    vm.shot("b4-boyut")
    adim(vm, "boyutlandırma sonrası arama", lambda: (tus(vm, "home"), vm.type("/ışık\n")), "[Belge] Bulundu: satır ")

    tus(vm, "esc")
    vm.case("Type .DD hâlâ çalışır", 'Type("/Doc/Deneme.DD");', "Alt bölüm: çapa hedefi burada.")


def belge2(vm):
    # Tek başına yazılan sözcükler; `exit` pencereyi kapatır, son pencere kapanınca yenisi açılır.
    vm.case("clear", "clear", no=["error"])
    adim(vm, "HELP", lambda: vm.type("HELP;\n"), "[Belge] açıldı: /Doc/Baslangic.DD")
    vm.shot("b7-ana")
    adim(vm, "Terry sayfası", lambda: tus(vm, "shift-tab", "ret"), "[Belge] açıldı: /Doc/Terry.DD")
    vm.shot("b8-terry")
    adim(vm, "Terry'nin ezgisi", lambda: tus(vm, "tab", "ret"), "[Belge] Çalıştırıldı")
    time.sleep(1.5)
    vm.shot("b9-tapinak")
    tus(vm, "spc")
    time.sleep(0.3)
    adim(vm, "tapınak kapandı", lambda: tus(vm, "spc"), "/> ")
    adim(vm, "exit pencereyi kapatır", lambda: vm.type("exit\n"), no=["error"])
    time.sleep(0.4)
    tus(vm, "esc")
    vm.case("exit'ten sonra kabuk", "I64 kalan = 7;", no=["error"])
    vm.case("ilk pencere duruyor", "kalan;", "ans=7")
    adim(vm, "son pencerede exit", lambda: vm.type("exit\n"), "/> ")
    vm.case("yeni oturum", "kalan;", "undefined")
    # Esc sormadan kapatır; açılan uçbirimi de kapatıp ilk kabuğa dön.
    adim(vm, "belge açılıyor", lambda: vm.type('DocOpen("/Doc/Dersler.DD");\n'), "[Belge] açıldı: /Doc/Dersler.DD")
    tus(vm, "esc")
    vm.case("belge kapandı", "2+3", "ans=5")
    vm.case("olmayan dosya DocOpen", 'DocOpen("/Doc/Yok.DD");', "DocOpen: Dosya yok")
    vm.case("ikili dosya DocOpen", 'U8 *b=MAlloc(4); b[0]=0xFF; b[1]=0; FileWrite("/Home/ikili.bin",b,4); DocOpen("/Home/ikili.bin");',
            "Metin dosyası değil")

    # Editörde F5 .DD dosyasını belge olarak açar; başka belgeye geçip geri döner, F5 yeniden yükler.
    vm.case("test belgesi", 'Write("/Home/Test.DD", "$LK,\\"Deneme\\",A=\\"FI:/Doc/Ses.DD\\"$\\n");', no=["error"])
    adim(vm, "editör F5 belge açar", lambda: (vm.type('Ed("/Home/Test.DD");\n'), time.sleep(0.3), tus(vm, "f5")),
         "[Belge] açıldı: /Home/Test.DD")
    adim(vm, "başka belgeye bağlantı", lambda: tus(vm, "tab", "ret"), "[Belge] açıldı: /Doc/Ses.DD")
    adim(vm, "başka belgeden geri", lambda: tus(vm, "backspace"), "[Belge] geri: /Home/Test.DD")
    tus(vm, SONRA, SONRA)  # [Kabuk, Editör, Belge] -> Editör öne
    adim(vm, "editör F5 yeniden yükler", lambda: (vm.type("ek satır\n"), tus(vm, "f5")),
         "[Belge] yeniden yüklendi: /Home/Test.DD")
    tus(vm, "esc", "esc")

    # HelpText ve Help;.
    vm.case("HelpText", "HelpText;", "Ctrl+Alt+C")
    adim(vm, "Help belge açıyor", lambda: vm.type("Help;\n"), "[Belge] açıldı: /Doc/Baslangic.DD")
    vm.shot("b5-help")
    # Giriş, Selam, Ses, Yılan, kodu, Ayarlar, Not defteri, Ressam, Dersler: dokuzuncu öğe ders listesidir.
    adim(vm, "Help'ten derslere", lambda: tus(vm, *["tab"] * 9, "ret"), "[Belge] açıldı: /Doc/Dersler.DD")
    adim(vm, "yedinci ders", lambda: tus(vm, *["tab"] * 7, "ret"), "[Belge] açıldı: /Doc/Ders7.DD")
    vm.shot("b6-ders")
    adim(vm, "başa dönüş", lambda: tus(vm, "backspace", "backspace"), "[Belge] geri: /Doc/Baslangic.DD")
    tus(vm, "esc")
    vm.case("Help sonrası kabuk", "1+1", "ans=2")


def secim(vm):
    # Tam uçbirim içi: sol üst hücre (1, 2), en 78, boy 57.
    hucre = lambda x, y: (12 + x * 8, 20 + y * 8)

    # Yazdırılan satırı seçip kabuğa yapıştırarak çalıştırma.
    vm.case("satır hazırla", r'Clear; "\"calisti=%%d\\n\", 6*7;\n";', "calisti=%d")
    tikla(vm, *hucre(0, 0), *hucre(25, 0))
    vm.shot("s1-secim")
    tus(vm, "ctrl-c")
    adim(vm, "seçilen satır yapıştırılıp çalışıyor",
         lambda: tus(vm, "ctrl-v", "ret"), "calisti=42\n", "/> ")

    # Çok satır (ters sürükleme) + Ctrl+Shift+C + orta düğmeyle yapıştırma.
    vm.case("iki satır hazırla",
            r'Clear; "I64 p=19;\n\"iki=%%d\\n\", p+23;\n\n";', "I64 p=19;")
    tikla(vm, *hucre(0, 2), *hucre(0, 0))
    tus(vm, "ctrl-shift-c")

    def orta():
        git(vm, *hucre(10, 10))
        olay(vm, "btn", down=True, button="middle")
        olay(vm, "btn", down=False, button="middle")
        time.sleep(0.1)
    adim(vm, "çok satır orta düğmeyle çalışıyor", orta, "iki=42\n", "/> ")

    # Yumuşak sarılı satır (87 karakter > 78 sütun): kopyalamada tek satır birleşir.
    vm.case("sarılı satır hazırla",
            r'Clear; "\"sar-"; I64 k; for(k=0;k<75;k++) "x"; "-son\\n\";\n";', "sar-")
    tikla(vm, *hucre(0, 0), *hucre(15, 1))
    tus(vm, "ctrl-shift-c")
    adim(vm, "yumuşak sarılı satır birleşiyor",
         lambda: tus(vm, "ctrl-shift-v", "ret"),
         "sar-" + "x" * 75 + "-son\n", "/> ", no=["error"])

    # Kaydırılmış geçmişte seçim ve pencere üstüne sürükleyerek kaydırma.
    vm.case("kaydırma hazırla",
            r'Clear; "ust-satir\n"; I64 i; for(i=1;i<=70;i++) "satir-%02d\n", i;',
            "satir-70\n")
    tus(vm, "pgup")
    tikla(vm, *hucre(0, 0), *hucre(12, 0))
    tus(vm, "ctrl-c")

    def gecmis():
        vm.type('"g=')
        tus(vm, "ctrl-v")
        vm.type('\\n";\n')
    vm.check("geçmişte seçim", gecmis, "g=ust-satir\n")

    git(vm, *hucre(10, 5))
    olay(vm, "btn", down=True, button="left")
    git(vm, 12, 4)  # pencere üstü: geçmişe kaydırır
    time.sleep(1.5)
    olay(vm, "btn", down=False, button="left")
    time.sleep(0.1)
    tus(vm, "ctrl-c")
    adim(vm, "kaydırarak seçim editöre",
         lambda: (vm.type('Ed("/Home/Kaydir.txt");\n'), time.sleep(0.3), tus(vm, "ctrl-v", "ctrl-s")),
         "[Ed] Kaydedildi")
    tus(vm, "esc")
    vm.case("üst kenar kaydırdı", 'Type("/Home/Kaydir.txt");', "ust-satir\n", "satir-01\n")

    # Uçbirimden editöre kopyalama (Türkçe harfler) ve editörden kabuğa sekme/denetim temizliği.
    vm.case("editöre metin", 'Clear; "merhaba ığüşöç\\n";', "merhaba ığüşöç")
    tikla(vm, *hucre(0, 0), *hucre(20, 0))
    tus(vm, "ctrl-c")
    adim(vm, "editör açılıyor", lambda: vm.type('Ed("/Home/Pano.txt");\n'), "[Ed] Yeni dosya")
    adim(vm, "uçbirimden editöre yapıştırma",
         lambda: tus(vm, "ctrl-v", "ctrl-s"), "[Ed] Kaydedildi: 1 satır")
    tus(vm, "esc")
    vm.case("editöre kopyalanan metin", 'Type("/Home/Pano.txt");', "merhaba ığüşöç\n")

    vm.case("sekme dosyası",
            r'U8 *q=MAlloc(16); StrCpy(q,"\"a\tbXc\\n\";\n"); q[4]=7; FileWrite("/Home/Tab.txt",q,11);',
            no=["error"])
    adim(vm, "editörden kopyalama",
         lambda: (vm.type('Ed("/Home/Tab.txt");\n'), time.sleep(0.3), tus(vm, "ctrl-a", "ctrl-c", "esc")),
         "/> ")
    adim(vm, "sekme iki boşluk, denetim düşer",
         lambda: tus(vm, "ctrl-v"), "a  bc\n", "/> ")

    # Yeni çıktı seçimi metninde tutar; boyut değişimi ve düz tıklama seçimi temizler.
    vm.case("kalıcı satır", 'Clear; "kalici-metin\\n";', "kalici-metin")
    tikla(vm, *hucre(0, 0), *hucre(15, 0))
    vm.case("çıktı kaydırır", 'I64 j; for(j=0;j<10;j++) "ek-%d\\n", j;', "ek-9\n")
    tus(vm, "ctrl-shift-c")

    def kalici_oku():
        vm.type('"k=')
        tus(vm, "ctrl-v")
        vm.type('\\n";\n')
    vm.check("seçim çıktıyla kayar", kalici_oku, "k=kalici-metin\n")

    vm.case("boyut değişince seçim silinir", "WinMax(0); WinMax(1);")

    def ctrl_c_yok():
        vm.type('k=KeyGet; "tus=%d ctrl=%d\\n", k&255, (k>>25)&1;\n')
        time.sleep(0.3)
        tus(vm, "ctrl-c")
    vm.check("boyut sonrası Ctrl+C programa gider", ctrl_c_yok, "tus=99 ctrl=1\n")

    # Düz tıklama seçimi temizler, seçimsiz Ctrl+C eskisi gibi programa gider.
    tikla(vm, *hucre(0, 0), *hucre(10, 0))
    tikla(vm, *hucre(10, 10))
    vm.check("seçimsiz Ctrl+C eskisi gibi", ctrl_c_yok, "tus=99 ctrl=1\n")

    # MsBtn okuyan program fare düğmelerini eskisi gibi alır (çizimsiz ve çizimli).
    def msbtn():
        vm.type('while(!MsBtn) Sleep(5); "btn=%d x=%d\\n", MsBtn, MsX; while(MsBtn) Sleep(5);\n')
        time.sleep(0.3)
        tikla(vm, 200, 160, 260, 160)
    vm.check("MsBtn programı fareyi alıyor", msbtn, "btn=1 ")

    def msbtn_cizimli():
        vm.type('GrRect(0,0,640,480,1); while(!MsBtn) Sleep(5); "gbtn=%d\\n", MsBtn; while(MsBtn) Sleep(5); GrCls;\n')
        time.sleep(0.3)
        tikla(vm, 100, 100, 200, 100)
    vm.check("çizimli MsBtn programı fareyi alıyor", msbtn_cizimli, "gbtn=1\n")


def klasor(vm):
    """cd ve kısa komutlar; üst çubuktaki Yardım düğmesi."""
    adim(vm, "cd", lambda: vm.type("cd Demo\n"), "/Demo> ", no=["error"])
    ad = lambda ad, satir, *want, no=("error",): adim(vm, ad, lambda: vm.type(satir + "\n"), *want, no=list(no))
    ad("ls bulunduğu klasörde", "ls", "Yilan.HC", "/Demo> ")
    ad("göreli cat", "cat Fib.HC", "Fib", "/Demo> ")
    ad("HolyP göreli okur", '"boy=%d\\n", FileSize("Fib.HC") == FileSize("/Demo/Fib.HC");', "boy=1\n")
    ad("üst klasör", "cd ../Doc", "/Doc> ")
    ad("pwd", "pwd", "/Doc\n")
    ad("olmayan klasör", "cd Yok", "Klasör yok: Yok", "/Doc> ")
    ad("dosyaya cd", "cd Kabuk.DD", "Klasör yok: Kabuk.DD", "/Doc> ")
    ad("yalnız cd", "cd", "/Home> ")
    ad("boşluklu ad", 'mkdir Yeni "Klasör" $1', "/Home> ")
    ad("boşluklu klasöre gir", 'cd Yeni "Klasör" $1', 'Klasör" $1> ')
    ad("göreli yazma", 'Write("a.txt","selam");', "> ")
    ad("mutlak yoldan görünür", "cat ../Yeni \"Klasör\" $1/a.txt", "selam\n")
    ad("sil", "rm a.txt", "> ")
    ad("silindi", "cat a.txt", "Dosya yok: a.txt")
    ad("yeni pencere klasörü alır", 'Spawn("Pwd; WinTitle(DirGet);");', "Klasör")
    tus(vm, "ctrl-alt-x")
    time.sleep(0.4)
    ad("kök", "cd /", "\n/> ")
    ad("kökün üstü", "cd ../..", "\n/> ")
    ad("değişken olarak cd", "I64 cd = 5; cd = cd + 1;", "/> ")
    ad("eşitlik HolyP'dir", "cd = 40;", "ans=40")
    ad("işlem HolyP'dir", "cd + 2;", "ans=42")
    ad("Find kökten arar", 'Cd("/Doc"); Find("Yilan.HC");', "Demo/Yilan.HC", "/Doc> ")
    ad("Dir deseni bulunduğu yerde", '"%s\\n", Dir("Ders1*.DD");', "Ders1.DD\n", "Ders10.DD")
    ad("yardım metni", "HelpText;", "pvim dosya")
    vm.shot("k1-yardim")
    vm.type('cd /\nEd("Adam.HC");\n')  # kökte duran dosya, /Home'da yenisi değil
    time.sleep(0.6)
    tus(vm, "esc")
    ad("kökteki dosya açıldı", '"yeni=%d\\n", FileExists("/Home/Adam.HC");', "yeni=0\n", no=["Yeni dosya"])
    adim(vm, "Yardım düğmesi", lambda: tikla(vm, 340, 3), "[Belge] açıldı: /Doc/Baslangic.DD")
    vm.shot("k2-belge")
    tus(vm, "esc")
    adim(vm, "Kısayollar düğmesi", lambda: tikla(vm, 420, 3), "[Belge] açıldı: /Doc/Kisayol.DD")
    vm.shot("k3-kisayol")
    tus(vm, "tab", "tab", "tab", "tab", "ret")
    vm.shot("k4-pvim")
    tus(vm, "esc")
    adim(vm, "Ctrl+Alt+K", lambda: tus(vm, "ctrl-alt-k"), "[Belge] açıldı: /Doc/Kisayol.DD")
    tus(vm, "esc")
    vm.shot("k5-cubuk")


def kullanici(r):
    """Ad ilk açılışta sorulur, Ayarlar'dan değişir; profil resmi Ressam'la çizilir; ikisi de kalıcıdır."""
    with tempfile.TemporaryDirectory(prefix="rt-kul-") as d:
        d = pathlib.Path(d)
        img = d / "home.img"
        part = yeni_disk(img, "64", ad_sor=True)
        with makine(r, "kullanici1", img, bekle="boş bırakabilirsin): ") as vm:
            vm.check("ad soruldu", lambda: vm.type("  Işıl $Öğüt \n"), "Hoş geldin, Işıl Öğüt.")
            vm.shot("kul-1-karsilama")
            vm.case("saklandı", '"<%s>\\n", KulAd;', "<Işıl Öğüt>\n")
            vm.case("resim yok", '"%d\\n", KulResim == NULL;', "1\n")
            vm.type("ayarlar\n")
            time.sleep(1.2)
            vm.shot("kul-2-ana")
            tus(vm, "ret")
            time.sleep(0.2)
            vm.shot("kul-3-bolum")
            tus(vm, "ret", *["backspace"] * 4)
            vm.type("Çınar")
            time.sleep(0.2)
            vm.shot("kul-4-ad")
            tus(vm, "ret", "down", "ret")  # Ressam
            time.sleep(2)
            vm.shot("kul-5-ressam")
            tikla(vm, 80 + 4 * 35 + 10, 430)   # kırmızı
            time.sleep(0.3)
            tikla(vm, 20, 4 + 3 * 30 + 10)     # dolu kutu
            time.sleep(0.3)
            tikla(vm, 152 + 104, 104, 152 + 311, 311)
            time.sleep(0.3)
            tikla(vm, 20, 14, 21, 14)          # kalem
            time.sleep(0.3)
            tikla(vm, 80 + 1 * 35 + 10, 430)   # mavi
            time.sleep(0.3)
            tikla(vm, 152 + 20, 390, 152 + 390, 390)
            time.sleep(0.4)
            vm.type("s")
            time.sleep(0.6)
            vm.shot("kul-6-cizildi")
            vm.type("q")
            time.sleep(1.5)
            vm.shot("kul-7-ayarlarda")
            tus(vm, "esc", "esc")
            time.sleep(0.5)
            vm.case("yeni ad ve resim", 'U8 *p = KulResim; "<%s> %d %d %d %d\\n", KulAd, p[32*64+32], p[0], p[60*64+48], p[3*64+15];', "<Işıl Çınar> 4 15 1 15\n")
        with makine(r, "kullanici2", img) as vm:
            vm.wait("Hoş geldin, Işıl Çınar.", 0)
            vm.case("resim duruyor", 'U8 *p = KulResim; "%d\\n", p[32*64+32];', "4\n")
            vm.type("Spawn;\n")
            time.sleep(0.8)
            vm.denetle("yalnız ilk pencere karşılar", vm.out().count("Hoş geldin") == 1, vm.out())
            vm.key("ctrl", "alt", "x")
            time.sleep(0.4)
            vm.type("ayarlar\n")
            time.sleep(1.2)
            tus(vm, "ret", "down", "down", "ret", "esc", "esc")  # resmi kaldır
            time.sleep(0.5)
            vm.case("resim kaldırıldı", '"%d\\n", KulResim == NULL;', "1\n")
            vm.case("uzun ad 24 harfte kesilir", 'KulAdYaz("ığüşöçığüşöçığüşöçığüşöçZZ"); "<%s>\\n", KulAd;', "<ığüşöçığüşöçığüşöçığüşöç>\n")
            vm.case("bozuk resim yok sayılır", 'Write("/Home/Profil.BMP", "BM"); "%d\\n", KulResim == NULL;', "1\n")
            vm.case("rapora ad girmez", "rapor", "Kaydedildi", no=["ığüşöç", "error"], t=15)
            kapat(vm)
        c = subprocess.run(["mcopy", "-i", part, "::Resim/Profil.BMP", str(d / "p.bmp")], capture_output=True)
        tur = linux("file", str(d / "p.bmp")).stdout
        r.denetle("Linux büyük resmi tanıyor", "416 x 416 x 4" in tur, tur + str(c.stderr))


def ayarlar(r):
    """Ayarlar penceresi: çubuk düğmesi, fare, tuşlar, tema renkleri, yeniden açılışta kalıcılık."""
    with tempfile.TemporaryDirectory(prefix="rt-ayar-") as d:
        img = pathlib.Path(d) / "home.img"
        yeni_disk(img)
        with makine(r, "ayarlar1", img) as vm:
            vm.shot("y0-bordo")
            tikla(vm, 512, 3)  # çubuktaki düğme; pencere sağ yarıda, çizimin sol üstü (328, 16)
            time.sleep(1.2)
            vm.shot("y1-ayarlar")
            tikla(vm, 512, 3)  # açıkken yenisini açmaz
            tus(vm, "down", "ret", "down", "ret")  # Tema > Gece bordosu
            time.sleep(0.2)
            vm.shot("y2-gece")
            tikla(vm, 328 + 60, 16 + 12)  # başlık: ana sayfa
            time.sleep(0.2)
            tikla(vm, 328 + 60, 16 + 116 + 3 * 20)  # Klavye
            time.sleep(0.2)
            vm.shot("y3-klavye")
            tikla(vm, 328 + 60, 16 + 78)  # ABD
            time.sleep(0.2)
            vm.shot("y3b-abd")
            tikla(vm, 328 + 60, 16 + 58)  # Türkçe Q
            tus(vm, "right")
            time.sleep(0.2)
            vm.shot("y4-ses")
            tikla(vm, 328 + 125, 16 + 98)  # düzey [-]
            tus(vm, "equal", "equal")  # Türkçe klavyede -
            time.sleep(0.2)
            vm.shot("y4a-duzey")
            tikla(vm, 640 - 8 - 30, 16 + 98)  # [+]
            tus(vm, "right")
            time.sleep(0.2)
            vm.shot("y4b-wifi-yok")
            tus(vm, "ret")  # kart yok: açılmaz, nedenini yazar
            time.sleep(0.2)
            vm.shot("y4c-wifi-yok")
            tus(vm, "right")
            time.sleep(0.2)
            vm.shot("y5-saat")
            tus(vm, "right")
            time.sleep(0.2)
            vm.shot("y5b-sistem")
            tus(vm, "esc", "esc")
            time.sleep(0.5)
            vm.case("bölüm düğmeleri Ayarlar'ı kapattı", "TaskRep;", no=["Sistem Ayarları"])
            vm.case("pencere kapandı, Türkçe seçili", '"k=%d\\n", CfgGet("klavye");', "k=0\n")
            vm.case("düzey değişti", '"d=%d\\n", CfgGet("duzey");', "d=80\n")
            tus(vm, "volumedown", "volumedown", "volumeup")
            vm.shot("y5c-ses-tusu")
            vm.case("ses tuşları", '"d=%d\\n", CfgGet("duzey");', "d=70\n")
            tus(vm, "audiomute")
            vm.case("sesi kapatan tuş", '"s=%d\\n", CfgGet("ses");', "s=0\n")
            tus(vm, "audiomute")
            vm.case("pilsiz makine", '"p=%d <%s>\\n", PilGet(0), PilMsg;', "p=-1 <>\n")
        with makine(r, "ayarlar2", img) as vm:
            vm.case("tema kalıcı", '"t=%d\\n", CfgGet("tema");', "t=1\n")
            vm.shot("y6-gece-acilis")
            vm.case("koyu temada renkler", r'"$$FG,1$$bir $$FG,4$$dört $$FG,5$$beş $$FG,8$$sekiz $$BG,14$$zemin$$BG$$$$FG$$\n";', no=["error"])
            vm.shot("y7-koyu-renkler")
            vm.case("dosya", 'Type("/Home/Ayarlar.txt");', "tema=1\n", "klavye=", "ses=1\n", "duzey=70\n")
            vm.case("yanlış ad", 'CfgSet("yok",1);', "Ayar yok: yok")
            vm.case("yanlış düzey", 'CfgSet("duzey",101);', "duzey 0-100 arası")
            vm.case("yanlış değer", 'CfgSet("tema",9);', "tema 0-2 arası")
            vm.case("TempleOS teması", 'CfgSet("tema",2); Clear;', no=["error"])
            vm.shot("y8-templeos")
            vm.case("bozuk dosya", 'Write("/Home/Ayarlar.txt","tema=77\\n\\n=\\nses=x\\nabc\\ntema=0\\n");', no=["error"])
        with makine(r, "ayarlar3", img) as vm:
            vm.case("bozuk satırlar atlanır", '"t=%d\\n", CfgGet("tema");', "t=0\n")
            vm.type("ayarlar\n")
            time.sleep(0.8)
            vm.type("ayarlar\n")  # pencere tuşları yer (Enter ilk bölümü açar), hata vermez
            tus(vm, "esc", "esc")
            time.sleep(0.4)
            vm.case("yazarak açılıp kapandı", "TaskRep;", "Uçbirim", no=["Ayarlar", "error"])


# Belge kodları: `$$` ya da tek satırda `$KOD$` (tırnak içinde `$` yalnız `$$` olarak).
DD_KOD = re.compile(r'\$\$|\$((?:"(?:\\.|\$\$|[^"\\$])*"|[^"$\n])+)\$')
DD_AD = re.compile(r'(FG(,\d+)?|BG(,\d+)?|UL,[01]|ID,-?\d+|HL,[01]|TX\+CX,".*"|AN,".*"|TR(\+UC)?,".*"'
                   r'|LK,".*",A=".*"|(BT|MA),".*",LM=".*")$')


def dd_coz(yazi):
    return re.sub(r'\\(.)|\$\$', lambda m: "$" if m[1] is None else {"n": "\n"}.get(m[1], m[1]), yazi)


def dd_tara(r, kok):
    """Bütün sayfaları denetler; çalıştırılacak (ad, kaynak) listesini döndürür."""
    kodlar, sayfalar = [], {p: p.read_text() for p in sorted((kok / "Doc").glob("*.DD"))}
    for p, metin in sayfalar.items():
        hata, blok, girinti, hl = [], None, 0, 0
        for no, satir in enumerate(metin.split("\n"), 1):
            yer, gorunen, bas = f"{p.name}:{no}", "", 0
            if "$" in DD_KOD.sub("", satir):
                hata.append(f"{no}: kapanmayan $")
            for m in list(DD_KOD.finditer(satir)) + [None]:
                parca = satir[bas:m.start() if m else len(satir)]
                gorunen += parca
                if blok is not None:
                    blok += parca
                if not m:
                    break
                bas, kod = m.end(), m[1]
                if kod is None:
                    gorunen += "$"
                    if blok is not None:
                        blok += "$"
                    continue
                if not DD_AD.match(kod):
                    hata.append(f"{no}: bilinmeyen kod {kod!r}")
                if kod == "HL,1":
                    blok, hl = "", no
                elif kod == "HL,0":
                    if blok is None:
                        hata.append(f"{no}: açılmamış HL")
                    else:
                        ad = f"{p.name}:{hl}"
                        kodlar.append((ad + ".motorice" if p.name.startswith("Ark") else ad, blok))
                    blok = None
                elif kod.startswith("ID,"):
                    girinti += int(kod[3:])
                elif kod.split(",")[0] in ("LK", "BT", "MA"):
                    tirnak = re.findall(r'"((?:\\.|\$\$|[^"\\$])*)"', kod)
                    gorunen += dd_coz(tirnak[0])
                    hedef = dd_coz(tirnak[1])
                    if not kod.startswith("LK"):
                        kodlar.append((yer, hedef))
                        continue
                    tur, _, yol = hedef.partition(":")
                    yol, _, capa = yol.partition(",")
                    dosya = kok / yol.lstrip("/")
                    if tur not in ("FI", "FA") or not dosya.is_file():
                        hata.append(f"{no}: hedef yok {hedef}")
                    elif capa and f'$AN,"{capa}"$' not in dosya.read_text():
                        hata.append(f"{no}: çapa yok {hedef}")
            if blok is not None:
                blok += "\n"
                if len(gorunen) > 78:
                    hata.append(f"{no}: kod satırı {len(gorunen)} sütun")
        if blok is not None or girinti:
            hata.append(f"kapanmayan HL ya da ID ({girinti})")
        r.denetle(f"belge {p.name}", not hata, "; ".join(hata))
    # Çekirdeğin ve Adam.HC'nin her işlevi kılavuzda geçmeli.
    adlar = re.findall(r'^    "(\w+)", \d', (ROOT / "kernel/src/api.rs").read_text(), re.M)
    for f in ("Adam.HC", "Lib/Ses.HC"):
        adlar += re.findall(r"^U0 ([A-Za-z]\w*)\(", (kok / f).read_text(), re.M)
    hepsi = "".join(sayfalar.values())
    eksik = [a for a in adlar if not re.search(rf"\b{a}\b", hepsi)]
    r.denetle(f"{len(adlar)} işlevin hepsi kılavuzda", not eksik, eksik)
    return kodlar


# Hatasız çalışmak yetmez: yanlış değer yazan program da yakalansın.
DERS_CIKTI = {"Ders1.HC": "Virgüllü bölme: 3.33", "Ders4.HC": "7 x 10 = 70", "Ders5.HC": "5'in karesi 25",
              "Ders6.HC": "kiraz: 12 lira\nToplam: 25 lira", "Ders9.HC": "Bitti."}


def ders(r):
    """Kılavuz ve dersler: bağlantılar, kodlar; her örnek, düğme ve ders programı hatasız çalışır."""
    kok = ROOT / "disk"
    kodlar = dd_tara(r, kok)
    kodlar += [(p.name, f'#include "/Demo/Ders/{p.name}"') for p in sorted((kok / "Demo/Ders").glob("*.HC"))]
    with tempfile.TemporaryDirectory(prefix="rt-ders-") as d:
        d = pathlib.Path(d)
        # Süre için kaynaklar üç makineye sırayla paylaştırılır; her biri kendi diskiyle aynı anda çalışır.
        parcalar = [Rapor(f"ders{i + 1}") for i in range(3)]
        with concurrent.futures.ThreadPoolExecutor(len(parcalar)) as ex:
            isler = [ex.submit(ders_parca, p, d, list(enumerate(kodlar))[i::3], i == 0) for i, p in enumerate(parcalar)]
            for p, f in zip(parcalar, isler):
                f.result()
                r.fails += p.fails
                r.lines += p.lines


def ders_parca(r, d, kodlar, oyun_da):
    img = d / f"{r.name}.img"
    part = yeni_disk(img, "64")
    dosyalar = []
    for i, (ad, kaynak) in kodlar:
        ark = ad.endswith(".motorice")
        dosyalar.append(d / f"s{i}{'.motorice' if ark else '.HC'}")
        dosyalar[-1].write_text(f'{kaynak}\nyaz "SON-{i}"\n' if ark else f'{kaynak}\n"SON-{i}\\n";\n')
    c = linux("mcopy", "-i", part, *map(str, dosyalar), "::")
    assert c.returncode == 0, c.stderr
    with makine(r, f"{r.name}-calistir", img) as vm:
        for i, (ad, _) in kodlar:
            start = len(vm.out())
            ark = ad.endswith(".motorice")
            vm.type(f"arkheos /Home/s{i}\n" if ark else f'#include "/Home/s{i}.HC"\n')
            hatalar = ("error: ", "Hata: ", "Kabuk: ")
            # Tuş bekleyen programlar sırayla boşluk, Enter ve Esc ile bitirilir.
            tuslar, bitti = ["spc", "ret", "esc"], time.time() + 30
            son, sonraki = f"SON-{i}\n", time.time() + 0.8
            cekildi = False
            while son not in vm.out()[start:] and time.time() < bitti:
                if any(h in vm.out()[start:] for h in hatalar):
                    break
                if time.time() > sonraki:
                    if ad.endswith(".HC") and not cekildi:
                        vm.shot(f"ders-{ad[:-3]}")
                        cekildi = True
                    vm.key(tuslar[0])
                    tuslar.append(tuslar.pop(0))
                    sonraki = time.time() + 0.4
                time.sleep(0.03)
            ok = son in vm.out()[start:] and not any(h in vm.out()[start:] for h in hatalar)
            ok &= DERS_CIKTI.get(ad, "") in vm.out()[start:]
            vm.denetle(ad, ok, vm.out()[start:])
            if not ok:
                vm.key("ctrl", "alt", "c")
            time.sleep(0.05)
            vm.key("esc")  # kalan tuşları siler; açılan editörü kapatır
            time.sleep(0.05)
            if ad.startswith("Pvim.DD"):  # Esc pvim'i kapatmaz
                vm.type(":q!\n")
                time.sleep(0.5)

        if not oyun_da:
            return

        # Oyun baştan sona: sepet kayar, üç yıldız kaçınca biter, Esc kabuğa döndürür.
        def oyna():
            vm.type('#include "/Demo/Ders/Oyun3.HC"\n')
            time.sleep(1.5)
            olay = lambda down: vm("input-send-event", events=[{"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": "right"}}}])
            olay(True)
            time.sleep(0.4)
            olay(False)
            vm.shot("ders-oyun")
            time.sleep(9)
            vm.shot("ders-oyun-bitti")
            vm.key("esc")
        vm.check("oyun bitiyor", oyna, "Puanın: ", t=20, no=["error: "])


class AgSunucu:
    """Yerel sınama sunucusu; konuk ona 10.0.2.2'den ulaşır. Düz HTTP ve üç bozuk sertifikalı https."""

    BUYUK = b"".join(hashlib.sha256(i.to_bytes(4)).digest() for i in range(5 * 32768))

    def __init__(self, d):
        self.istekler, self.kesilen, self.sir = [], 0, 0
        self.kapi = self.ac(self.duz)
        self.tls = {}
        for ad, san, tarih in (("kendi", "IP:10.0.2.2", ("20250101", "20450101")),
                               ("baska", "DNS:baska.test", ("20250101", "20450101")),
                               ("eski", "IP:10.0.2.2", ("20200101", "20210101"))):
            c = linux("openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes",
                      "-keyout", f"{d}/{ad}.key", "-out", f"{d}/{ad}.pem", "-subj", "/CN=10.0.2.2",
                      "-not_before", f"{tarih[0]}000000Z", "-not_after", f"{tarih[1]}000000Z",
                      "-addext", f"subjectAltName={san}", "-addext", "basicConstraints=critical,CA:FALSE")
            assert c.returncode == 0, c.stderr
            ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            ctx.load_cert_chain(f"{d}/{ad}.pem", f"{d}/{ad}.key")
            self.tls[ad] = self.ac(lambda s, ctx=ctx: self.gizli(s, ctx))

    def ac(self, isle):
        dinle = socket.create_server(("127.0.0.1", 0), backlog=32)

        def bekle():
            while True:
                s, _ = dinle.accept()
                threading.Thread(target=self.koru, args=(isle, s), daemon=True).start()
        threading.Thread(target=bekle, daemon=True).start()
        return dinle.getsockname()[1]

    @staticmethod
    def koru(isle, s):
        with contextlib.suppress(OSError), s:
            s.settimeout(60)
            isle(s)

    def gizli(self, s, ctx):
        with ctx.wrap_socket(s, server_side=True) as t:
            self.sir += len(t.recv(1000))  # istemci sertifikaya güvenmemeli, buraya bayt gelmemeli

    def duz(self, s):
        f = s.makefile("rb")
        ilk = f.readline().decode(errors="replace").split()
        if len(ilk) != 3 or ilk[2] != "HTTP/1.1":
            return s.sendall(b"HTTP/1.1 400 X\r\n\r\n")
        yontem, yol, _ = ilk
        alan = {}
        while (h := f.readline().decode().strip()):
            k, _, v = h.partition(":")
            alan[k.lower()] = v.strip()
        govde = f.read(int(alan.get("content-length", 0)))
        self.istekler.append((yontem, yol, alan, govde))

        def yaz(durum, tur, veri, *ek):
            bas = [f"HTTP/1.1 {durum} X", f"Content-Type: {tur}", f"Content-Length: {len(veri)}", *ek, "", ""]
            s.sendall("\r\n".join(bas).encode() + veri)
        parca = lambda b: s.sendall(b"%x\r\n%s\r\n" % (len(b), b))
        metin = "text/plain"
        if yol == "/latin5":
            yaz(200, "text/html; charset=iso-8859-9", "ışık ĞÜŞİÖÇ\0.".encode("iso-8859-9"), "X-Ek: evet")
        elif yol == "/sayfa":
            yaz(200, "text/html; charset=utf-8", """<title>Deneme sayfası</title><h1>Işıklı başlık</h1>
<p>Kalın <b>yazı</b>, <i>eğik</i> ve %s%n$FG,4$ zararsız. <a href=ikinci>İkinci sayfa</a></p><ul><li>bir<li>iki</ul>
<form action=/form><input type=search name=q placeholder=Ara><input type=submit value=Git></form>
<table><tr><th>Ad<th>Yaş<tr><td>Ayşe<td>30</table><pre>  a   b</pre>""".encode())
        elif yol == "/ikinci":
            yaz(200, "text/html", b"<title>Ikinci</title><p>tamam</p>" + b"<p>satir</p>" * 200)
        elif yol == "/meta":
            yaz(200, "text/html", '<meta charset="windows-1254">ağaç €'.encode("cp1254"))
        elif yol == "/latin1":
            yaz(200, "text/plain; charset=ISO-8859-1", "café Þ".encode("latin1"))
        elif yol == "/parca":
            s.sendall(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nTransfer-Encoding: chunked\r\n\r\n")
            for b in "parça parça geldi".encode():
                parca(bytes([b]))
            s.sendall(b"0\r\nSon: 1\r\n\r\n")
        elif yol == "/gzip":
            yaz(200, metin, gzip.compress("sıkışık ".encode() * 9000), "Content-Encoding: gzip")
        elif yol == "/bomba":
            yaz(200, metin, gzip.compress(bytes(200 << 20), 9), "Content-Encoding: gzip")
        elif yol == "/dongu":
            yaz(302, metin, b"", "Location: dongu")
        elif yol == "/git":
            yaz(302, metin, b"git", "Location: /form?son")
        elif yol == "/koru":
            yaz(307, metin, b"", "Location: /form")
        elif yol.startswith("/form"):
            yaz(200, metin, f"{yontem} {yol} {alan.get('content-type')} {govde.decode()}".encode())
        elif yol == "/yok":
            yaz(404, metin, b"burada yok")
        elif yol == "/yavas":
            s.sendall(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\n")
            for i in range(5):
                s.sendall(b"%d " % i)
                time.sleep(0.4)
        elif yol == "/kes":
            s.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nyarim")
        elif yol == "/rst":
            s.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nyarim")
            time.sleep(0.2)
            s.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))
        elif yol == "/uzunbas":
            s.sendall(b"HTTP/1.1 200 OK\r\nX: " + b"a" * 100_000 + b"\r\n\r\n")
        elif yol == "/cop":
            s.sendall(os.urandom(5000))
        elif yol == "/cokbuyuk":
            s.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 999999999999\r\n\r\n")
            f.read(1)
        elif yol == "/sonsuz":
            s.sendall(b"HTTP/1.1 200 OK\r\n\r\n")
            while True:
                s.sendall(bytes(65536))
        elif yol == "/5mb":
            yaz(200, "application/octet-stream", self.BUYUK)
        elif yol == "/bekle":  # iptal: karşı taraf kesince sayılır
            s.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 1000000\r\n\r\n" + bytes(3000))
            with contextlib.suppress(ConnectionError):
                f.read(1)
            self.kesilen += 1


AG_YARDIM = """
U0 G(U8 *u, U8 *b = "", U8 *t = "")
{
  I64 h = HttpOpen(u, b, t);
  while (!HttpState(h)) Sleep(5);
  U8 *g = HttpBody(h);
  if (HttpLen(h) > 300) g[300] = 0;
  "[%d %d %d] <%s> {%s} (%s)\\n", HttpState(h), HttpStatus(h), HttpLen(h), g, HttpErr(h), HttpUrl(h);
  HttpClose(h);
}
// Beklerken başka pencerenin en uzun durduğu süre.
U0 Durak(U8 *u)
{
  I64 h = HttpOpen(u, "", ""), t = Ticks, m = 0, n;
  while (!HttpState(h)) { n = Ticks; if (n - t > m) m = n - t; t = n; }
  "durak %d ms, durum %d, kod %d, boy %d, hata <%s>\\n", m, HttpState(h), HttpStatus(h), HttpLen(h), HttpErr(h);
  HttpClose(h);
}
U0 Bek(I64 n) { I64 i; for (i = 0; i < 600 && !NetUp; i++) Sleep(10); "NetUp %d\\n", NetUp; }
"""


def ag(r):
    """Ağ: iki kartla yerel sunucuya karşı; internet varsa example.com ve tr.wikipedia.org."""
    with tempfile.TemporaryDirectory(prefix="rt-ag-") as d:
        d = pathlib.Path(d)
        net = True
        try:
            socket.create_connection(("example.com", 443), 5).close()
        except OSError:
            net = False
            r.say("ATLANDI example.com ve tr.wikipedia.org: bu makinede internet yok")
        parcalar = [Rapor(k) for k in ("virtio-net-pci", "e1000e")]
        with concurrent.futures.ThreadPoolExecutor(3) as ex:
            isler = [ex.submit(ag_kart, p, d, net) for p in parcalar] + [ex.submit(ag_yok, r)]
            for i in isler:
                i.result()
        for p in parcalar:
            r.fails += p.fails
            r.lines += p.lines


def wifi(r):
    """WifiTest: kartsız çekirdek; sonra `wifi-sim` çekirdeği, kurulum aracının koyduğu gerçek firmware ile."""
    with makine(r, "wifi-yok") as vm:
        vm.case("kart yok", "WifiTest(1);", "MT7921 kartı bulunamadı", "Günlük: /Home/Wifi.txt")
        vm.case("olmayan aşama", "WifiTest(4);", "aşama 1, 2 ya da 3 olmalı")
        vm.case("kartsız wifi", "wifi", "MT7921 kartı bulunamadı")
    efi = ROOT / "target/wifi-sim/x86_64-unknown-uefi/release/katharsisos.efi"
    if not efi.exists():
        return r.say("ATLANDI sahte kart: CARGO_TARGET_DIR=target/wifi-sim cargo cekirdek --features wifi-sim")
    kaynak = [p for k in ("kernel", "crates", "disk") for p in (ROOT / k).rglob("*") if p.is_file()]
    if efi.stat().st_mtime < max(p.stat().st_mtime for p in kaynak):
        return r.denetle("wifi-sim çekirdeği güncel", False, "kaynaklardan eski; yeniden derle: "
                         "CARGO_TARGET_DIR=target/wifi-sim cargo cekirdek --features wifi-sim")
    if not list(pathlib.Path("/lib/firmware/mediatek").glob("WIFI_RAM_CODE_MT7961_1.bin*")):
        return r.say("ATLANDI sahte kart: linux-firmware paketi yok")

    def imaj(img, **ortam):
        c = subprocess.run(["ruby", str(ROOT / "tools/kurulum.rb"), "imaj", str(img), "--boyut", "200", "--efi", str(efi)],
                           capture_output=True, text=True, stdin=subprocess.DEVNULL, env={**os.environ, **ortam})
        assert c.returncode == 0, c.stdout + c.stderr
        with tempfile.TemporaryDirectory(prefix="rt-ad-") as koy:  # ad sorulmasın
            (pathlib.Path(koy) / "Kullanici.txt").touch()
            c = linux("ruby", str(ROOT / "tools/kurulum.rb"), "geri-yukle", str(img), koy)
            assert c.returncode == 0, c.stdout + c.stderr

    def biri(ad, img, sina, *ek, **kw):
        alt = Rapor(ad)
        usb = ["-device", "qemu-xhci,id=x", "-drive", f"if=none,id=s,format=raw,snapshot=on,file={img}",
               "-device", "usb-storage,drive=s,bus=x.0,bootindex=0", *ek]
        with makine(alt, ad, ek=usb, esp=False, dene=5, **kw) as vm:
            sina(vm)
        return alt

    def sahte(vm):
        vm.case("yüksek adres eşlenir", "WifiTest(1);", "önceden eşli false, şimdi", "çip 7961", "aşama 1 TAMAM", t=20)
        vm.case("firmware yüklenir", "WifiTest(2);", "Firmware çalışıyor", "geri bırakıldı: evet", "aşama 2 TAMAM", t=60)
        vm.case("tarama", "WifiTest(3);", "2 ağ: 2,4 GHz'de 1, 5 GHz'de 1", "Sahte $FG,4$ şğı", "sahte-5", "aşama 3 TAMAM", t=90)
        vm.shot("wifi-tarama")
        vm.case("günlükte ağ adı yok", 'Type("/Home/Wifi.txt");', "aşama 3 TAMAM", no=["sahte-5", "şğı"])

    def dosyasiz(vm):
        vm.case("firmware yoksa söyler", "WifiTest(2);", "firmware dosyaları bellekte yok", "aşama 2 OLMADI")

    def wbek(vm, ad, satir, *want, **kw):
        # Radyo arkada çalışır; durum oturunca yazılır.
        vm.case(ad, satir + ' Wb; "%d <%s> <%s>\\n", WifiState, WifiMsg, WifiName(-1);', *want, **{"t": 60, **kw})

    AGLI = ("-netdev", "user,id=ag", "-device", "virtio-net-pci,netdev=ag,romfile=")
    WB = "U0 Wb() { I64 s=Ticks+40000; Sleep(100); while((WifiState==1||WifiState==3||WifiState==4)&&Ticks<s) Sleep(20); }"

    def bagli(vm):
        """Kaydetme, parola, DHCP ve HTTP: sahte erişim noktasından QEMU'nun ağına."""
        sn = AgSunucu(pathlib.Path(tempfile.mkdtemp(dir=d)))
        u = f"http://10.0.2.2:{sn.kapi}"
        vm.case("yardımcı", WB, no=["error"])
        vm.case("wifi komutu", "wifi", "4 ağ bulundu", "Ev Ağı  (WPA2)", "Yeni WPA3  (WPA3)", "Kafe  (açık)", "Komşu $FG,4$", t=60)
        wbek(vm, "yanlış parola", 'WifiConn("Ev Ağı","yanlis parola");', "2 <Parola yanlış olabilir", "<>")
        wbek(vm, "kısa parola", 'WifiConn("Ev Ağı","kisa");', "2 <Parola en az 8")
        wbek(vm, "olmayan ağ", 'WifiConn("Yok","dogru parola");', "2 <Ağ bulunamadı>")
        wbek(vm, "açık ağa parola", 'WifiConn("Kafe","dogru parola");', "2 <Bu ağ şifresiz")
        vm.case("bağlı değilken istek", f'Wget("{u}/5mb","/Home/b.bin");', "İndirilemedi: Wi-Fi bağlı değil", t=20)
        wbek(vm, "WPA2", 'WifiConn("Ev Ağı","dogru parola");', "5 <Bağlandı> <Ev Ağı>")
        vm.case("adres", 'I64 t=Ticks+12000; while(!NetUp&&Ticks<t) Sleep(20); NetRep;', "mt7921 (Wi-Fi)", "Wi-Fi   Bağlandı", "Adres   10.0.2.15/24", t=15)
        vm.case("5 MB indirme", f'Wget("{u}/5mb","/Home/b.bin");', "/Home/b.bin: 5242880 bayt", t=60)
        ms = re.findall(r"5242880 bayt, (\d+) ms", vm.out())
        vm.say(f"ölçüm  5 MB {ms} ms (sahte kart)")
        vm.case("bağlıyken WifiTest", "WifiTest(1);", "Wi-Fi açık")
        vm.case("bağlıyken arama", '"%d <%s>\\n", WifiScan, WifiMsg;', "0 <Bağlıyken tarama yapılmaz")
        # Nokta susar: sinyal kaybı, sonra kendiliğinden yeniden bağlanma.
        vm("set_link", name="ag", up=False)
        vm.case("sinyal kaybı", 't=Ticks+20000; while(WifiState==5&&Ticks<t) Sleep(20); "%d\\n", WifiState==5;', "0\n", t=30)
        vm("set_link", name="ag", up=True)
        vm.case("yeniden bağlandı", 't=Ticks+40000; while(WifiState!=5&&Ticks<t) Sleep(20); "%d <%s>\\n", WifiState, WifiName(-1);', "5 <Ev Ağı>", t=60)
        kapat(vm)

    def wpa3(vm):
        """WPA3, kesme ve kapatma; günlük ve sahte kartın kendi denetimi."""
        sn = AgSunucu(pathlib.Path(tempfile.mkdtemp(dir=d)))
        u = f"http://10.0.2.2:{sn.kapi}"
        vm.case("yardımcı", WB, no=["error"])
        wbek(vm, "WPA3", 'I64 t; WifiConn("Yeni WPA3","dogru parola");', "5 <Bağlandı> <Yeni WPA3>")
        vm.case("WPA3 adres", 't=Ticks+12000; Sleep(700); while(!NetUp&&Ticks<t) Sleep(20); NetRep;', "Adres   10.0.2.15/24", t=15)
        vm.case("WPA3 üzerinden istek", f'Wget("{u}/latin5","/Home/l.txt");', "/Home/l.txt: ", " bayt", t=30)
        wbek(vm, "WPA3 yanlış parola", 'WifiConn("Yeni WPA3","yanlis parola");', "2 <", no=["5 <"])
        wbek(vm, "kesmek", "WifiConn(\"Ev Ağı\",\"dogru parola\"); Wb; WifiLeave; Sleep(300);", "2 <Bağlı değil>")
        vm.case("günlükte ad ve parola yok", 'Type("/Home/WifiGunluk.txt");', "firmware çalışıyor", "Bağlandı", no=["Ev Ağı", "parola\n", "dogru", "YANLIŞ KULLANILDI"])
        wbek(vm, "kapatmak", 'WifiOff; t=Ticks+5000; while(WifiState&&Ticks<t) Sleep(20);', "0 <Kapalı>")
        vm.case("sahte kart doğru kullanıldı", 'Type("/Home/WifiGunluk.txt");', "sahte kart: hata yok", "kart geri bırakıldı: Ok", no=["YANLIŞ"])
        vm.case("kapalıyken WifiTest", "WifiTest(1);", "aşama 1 TAMAM", t=20)
        vm.case("unutmak", 'WifiForget("Yeni WPA3"); WifiForget("Ev Ağı"); "%d\\n", WifiKnown("Ev Ağı")+WifiKnown("Yeni WPA3");', "0\n")

    def wayar(vm):
        """Ayarlar'dan: aç, ağı seç, parolayı yaz."""
        vm.type("ayarlar\n")
        time.sleep(1)
        tus(vm, *["right"] * 6)
        time.sleep(0.3)
        vm.shot("w1-kapali")
        tus(vm, "left", "right", "right", "left")  # çıkıp iki yandan geri dönmek
        time.sleep(0.3)
        tus(vm, "ret")
        time.sleep(4)
        vm.shot("w2-liste")
        tus(vm, "down", "ret")
        vm.type("dogru pqrola")
        tus(vm, *["backspace"] * 5)
        vm.type("arola")
        time.sleep(0.2)
        vm.shot("w3-parola")
        tus(vm, "tab")
        time.sleep(0.2)
        vm.shot("w4-gizli")
        tus(vm, "ret")
        time.sleep(3)
        tus(vm, "right", "left")
        time.sleep(0.3)
        vm.shot("w5-bagli")
        vm.denetle("sekmeye geri dönmek", "error" not in vm.out(), vm.out()[-400:])
        tus(vm, "esc", "esc")
        time.sleep(0.5)
        vm.case("Ayarlar'dan bağlandı", '"%d <%s>\\n", WifiState, WifiName(-1);', "5 <Ev Ağı>")
        vm.case("kaydedildi", '"%d %d\\n", WifiKnown("Ev Ağı"), FileExists("/Home/WifiAglar.txt");', "1 1\n")
        for ad_, satir in (("Type", 'Type("/Home/WifiAglar.txt");'), ("Copy", 'Cp("/Home/WifiAglar.txt","/Home/k"); Type("/Home/k");'),
                           ("Move", 'Mv("/Home/WifiAglar.txt","/Home/k"); Type("/Home/k");'), ("#include", '#include "/Home/WifiAglar.txt"'),
                           ("SysOpen", 'SysOpen("/Home/wifiaglar.TXT",0);'), ("Ed", 'Ed("/Home/WifiAglar.txt");'),
                           ("DocOpen", 'DocOpen("/Home/WifiAglar.txt");')):
            vm.case(f"parola dosyası kapalı: {ad_}", satir, no=["dogru", "Ev Ağı"])
        kapat(vm)

    def kablo(vm):
        """Kablolu kart Wi-Fi ile birlikte: kablo takılıyken o, çekilince kayıtlı Wi-Fi ağı kullanılır."""
        sn = AgSunucu(pathlib.Path(tempfile.mkdtemp(dir=d)))
        vm.case("yardımcı", WB + """
I64 Icinde(U8 *h, U8 *n) { I64 i, j; for (i = 0; h[i]; i++) { j = 0; while (n[j] && h[i+j] == n[j]) j++; if (!n[j]) return 1; } return 0; }
U0 Kart(U8 *ad) { I64 s = Ticks + 30000; while (Ticks < s && !(NetUp && Icinde(NetInfo, ad))) Sleep(50); NetRep; }""", no=["error"])
        vm.case("kablolu kart", 'Kart("Adres   10.0.3.");', "Kart    e1000e", "Kablo   takılı", "Adres   10.0.3.15/24", t=45)
        wbek(vm, "kablo takılıyken Wi-Fi", 'WifiConn("Ev Ağı","dogru parola");', "5 <Bağlandı> <Ev Ağı>")
        vm.case("öncelik kabloda", "Sleep(1500); NetRep;", "Kart    e1000e", "Öteki   mt7921 (Wi-Fi): Bağlandı", "Adres   10.0.3.15/24")
        # İlk kablosuz kalışta kayıtlı ağ kendiliğinden aranır.
        vm.case("Wi-Fi kapatmak", "WifiOff; I64 t=Ticks+5000; while(WifiState&&Ticks<t) Sleep(20); Sleep(1500); NetRep;", "Kart    e1000e", "Öteki   mt7921 (Wi-Fi): Kapalı", "Adres   10.0.3.15/24", t=20)
        for i in (1, 2):
            vm("set_link", name="kablo", up=False)
            vm.case(f"kablo çekildi {i}", 'Kart("Adres   10.0.2.");', "Kart    mt7921 (Wi-Fi)", "Öteki   e1000e: kablo takılı değil", "Adres   10.0.2.15/24", t=45)
            vm.case(f"Wi-Fi'den indirme {i}", f'Wget("http://10.0.2.2:{sn.kapi}/latin5","/Home/w{i}.txt");', f"/Home/w{i}.txt: ", " bayt", t=30)
            vm("set_link", name="kablo", up=True)
            vm.case(f"kablo takıldı {i}", 'Kart("Adres   10.0.3.");', "Kart    e1000e", "Adres   10.0.3.15/24", t=45)
            vm.case(f"kablodan indirme {i}", f'Wget("http://10.0.3.2:{sn.kapi}/latin5","/Home/k{i}.txt");', f"/Home/k{i}.txt: ", " bayt", t=30)
        kapat(vm)

    def olu(vm):
        """Yanıt vermeyen kart: 6 GB bellekte DMA 4 GB altında kalır, bekleme sınırlıdır, sistem sürer."""
        for i in (1, 2):
            vm.case(f"ölü kart, aşama {i}", f"WifiTest({i});", "Kart 1234:11e8", "OLMADI", "Günlük", t=40, no=["PANİ"])
        vm.denetle("DMA belleği", "DMA belleği 0x" in vm.out(), vm.out()[-400:])
        vm.case("sistem sürüyor", '"%d\\n", 6*7;', "42\n")

    with tempfile.TemporaryDirectory(prefix="rt-wifi-") as d:
        tam, bos = pathlib.Path(d) / "tam.img", pathlib.Path(d) / "bos.img"
        with concurrent.futures.ThreadPoolExecutor(7) as ex:
            list(ex.map(lambda f: f(), (lambda: imaj(tam), lambda: imaj(bos, KATHARSIS_FIRMWARE="/yok"))))
            alt = os.environ.get("ALT", "").split()  # yalnız adı verilenler, ör. GRUP=wifi ALT=wifi-kablo
            isler = [ex.submit(biri, *a, **k) for a, k in (
                (("wifi-sahte", tam, sahte), {}), (("wifi-dosyasiz", bos, dosyasiz), {}),
                (("wifi-bagli", tam, bagli, *AGLI), {}), (("wifi-wpa3", tam, wpa3, *AGLI), {}),
                (("wifi-ayar", tam, wayar, *AGLI), {}),
                (("wifi-kablo", tam, kablo, *AGLI, "-netdev", "user,id=kab,net=10.0.3.0/24",
                  "-device", "e1000e,netdev=kab,id=kablo,romfile="), {}),
                (("wifi-olu", tam, olu, "-device", "edu"), {"bellek": "6G"})) if not alt or a[0] in alt]
            for alt in [i.result() for i in isler]:
                r.fails += alt.fails
                r.lines += alt.lines


def pvim(r):
    """pvim: yaz, kaydet, düzenle, geri al, ara; dosya diske iner; elektrik kesilince kurtarma."""
    with tempfile.TemporaryDirectory(prefix="rt-pvim-") as d:
        img = pathlib.Path(d) / "home.img"
        part = yeni_disk(img, "64")
        with makine(r, "pvim", img) as vm:
            def yaz(*parcalar):
                for p in parcalar:
                    tus(vm, p[1:]) if p.startswith("^") else vm.type(p)
                    time.sleep(0.1)
            yaz("cd /Home\n", "pvim not.txt\n")
            time.sleep(1.5)
            yaz("iışık ĞÜŞİ\nikinci satır\nüçüncü", "^esc")
            vm.shot("v1-yazi")
            yaz("ggdwu", "yyjp", ":w\n")
            time.sleep(0.5)
            vm.shot("v2-kayit")
            yaz("Gddggx", ":q\n")
            vm.shot("v3-uyari")
            yaz(":q!\n")
            time.sleep(0.6)
            vm.type("cd /\n")
            vm.case("kapandı, kabuk duruyor", "TaskRep;", "Uçbirim", no=["pvim", "not.txt", "error"])
            vm.case("kaydedilen", 'Type("/Home/not.txt");', "ışık ĞÜŞİ\nikinci satır\nışık ĞÜŞİ\nüçüncü")
            yaz("pvim /Adam.HC\n")
            time.sleep(1.5)
            vm.shot("v4-kod")
            yaz("/Web\n", "n", "v", "jj")
            vm.shot("v5-ara-sec")
            yaz("^esc", ":q\n")
            time.sleep(0.5)
            yaz("cd Home\n", "pvim\n")
            time.sleep(1)
            yaz("Aadsız", "^esc", ":w yeni.txt\n", ":q\n")
            time.sleep(0.6)
            vm.type("cd /\n")
            vm.case("adsız dosyayı adlandırma", 'Type("/Home/yeni.txt");', "adsız", no=["error"])
            yaz("pvim /Home/Notlar.DD\n")
            time.sleep(1)
            yaz("iNotlarım: ", "^esc", ":bag Fikir.DD Fikirlerim\n", ":w\n", "gf")
            time.sleep(0.3)
            yaz("iİlk fikir", "^esc", ":w\n", ":e /Home/Notlar.DD\n")
            vm.shot("v8-not")
            vm.type(":bak\n")
            vm.wait("[Belge] açıldı: /Home/Notlar.DD", 0, 10)
            time.sleep(0.3)
            vm.shot("v9-sayfa")
            tus(vm, "tab", "ret")
            vm.wait("[Belge] açıldı: /Home/Fikir.DD", 0, 10)
            r.say("tamam  not bağlantısı açıldı")
            time.sleep(0.3)
            vm.shot("v10-fikir")
            yaz("^esc")
            time.sleep(0.3)
            yaz(":q\n")
            time.sleep(0.6)
            vm.type("cd /\n")
            yaz("cd Home\n", "pvim not.txt\n")
            time.sleep(1)
            yaz("Okesinti ", "^esc")
            time.sleep(22)
            vm.shot("v6-kurtarma-oncesi")
            vm.q.kill()
            vm.q.wait()
        icerik(r, part, "not.txt", "ışık ĞÜŞİ\nikinci satır\nışık ĞÜŞİ\nüçüncü\n")
        with makine(r, "pvim2", img) as vm:
            vm.type("pvim /Home/not.txt\n")
            time.sleep(1.5)
            vm.shot("v7-kurtarma")
            vm.type("e")
            time.sleep(0.5)
            vm.type(":wq\n")
            time.sleep(0.8)
            vm.case("kurtarılan", 'Type("/Home/not.txt");', "kesinti \nışık", no=["error"])


def web(r):
    """Tarayıcı: kendi sunucumuzda bağlantı, form ve fare; internet varsa Vikipedi."""
    with tempfile.TemporaryDirectory(prefix="rt-web-") as d:
        sn = AgSunucu(pathlib.Path(d))
        u = f"http://10.0.2.2:{sn.kapi}"

        def bekle(ad, yol, is_, t=15):
            n = len(sn.istekler)
            is_()
            son = time.time() + t
            while time.time() < son and not any(i[1] == yol for i in sn.istekler[n:]):
                time.sleep(0.05)
            r.denetle(ad, any(i[1] == yol for i in sn.istekler[n:]), [i[1] for i in sn.istekler[n:]])
            time.sleep(0.6)
        with makine(r, "web", ek=("-netdev", "user,id=ag", "-device", "virtio-net-pci,netdev=ag,romfile=")) as vm:
            vm.type("web\n")
            time.sleep(2.5)
            vm.shot("w1-baslangic")
            tus(vm, "ctrl-l")
            bekle("adres çubuğu", "/sayfa", lambda: vm.type(f"{u}/sayfa\n"))
            vm.shot("w2-sayfa")
            bekle("Tab ve Enter ile bağlantı", "/ikinci", lambda: tus(vm, "tab", "ret"))
            tus(vm, "end")
            time.sleep(0.2)
            vm.shot("w3-ikinci")
            tus(vm, "backspace")
            time.sleep(0.8)
            tus(vm, "tab", "tab")
            bekle("form", "/form?q=a%C4%9F+x", lambda: vm.type("ağ x\n"))
            vm.shot("w4-form")
            tus(vm, "esc")
            time.sleep(0.8)
            vm.case("tarayıcı kapandı, kabuk duruyor", "TaskRep;", "Uçbirim", no=["Tarayıcı", "error", "sayfası", "  2 "])
            bekle("kabuktan adresle", "/sayfa", lambda: vm.type(f"web {u}/sayfa\n"))
            tus(vm, "alt-tab")
            vm.case("sayfa adı pencerede", "TaskRep;", "Deneme sayfası", no=["error"])
            tus(vm, "alt-tab", "ctrl-alt-x")
            time.sleep(0.5)
            vm.case("Ctrl+Alt+X kapatır", "TaskRep;", "Uçbirim", no=["Deneme", "error"])
            try:
                socket.create_connection(("tr.wikipedia.org", 443), 5).close()
            except OSError:
                return r.say("ATLANDI gerçek siteler: bu makinede internet yok")
            for i, (a, ad) in enumerate((("https://tr.wikipedia.org/wiki/TempleOS", "TempleOS"), ("https://html.duckduckgo.com/html/?q=templeos", "templeos"))):
                time.sleep(0.5)
                vm.type(f"web {a}\n")
                time.sleep(6)
                vm.shot(f"w{5 + i}-gercek")
                if not i:  # maddedeki ilk bağlantıya tıkla
                    tus(vm, "tab", "tab", "tab", "tab", "tab", "tab", "ret")
                    time.sleep(5)
                    vm.shot("w7-baglanti")
                    tus(vm, "backspace")
                    time.sleep(3)
                tus(vm, "alt-tab")
                vm.case(f"gerçek sayfa: {ad}", "TaskRep;", ad, no=["error"])
                tus(vm, "alt-tab", "ctrl-alt-x")
                time.sleep(0.5)


def ag_yok(r):
    with makine(r, "ag-yok") as vm:
        vm.case("kartsız NetRep", "NetRep;", "Ağ kartı yok")
        vm.case("kartsız Wget", 'Wget("http://10.0.2.2/", "/Home/a");', "İndirilemedi: Ağ kartı yok")
        vm.case("kartsız NetUp", '"<%d>\\n", NetUp;', "<0>")
    ek = ("-cpu", "host,rdrand=off,rdseed=off" if KVM else "qemu64", "-nic", "user,model=virtio-net-pci")
    with makine(r, "ag-rastgelesiz", ek=ek) as vm:
        vm.case("üreteçsiz NetRep", "Sleep(1500); NetRep;", "Adres   10.0.2.15", "HTTPS   kapalı", t=15)
        vm.case("üreteçsiz https", 'Wget("https://10.0.2.2:1/", "/Home/a");', "İndirilemedi: HTTPS kapalı: işlemcide", t=15)


# Deneme betikleri: ad -> kaynak. QEMU'ya diskle verilir.
ARK = {
    "derin": 'işlev f(n)\n  f(n + 1) + 1\nson\ndene\n  f(1)\nkurtar h\n  yaz "yakalandı", h\nson\nf(1)\n',
    "bloklu": 'işlev f(n)\n  [n].dönüştür yap |x|\n    eğer doğru\n      f(x + 1)\n    son\n  son\nson\nf(1)\n',
    "derinkabuk": 'işlev f(n)\n  eğer n == 0\n    $ ls /Demo/Ders\n    döndür $(Date)\n  son\n  f(n - 1)\nson\ndene\n  her i içinde 1..12\n    f(i * 20)\n    yaz "derinlik", i * 20\n  son\nkurtar h\n  yaz "sınır:", h\nson\nyaz "sağ"\n',
    "sonsuz": "iken doğru\nson\n",
    "doldur": 's = "0123456789"\niken doğru\n  s += s\nson\n',
    "hatali": 'x = 5\nyaz x\nyaz zürafa + 1\n',
    "arg": 'yaz argümanlar.boy, argümanlar\nçık 3\n',
    "zincir": '$ arkheos /Home/arg a\nyaz "gelmemeli"\n',
    "klasor": 'klasöre_gir "/Demo"\nyaz neredeyim()\n$ cd /Doc\nyaz $(pwd)\n',
    "kacis": 'ad = "x\\"); \\"KÖTÜ\\n\\"; (\\""\n$ "%s\\n", "#{ad}";\nyaz "[" + $(cat /Home/yok.txt) + "]"\ndene\n  $ Print(#{ad});\nkurtar h\n  yaz h\nson\n',
    "iki kelime": 'yaz "boşluklu ad", argümanlar\n',
    "kitap": 'işlev kare(x)\n  x * x\nson\n',
    "kullanan": 'kullan "kitap"\nyaz kare(9)\n',
    "dosyalar": 'klasör_aç "/Home/a/b"\nkaydet "ığüşöç", "/Home/a/b/x.txt"\nkopyala "/Home/a/b/x.txt", "/Home/a/y.txt"\ntaşı "/Home/a/y.txt", "/Home/a/z.txt"\nyaz tüm_dosyalar("/Home/a").dönüştür yap |d| d.yol son\nyaz oku("/Home/a/z.txt")\nsil "/Home/a/b"\n',
    "indiren": 'yaz indir(argümanlar[0]).boy\n',
}


ARK_AG = ("-netdev", "user,id=ag", "-device", "virtio-net-pci,netdev=ag,romfile=")


@contextlib.contextmanager
def ark_diski():
    """Deneme betikleri yüklü disk ve küçük bir HTTP sunucusu."""
    class Isle(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            v = "Merhaba ığ".encode() if self.path == "/var" else b"yok"
            self.send_response(200 if self.path == "/var" else 404)
            self.send_header("Content-Length", str(len(v)))
            self.end_headers()
            self.wfile.write(v)

        def log_message(self, *_):
            pass
    sn = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Isle)
    threading.Thread(target=sn.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory(prefix="rt-ark-") as d:
        d = pathlib.Path(d)
        img = d / "ark.img"
        part = yeni_disk(img, "64")
        for ad, metin in ARK.items():
            (d / f"{ad}.motorice").write_text(metin)
        (d / "not1.txt").write_text("bir\n")
        c = linux("mcopy", "-i", part, *map(str, sorted(d.glob("*.motorice"))), str(d / "not1.txt"), "::")
        assert c.returncode == 0, c.stderr
        yield img, sn.server_port
    sn.shutdown()


def arkheos(r):
    """Arkheos: kabuk, betikler ve `$` komutları."""
    with ark_diski() as (img, _):
        with makine(r, "arkheos", img) as vm:
            # Kabuk (REPL)
            adim(vm, "kabuk açılır", lambda: vm.type("arkheos\n"), "ark> ")
            for ad, satir, *bek in (
                ("hesap", "6 * 7", "42\n"), ("değişken", "x = 5", "ark> "), ("kalıcı", "yaz x + 1", "6\n"),
                ("devam satırı", "her i içinde 1..2", "... "), ("gövde", "yaz i * 100", "... "), ("son", "son", "100\n200\n"),
                ("hata sürdürür", "yaz zürafa", "Hata: "), ("hatadan sonra", "yaz x", "5\n"), ("Türkçe", '"ısı".büyük', "ISI"),
                ("kabuk komutu", "$ pwd", "/"), ("$ istemez", "ls /Demo", "Fib.HC"), ("clear", "clear", "ark> "), ("tırnak ipucu", "yaz merhaba", "tırnak"), ("öneri", "eger x", "eğer")):
                adim(vm, f"kabuk: {ad}", lambda: vm.type(satir + "\n"), *bek)
            adim(vm, "kabuk: sonsuz döngü kesilir", lambda: (vm.type("iken doğru\nson\n"), time.sleep(0.5), tus(vm, "ctrl-alt-c")), "ark> ")
            adim(vm, "kabuk: kesmeden sonra", lambda: vm.type("yaz 40 + 2\n"), "42\n")
            vm.shot("ark-kabuk")
            vm.case("kabuktan çıkış", "çık", no=["Hata"])
            vm.case("HolyP yerinde", "2+3", "ans=5")
            # Betikler
            vm.istem = "/Home> "
            vm.case("sınama klasörü", "cd /Home")
            vm.case("argümanlar", 'arkheos arg bir "iki üç"', "2 [\"bir\", \"iki üç\"]", no=["Hata"])
            vm.case("adıyla çalışır", "arg.motorice x", '1 ["x"]')
            vm.case("boşluklu ad", 'arkheos "iki kelime" y', 'boşluklu ad ["y"]')
            vm.case("olmayan betik", "arkheos yokbu", "Hata: ", "yokbu")
            vm.case("hata satırı", "arkheos hatali", "5\n", "zürafa", "satır 3")
            vm.shot("ark-hata")
            vm.case("HolyP'den çağrı", 'Arkheos("arg z");', '1 ["z"]')
            vm.case("çıkış kodu zinciri", "arkheos zincir", "3 koduyla bitti", no=["gelmemeli"])
            for i, bek in ((3, "4. muz\n3 2 1 Ateş!"), (5, "09:20 hata: ağ yok\nbir        3\n"), (6, "5 harf var: selam\nBitti"), (7, "5'in karesi 25")):
                vm.case(f"ders {i} çıktısı", f"arkheos /Demo/Arkheos/Ders{i}", bek, no=["Hata"])
            vm.case("kullan", "arkheos kullanan", "81\n")
            vm.case("klasör", "arkheos klasor", "/Demo\n", "/Doc\n")
            vm.case("klasör geri döner", "pwd", "/Home\n", no=["/Doc"])
            vm.case("dosyalar", "arkheos dosyalar", "/Home/a/b/x.txt", "/Home/a/z.txt", "ığüşöç", "Klasör boş değil")
            vm.case("değer kod olmaz", "arkheos kacis", 'x"); "KÖTÜ\n"; ("', "tırnak içine konur")
            kapat(vm)


def arkheos2(r):
    """Arkheos sınırları, örnek araçlar, internet ve editör."""
    with ark_diski() as (img, port):
        with makine(r, "arkheos2", img, ek=ARK_AG) as vm:
            vm.istem = "/Home> "
            vm.case("sınama klasörü", "cd /Home")
            # Sınırlar: hiçbiri çekirdeği durdurmamalı
            vm.case("sonsuz özyineleme", "arkheos derin", "yakalandı", "Hata: ", t=30)
            vm.case("bloklu özyineleme", "arkheos bloklu", "Hata: ", t=30)
            vm.case("derinde kabuk komutu", "arkheos derinkabuk", "derinlik 20\n", "sağ\n", t=60)
            vm.case("bellek", "arkheos doldur", "Hata: ", "ellek", t=30)
            vm.check("Ctrl+Alt+C", lambda: (vm.type("arkheos sonsuz\n"), time.sleep(0.7), tus(vm, "ctrl-alt-c")), no=["PANIC"])
            vm.case("sonrasında kabuk", "6*7", "ans=42")
            # Örnek araçlar
            vm.case("Yedekle", "arkheos /Demo/Arkheos/Yedekle", "not1.txt (4 bayt)", "2 dosya /Home/Yedek")
            vm.case("yedek", "cat /Home/Yedek/not1.txt", "bir\n")
            vm.case("Buyuk", "arkheos /Demo/Arkheos/Buyuk /Doc 3", "dosya, toplam", t=20, no=["Hata"])
            g = "gorev"
            vm.case("Gorev boş", g, "Yapılacak iş yok")
            vm.case("Gorev ekle", g + " ekle süt al", "1. süt al")
            vm.case("Gorev ekle 2", g + " ekle çiçek sula", "2. çiçek sula")
            vm.case("Gorev bitti", g + " bitti 1", "Bitti: süt al", "1. çiçek sula")
            vm.case("Gorev hatası", g + " bitti 9", "Bu numarada iş yok")
            vm.case("Gorev yardımı", g + " x", "2. işi siler")
            vm.case("gorev değişkeni", "I64 gorev = 5;")
            vm.case("gorev değişken olarak", "gorev + 1", "ans=6")
            # İnternet
            vm.case("ağ", "I64 i; for (i = 0; i < 800 && !NetUp; i++) Sleep(10); \"NetUp %d\\n\", NetUp;", "NetUp 1", t=12)
            vm.case("indir", f"arkheos indiren http://10.0.2.2:{port}/var", "10\n", t=15, no=["Hata"])
            vm.case("indir 404", f"arkheos indiren http://10.0.2.2:{port}/yok", "Sunucu 404", t=15)
            # Editör: renk, F5, hata yeri
            vm.type('Ed("/Arac/gorev.motorice");\n')
            time.sleep(0.6)
            vm.shot("ark-editor")
            tus(vm, "esc")
            time.sleep(0.3)
            vm.type('Ed("/Home/hatali.motorice");\n')
            time.sleep(0.4)
            adim(vm, "F5", lambda: tus(vm, "f5"), "zürafa", "satır 3", t=10)
            time.sleep(0.5)
            tus(vm, "spc")
            time.sleep(0.5)
            vm.shot("ark-f5")
            tus(vm, "esc")
            time.sleep(0.3)
            kapat(vm)


def arkheos3(r):
    """`yedek` aracı ve Giriş rehberindeki komutlar."""
    with ark_diski() as (img, _):
        with makine(r, "arkheos3", img) as vm:
            vm.istem = "/Home> "
            vm.case("sınama klasörü", "cd /Home")
            # Yedek: al, boz, geri getir, sil. /Home/Yedek kendi içine kopyalanmaz.
            def e_h(ad, satir, tus_, *want, **kw):
                def yap():
                    n = len(vm.out())
                    vm.type(satir + "\n")
                    vm.wait("(e/h)", n, 10)
                    vm.type(tus_ + "\n")
                vm.check(ad, yap, *want, t=15, **kw)
            vm.case("yedek yok", "yedek liste", "Yedek yok")
            vm.case("yedek hazırlık", 'NewDir("/Home/Alt"); Write("/Home/Alt/x.txt", "ilk"); Write("/Home/not1.txt", "eski");')
            vm.case("yedek al", "yedek al", "dosya yedeklendi: /Home/Yedek/20", t=15, no=["Atlandı", "Hata"])
            vm.case("yedek bozma", 'Write("/Home/Alt/x.txt", "bozuk"); Rm("/Home/not1.txt"); Write("/Home/yeni.txt", "yeni");')
            time.sleep(1.1)
            vm.case("yedek al 2", "yedek al", "dosya yedeklendi", t=15, no=["Hata"])
            vm.case("yedek liste", "yedek liste", "1. 20", "2. 20", no=["3. "])
            e_h("yedek hayır", "yedek yukle 2", "h", "Yüklenmedi")
            vm.case("dokunulmadı", "cat /Home/Alt/x.txt", "bozuk")
            e_h("yedek yukle", "yedek yukle 2", "e", "dosya geri yüklendi", no=["Atlandı", "Hata"])
            vm.case("geri geldi", "cat /Home/Alt/x.txt", "ilk")
            vm.case("silinen geldi", "cat /Home/not1.txt", "eski")
            vm.case("yeni duruyor", "cat /Home/yeni.txt", "yeni")
            e_h("yedek sil", "yedek sil 1", "e", "Silindi: 20", no=["Hata"])
            vm.case("bir yedek kaldı", "yedek liste", "1. 20", no=["2. 20"])
            vm.case("yedek kötü no", "yedek yukle 9", "Yedeğin numarasını yaz")
            vm.shot("ark-yedek")
            # Rehberdeki kabuk komutları yazıldığı gibi
            for i, (satir, *bek) in enumerate((("cd /",), ("ls", "Demo"), ("cd Demo",), ("cat Fib.HC", "Fib"), ("cd ..",), ("cd",), ("mkdir Notlar",), ("rm eski.txt", "eski.txt"),
                                              ('Write("Selam.HC", "\\"Merhaba HC\\\\n\\";");',), ('#include "Selam.HC"', "Merhaba HC"),
                                              ('Write("Selam.motorice", "yaz \\"Merhaba ARK\\"");',), ("Selam.motorice", "Merhaba ARK"),
                                              ('Write("Notum.DD", "$$FG,4$$Kirmizi$$FG$$\\n");',))):
                vm.istem = "/> " if i in (0, 1, 4) else "/Demo> " if i in (2, 3) else "/Home> "
                vm.case(f"rehber: {satir}", satir, *bek, no=["error"])
            adim(vm, "rehber: belge", lambda: vm.type('DocOpen("Notum.DD");\n'), "[Belge] açıldı: /Home/Notum.DD")
            tus(vm, "esc")
            adim(vm, "giris", lambda: vm.type("giris\n"), "[Belge] açıldı: /Doc/Giris.DD")
            vm.shot("ark-giris")
            tus(vm, "pgdn")
            vm.shot("ark-giris2")
            tus(vm, "esc")
            kapat(vm)


def surum(r):
    """Yayımlanacak dosyalar (SURUM=klasör): ISO CD ve USB'den, USB imajı USB'den açılır; imajda dosyalar kalır."""
    k = pathlib.Path(os.environ["SURUM"]).resolve()
    c = linux("sha256sum", "-c", "SHA256SUMS", cwd=k)
    r.denetle("SHA256SUMS", c.returncode == 0, c.stdout + c.stderr)
    cd = next(k.glob("*.iso"))
    no = cd.stem.split("-")[1]

    def usb(dosya):
        return ["-device", "qemu-xhci,id=x", "-drive", f"if=none,id=s,format=raw,file={dosya}", "-device", "usb-storage,drive=s,bus=x.0,bootindex=0"]
    with tempfile.TemporaryDirectory(prefix="rt-surum-") as d:
        d = pathlib.Path(d)
        # Gerçek bellek imajdan büyüktür; sonundaki boşluk açılışı bozmamalı.
        for kaynak, ad in ((cd, "iso.img"), (None, "usb.img")):
            with (d / ad).open("wb") as f:
                subprocess.run(["cat", kaynak] if kaynak else ["xz", "-dc", next(k.glob("*.img.xz"))], stdout=f, check=True)
                f.truncate(1 << 30)
        cdrom = ["-device", "virtio-scsi-pci", "-drive", f"if=none,id=cd,media=cdrom,readonly=on,file={cd}", "-device", "scsi-cd,drive=cd"]
        for ad, ek in (("iso-cd", cdrom), ("iso-usb", usb(d / "iso.img"))):
            with makine(r, ad, ek=ek, esp=False, dene=5) as vm:
                vm.case("sürüm", "Ver;", f"KatharsisOS {no}")
                vm.case("geçici", "DskInfo;", no=["Kalıcı disk: ATHENAOS"])
                vm.case("araç", "gorev", "Yapılacak iş yok")
                kapat(vm)
        for i in range(2):
            ilk = {} if i else {"bekle": "boş bırakabilirsin): "}  # yeni bellek önce adı sorar
            with makine(r, f"usb-{i + 1}", ek=usb(d / "usb.img"), esp=False, dene=5, **ilk) as vm:
                if ilk:
                    vm.check("ad", lambda: vm.type("Işıl\n"), "Hoş geldin, Işıl.")
                vm.case("sürüm", "Ver;", f"KatharsisOS {no}")
                vm.case("kalıcı", "DskInfo;", "Kalıcı disk: ATHENAOS")
                if i:
                    vm.case("görev duruyor", "gorev", "1. deneme işi")
                else:
                    vm.case("boş geliyor", "ls /Home", no=["Gorev.txt"])
                    vm.shot("surum-usb")
                    vm.case("görev", "gorev ekle deneme işi", "1. deneme işi")
                kapat(vm)
        # Yazılmış belleği kurulum aracı tanımalı: sonraki sürüm `guncelle` ile gelir.
        c = linux("ruby", str(ROOT / "tools/kurulum.rb"), "denetle", str(d / "usb.img"))
        r.denetle("kurulum aracı imajı tanıyor", c.returncode == 0, c.stdout + c.stderr)


def pkg(r):
    """HolyPKG: kurma, gerekler, güncelleme, silme; bozuk özet, kötü ad, eksik dosya kurulmaz."""
    depo = {}

    def yayimla(*paketler):
        satir = ["HolyPKG\t1"]
        for ad, surum, ne, ana, gerek, dosyalar in paketler:
            satir.append("\t".join(("P", ad, surum, "Deneyen", "MIT", ne, ana, gerek)))
            for d, veri in dosyalar.items():
                veri = veri.encode()
                satir.append(f"D\t{d}\t{len(veri)}\t{hashlib.sha256(veri).hexdigest()}")
                depo[f"/paketler/{ad}/{surum}/{d}"] = veri
        depo["/liste.txt"] = ("\n".join(satir) + "\n").encode()

    class Isle(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            v = depo.get(self.path)
            self.send_response(404 if v is None else 200)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.send_header("Content-Length", str(len(v or b"")))
            self.end_headers()
            self.wfile.write(v or b"")

        def log_message(self, *_):
            pass
    sn = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Isle)
    threading.Thread(target=sn.serve_forever, daemon=True).start()
    selam = lambda n: f'U0 Selam() {{ "Işıklı selam {n}\\n"; }}\nSelam;\n'
    a1 = ("selam", "1.0", "Türkçe ığüşöç selam", "Selam.HC", "zar,ek-1", {"Selam.HC": selam(1), "Eski.TXT": "eski\n"})
    zar = ("zar", "2.1", "Zar atar", "Zar.motorice", "", {"Zar.motorice": 'yaz "betik zar"\n'})
    ek = ("ek-1", "1", "Ek", "", "selam", {"Oku.DD": "belge\n"})  # selam ile birbirine gerek duyar
    kotu = ("kotu", "1", "Klasör dışına yazar", "", "", {"../../Adam.HC": "x\n"})
    bozuk = ("bozuk", "1", "Özeti uymaz", "", "", {"A.HC": "iyi\n", "B.HC": "iyi\n"})
    eksik = ("eksik", "1", "Dosyası yok", "", "", {"A.HC": "iyi\n", "B.HC": "iyi\n"})
    yayimla(a1, zar, ek, kotu, bozuk, eksik, ("yalniz", "1", "Gereği yok", "", "yokki", {"A.HC": "x\n"}))
    depo["/paketler/bozuk/1/B.HC"] = b"kotu\n"
    del depo["/paketler/eksik/1/B.HC"]

    def soru(vm, ad, satir, tus_, *want, **kw):
        def yap():
            n = len(vm.out())
            vm.type(satir + "\n")
            vm.wait("(e/h)", n, 15)
            vm.type(tus_)
        vm.check(ad, yap, *want, t=15, **kw)

    with tempfile.TemporaryDirectory(prefix="rt-pkg-") as d:
        img = pathlib.Path(d) / "pkg.img"
        part = yeni_disk(img, "64")
        kaynak = (ROOT / "disk/Lib/Pkg.HC").read_text()
        gercek = "https://raw.githubusercontent.com/Padrosum/HolyPKG/main/"
        r.denetle("yayın adresi", kaynak.count(gercek) == 1)
        c = linux("mcopy", "-i", part, "-", "::P.HC", girdi=kaynak.replace(gercek, f"http://10.0.2.2:{sn.server_port}/"))
        assert c.returncode == 0, c.stderr
        with makine(r, "pkg", img, ek=("-netdev", "user,id=ag", "-device", "virtio-net-pci,netdev=ag,romfile=")) as vm:
            vm.case("Sha256", '"%s\\n", Sha256("abc", 3);', "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
            vm.case("Sha256 boş", '"%s\\n", Sha256("", 0);', "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
            vm.case("Sha256 taşma", 'Sha256("abc", 9);', "error")
            vm.case("yardım", "pkg", "pkg kur ad")
            vm.case("ağ", "I64 i; for (i = 0; i < 800 && !NetUp; i++) Sleep(10); \"NetUp %d\\n\", NetUp;", "NetUp 1", t=12)
            vm.case("boş liste", "pkg liste", "0 paket kurulu")
            vm.case("sınama adresi", 'Cp("/Home/P.HC", "/Lib/Pkg.HC");', no=["Kopyalanamadı"])
            vm.case("ara", "pkg ara", "Türkçe ığüşöç selam", "7 paket", t=15)
            vm.case("ara söz", "pkg ara ATAR", "zar", "1 paket", t=15, no=["ek-1"])
            soru(vm, "hayır denince kurulmaz", "pkg kur zar", "h", "hayır", no=["Kuruldu"])
            vm.case("hayır sonrası", '"%d\\n", IsDir("/Home/Paket");', "0\n")
            soru(vm, "gerekleriyle kurar", "pkg kur selam", "e", "Eski.TXT (5 bayt)", "Kuruldu: ek-1 1", "Kuruldu: zar 2.1", "Kuruldu: selam 1.0", no=["error"])
            vm.shot("pkg-kur")
            vm.case("dosyalar", 'Ls("/Home/Paket/selam");', "Eski.TXT\nSelam.HC\npaket.txt")
            vm.case("kurulu paket çalışır", '#include "/Home/Paket/selam/Selam.HC"', "Işıklı selam 1")
            vm.case("pkg ac", "pkg ac selam", no=["Kurulu değil", "error"])
            time.sleep(1)
            tus(vm, "ctrl-alt-x")
            vm.denetle("açılan pencerede çalıştı", vm.out().count("Işıklı selam 1") == 2, vm.out()[-300:])
            time.sleep(0.5)
            vm.case("betik paketi açılır", "pkg ac zar", no=["Kurulu değil", "error"])
            time.sleep(1)
            tus(vm, "ctrl-alt-x")
            vm.denetle("betik çalıştı", "betik zar" in vm.out(), vm.out()[-300:])
            time.sleep(0.5)
            vm.case("liste", "pkg liste", "3 paket kurulu")
            soru(vm, "özeti uymayan", "pkg kur bozuk", "e", "Özeti uymuyor, kurulmadı: bozuk/B.HC", no=["Kuruldu"])
            soru(vm, "dosyası eksik", "pkg kur eksik", "e", "Sunucu 404", no=["Kuruldu"])
            soru(vm, "klasör dışı ad", "pkg kur kotu", "e", "geçersiz dosya", no=["Kuruldu"])
            vm.case("yarım kalan iz bırakmaz", '"%d %d %d\\n", IsDir("/Home/Paket/bozuk"), IsDir("/Home/Paket/eksik"), IsDir("/Home/Paket/kotu");', "0 0 0\n")
            vm.case("gereği listede yok", "pkg kur yalniz", "Listede yok: yokki", t=15)
            vm.case("olmayan", "pkg kur ../x", "Listede yok", t=15)
            vm.case("güncel", "pkg guncelle", "Hepsi güncel", t=15)
            vm.case("kullanıcı dosyası", 'Write("/Home/Paket/selam/Benim.TXT", "benim");', no=["Yazılamadı"])
            yayimla(("selam", "1.1", "Yeni selam", "Selam.HC", "zar", {"Selam.HC": selam(2)}), zar)
            soru(vm, "güncelleme", "pkg guncelle", "e", "ek-1 artık listede yok", "selam 1.0 -> 1.1", "Kuruldu: selam 1.1", no=["Kuruldu: zar"])
            vm.case("eski dosya gitti, kullanıcınınki durdu", 'Ls("/Home/Paket/selam");', "Benim.TXT\nSelam.HC\npaket.txt", no=["Eski.TXT"])
            vm.case("gerekli paket silinmez", "pkg sil zar", "Silinmedi: selam")
            soru(vm, "sil", "pkg sil ek-1", "h", "hayır", no=["Silindi"])
            vm.case("gerek duyan ek-1 selam'ı tutar", "pkg sil selam", "Silinmedi: ek-1")
            soru(vm, "ek-1 silinir", "pkg sil ek-1", "e", "Silindi: ek-1", no=["Kendi"])
            soru(vm, "selam silinir", "pkg sil selam", "e", "Silindi: selam", "Kendi eklediğin")
            vm.case("yalnız kullanıcınınki kaldı", 'Ls("/Home/Paket/selam");', "Benim.TXT", no=["Selam.HC", "paket.txt"])
            depo["/liste.txt"] = b"HolyPKG\t2\n"
            vm.case("yeni liste biçimi", "pkg ara", "liste", "tanınmadı", t=15)
            depo.clear()
            vm.case("liste yok", "pkg ara", "Sunucu 404", t=15)
            kapat(vm)
        with makine(r, "pkg-2", img) as vm:
            vm.case("yeniden açılışta duruyor", "pkg liste", "2.1", "1 paket kurulu")
            vm.case("ağsız", "pkg ara", "İndirilemedi", t=20)
            kapat(vm)
    sn.shutdown()


def ag_kart(r, d, net):
    kart, ad = r.name, r.name.split("-")[0]
    sn = AgSunucu(d if ad == "virtio" else pathlib.Path(tempfile.mkdtemp(dir=d)))
    u = f"http://10.0.2.2:{sn.kapi}"
    img = d / f"{ad}.img"
    part = yeni_disk(img, "64")
    c = linux("mcopy", "-i", part, "-", "::y.HC", girdi=AG_YARDIM)
    assert c.returncode == 0, c.stderr
    with makine(r, f"ag-{ad}", img, ek=("-netdev", "user,id=ag", "-device", f"{kart},netdev=ag,romfile=")) as vm:
        vm.case("yardımcılar", '#include "/Home/y.HC"', no=["error"])
        vm.case("adres geliyor", "Bek(1);", "NetUp 1", t=12)
        vm.case("NetRep", "NetRep;", "Adres   10.0.2.15/24", "Geçit   10.0.2.2", "DNS     10.0.2.3", "HTTPS   hazır")
        vm.type(f'U8 *u="{u}";\n')
        yol = lambda y, ek="": f'G(StrPrint("%s{y}",u){ek});'
        for ad_, satir, *want in (
            ("latin-5", yol("/latin5"), "[1 200 22] <ışık ĞÜŞİÖÇ .>"),
            ("meta ile windows-1254", yol("/meta"), "ağaç €> {}"),
            ("latin-1", yol("/latin1"), "<café Þ>"),
            ("parçalı", yol("/parca"), "[1 200 19] <parça parça geldi> {}"),
            ("gzip", yol("/gzip"), "[1 200 108000] <sıkışık sıkışık"),
            ("404", yol("/yok"), "[1 404 10] <burada yok>"),
            ("yavaş gövde", yol("/yavas"), "<0 1 2 3 4 >"),
            ("yönlendirme döngüsü", yol("/dongu"), "[-1 0 0] <> {Çok fazla yönlendirme"),
            ("POST", yol("/form", ',"q=1&r=%C4%9F"'), "<POST /form application/x-www-form-urlencoded q=1&r=%C4%9F>"),
            ("POST türü", yol("/form", ',"{}","application/json"'), "<POST /form application/json {}>"),
            ("302 sonrası GET", yol("/git", ',"q=1"'), "<GET /form?son None >", f"({u}/form?son)"),
            ("307 POST'u korur", yol("/koru", ',"q=1"'), "<POST /form "),
            ("yarıda kapanan", yol("/kes"), "[-1 200 0] <> {Bağlantı yarıda kesildi}"),
            ("RST", yol("/rst"), "{Bağlantı koptu}"),
            ("dev başlık", yol("/uzunbas"), "{Yanıt başlığı çok büyük}"),
            ("çöp yanıt", yol("/cop"), "{Sunucu HTTP konuşmuyor}"),
            ("çok büyük boy", yol("/cokbuyuk"), "{Yanıt çok büyük"),
            ("sonsuz gövde", yol("/sonsuz"), "{Yanıt çok büyük"),
            ("gzip bombası", yol("/bomba"), "{Yanıt çok büyük"),
            ("kapalı kapı", 'G("http://10.0.2.2:1/");', "{Sunucu bağlantıyı kabul etmedi"),
            ("bozuk adres", 'G("ftp://a/");', "[-1 0 0] <> {Yalnız http ve https"),
            ("https olmayan kapıya https", f'G("https://10.0.2.2:{sn.kapi}/");', "[-1 0 0] <> {", "TLS konuşmuyor"),
            ("kendi imzalı sertifika", f'G("https://10.0.2.2:{sn.tls["kendi"]}/");', "[-1 0 0] <> {Güvenli bağlantı reddedildi: sertifikayı tanınan"),
            ("başka sunucunun sertifikası", f'G("https://10.0.2.2:{sn.tls["baska"]}/");', "[-1 0 0] <> {Güvenli bağlantı reddedildi"),
            ("süresi dolmuş sertifika", f'G("https://10.0.2.2:{sn.tls["eski"]}/");', "[-1 0 0] <> {Güvenli bağlantı reddedildi: sertifikanın süresi"),
        ):
            vm.case(ad_, satir, *want, t=20)
        vm.denetle("reddedilen https'e istek gitmedi", sn.sir == 0, sn.sir)
        ajan = {i[2].get("user-agent") for i in sn.istekler}
        vm.denetle("User-Agent", ajan == {"KatharsisOS/0.6"}, ajan)

        vm.case("HttpHead", 'I64 h=HttpOpen(StrPrint("%s/latin5",u),0,0); while(!HttpState(h)) Sleep(5); "<%s|%s>\\n", HttpHead(h,"x-ek"), HttpHead(h,"yok");', "<evet|>")
        vm.case("HttpClose", 'HttpClose(h); HttpClose(h); HttpState(h);', "açık istek yok")
        vm.case("UrlJoin ve UrlEnc", '"%s %s <%s> %s\\n", UrlJoin("http://a/b/c?d","../x y"), UrlJoin("https://a","//ç/"), UrlJoin("http://a","mailto:b"), UrlEnc("ağ 1&2");',
                "http://a/x%20y ", "<> a%C4%9F+1%262")
        vm.case("5 MB indirme", 'Wget(StrPrint("%s/5mb",u),"/Home/b.bin");', "/Home/b.bin: 5242880 bayt", t=30)
        ms = re.findall(r"5242880 bayt, (\d+) ms", vm.out())
        vm.say(f"ölçüm  5 MB {ms} ms: {5242.88 / max(1, int(ms[-1])) if ms else 0:.1f} MB/sn")

        # Sekiz istek sınırı, kesilen program, kapanan pencere: hiçbiri açık bağlantı bırakmaz.
        vm.case("sekiz istek", 'I64 i; for(i=0;i<9;i++) "%d ", HttpOpen(StrPrint("%s/bekle",u),0,0)>0; "\\n"; Sleep(500); 1/(i-9);', "1 1 1 1 1 1 1 1 0", "division by zero")
        vm.case("hata açık istekleri kapattı", 'Sleep(300); NetRep;', "İstek   0/8")

        def kes():
            vm.type('Wget(StrPrint("%s/bekle",u),"/Home/yok.bin");\n')
            vm.wait("2 KB", len(vm.out()) - 60)
            vm.key("ctrl", "alt", "c")
        vm.check("Ctrl+Alt+C Wget'i keser", kes, "interrupted")
        vm.case("kesilen istek kapandı", "Sleep(200); NetRep;", "İstek   0/8")
        vm.case("öteki pencere", f'I64 p=Spawn("HttpOpen(\\"{u}/bekle\\",0,0);"); Sleep(700); NetRep;', "İstek   1/8", t=12)
        vm.key("alt", "tab")
        vm.case("kapanan pencere", "Kill(p); Sleep(500); NetRep;", "İstek   0/8", t=12)
        son = time.time() + 5
        while sn.kesilen < 10 and time.time() < son:
            time.sleep(0.05)
        vm.denetle("sunucu on bağlantının kesildiğini gördü", sn.kesilen == 10, sn.kesilen)
        vm.case("dosya yazılmadı", 'Type("/Home/yok.bin");', "Dosya yok")

        if net:
            vm.case("https example.com", 'G("https://example.com/");', "[1 200 ", "Example Domain", t=40)
            vm.case("el sıkışmada en uzun durak", 'Durak("https://example.com/");', "durum 1, kod 200", t=40)
            vm.case("https tr.wikipedia.org", 'Durak("https://tr.wikipedia.org/wiki/Türkiye");', "durum 1, kod 200", t=60)
            for s in re.findall(r"durak \d.*", vm.out()):
                vm.say(f"ölçüm  {s}")
        # Kablo çekilir, geri takılır: adres yeniden alınır.
        vm("set_link", name="ag", up=False)
        vm.case("kablo çekildi", "Sleep(800); NetRep;", "takılı değil", "bekleniyor", t=10)
        vm.case("kablosuz istek", yol("/yok"), "{Ağ kablosu takılı değil}", t=20)
        vm("set_link", name="ag", up=True)
        vm.case("kablo takıldı", "Sleep(1500); Bek(1);", "NetUp 1", t=20)
        vm.case("yeniden bağlandı", yol("/yok"), "[1 404 10]", t=20)
        vm.case("en uzun dilim", "NetRep;", "en uzun dilim")
        for s in re.findall(r"en uzun dilim [\d.]+ ms", vm.out())[-1:]:
            vm.say(f"ölçüm  {s}")
        vm.shot(f"ag-{ad}")
        kapat(vm)
    c = subprocess.run(["mcopy", "-i", part, "::b.bin", "-"], capture_output=True)
    r.denetle("5 MB bayt bayt aynı", c.stdout == AgSunucu.BUYUK, f"{len(c.stdout)} bayt {c.stderr}")


def run(name, fn):
    # kalici makinelerini kendisi açar; ona yalnız rapor gerekir.
    kendi = fn in (kalici, sistem, diskler, usb, ders, ekran, cozunurluk, tekerlek, bellek, ayarlar, ag, web, wifi, kurulum, pvim, pkg, arkheos, arkheos2, arkheos3, surum, wavlar, goruntu, saat, muzik, pitsiz, donanim_raporu, kullanici, pil, notlar, paylasim, kuran, kasa, kasa_kilit)
    vm = Rapor(name) if kendi else Vm.__new__(Vm)
    try:
        if not kendi:
            vm.__init__(name)
        fn(vm)
    except Exception as e:
        vm.fails += 1
        vm.say(f"HATA   {type(e).__name__}: {e}")
    finally:
        vm.close()
    print("\n".join(vm.lines), flush=True)
    return vm.fails


# Her grup ayrı makinede ve aynı anda; "acilis" kopyaları açılışın kararlılığını yoklar.
jobs = [("dil", dil), ("dosya", dosya), ("duzenleyici", duzenleyici), ("grafik", grafik), ("komutlar", komutlar), ("ses", ses), ("kalici", kalici), ("sistem", sistem), ("oyun", oyun), ("motor", motor), ("editor", editor), ("pencere", pencere), ("pencere2", pencere2), ("redsea", redsea)]
jobs += [("diskler", diskler), ("usb", usb)]
jobs += [(f"acilis{i}", acilis) for i in range(2)]
jobs += [("hda", hda), ("ekran", ekran), ("cozunurluk", cozunurluk), ("tekerlek", tekerlek), ("bellek", bellek)]
jobs += [("ders", ders), ("wav", wavlar), ("goruntu", goruntu), ("saat", saat), ("pitsiz", pitsiz), ("muzik", muzik), ("rapor", donanim_raporu), ("kullanici", kullanici), ("pil", pil), ("not", notlar), ("paylas", paylasim), ("kuran", kuran), ("kasa", kasa)]
jobs += [("belge", belge), ("belge2", belge2), ("secim", secim), ("ayarlar", ayarlar), ("klasor", klasor), ("ag", ag), ("web", web), ("wifi", wifi), ("kurulum", kurulum), ("pvim", pvim), ("pkg", pkg), ("arkheos", arkheos), ("arkheos2", arkheos2), ("arkheos3", arkheos3)]
if os.environ.get("UZUN"):
    jobs += [("kasakilit", kasa_kilit)]
if os.environ.get("SURUM"):
    jobs += [("surum", surum)]
if os.environ.get("GRUP"):  # yalnız adı verilen gruplar, ör. GRUP=ses,dil
    jobs = [j for j in jobs if j[0] in os.environ["GRUP"].split(",")]
def olc(j):
    t = time.time()
    n = run(*j)
    return time.time() - t, j[0], n


# Saatin hızını ölçen grup sona kalır: makine doluyken KVM, APIC vuruşlarını düşürür.
tek = [j for j in jobs if j[0] == "pitsiz"]
jobs = [j for j in jobs if j not in tek]
with concurrent.futures.ThreadPoolExecutor(max(1, len(jobs))) as ex:
    sonuc = list(ex.map(olc, jobs))
sonuc += [olc(j) for j in tek]
fails = sum(n for *_, n in sonuc)
print("SÜRELER:", ", ".join(f"{ad} {sn:.0f}" for sn, ad, _ in sorted(sonuc, reverse=True)))
print("HATA SAYISI:", fails)
sys.exit(bool(fails))
