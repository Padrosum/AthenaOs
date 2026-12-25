#!/usr/bin/env python3
"""Çekirdeği QEMU'da açar, klavyeden yazar, seri çıktıyı ve ekranı denetler.

Kullanım: tools/qemu_dene.py [ekran görüntüsü klasörü] [--iso dosya]
"""
import concurrent.futures, json, os, pathlib, shutil, socket, subprocess, sys, tempfile, time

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



class Vm:
    """Kendi QEMU'su olan bağımsız bir oturum."""

    def __init__(self, name):
        self.name, self.fails, self.lines = name, 0, []
        self.tmp = tmp = pathlib.Path(tempfile.mkdtemp(prefix=f"rt-{name}-"))
        shutil.copy(str(FW).replace("_CODE", "_VARS"), tmp / "vars.fd")
        if iso:
            disk = ["-device", "virtio-scsi-pci", "-drive", f"if=none,id=cd,media=cdrom,readonly=on,file={iso}",
                    "-device", "scsi-cd,drive=cd"]
        else:
            (tmp / "esp/EFI/BOOT").mkdir(parents=True)
            shutil.copy(ROOT / "target/x86_64-unknown-uefi/release/rusttemple.efi", tmp / "esp/EFI/BOOT/BOOTX64.EFI")
            disk = ["-drive", f"if=virtio,format=raw,file=fat:rw:{tmp}/esp"]
        self.log = tmp / "serial.log"
        # Disk virtio: OVMF, QEMU 11'in ATA/SATA diskinde çekirdeğe gelmeden takılabiliyor.
        self.q = subprocess.Popen(
            ["qemu-system-x86_64", "-M", "q35", "-nodefaults", "-vga", "std", "-m", "512M", *KVM, "-display", "none", "-net", "none",
             "-drive", f"if=pflash,format=raw,readonly=on,file={FW}",
             "-drive", f"if=pflash,format=raw,file={tmp}/vars.fd", *disk,
             "-serial", f"file:{self.log}", "-qmp", f"unix:{tmp}/qmp,server=on,wait=off"])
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
            self.wait("/> ", t=15 if KVM else 120)
        except AssertionError:
            for c in ("info registers",):
                self.say(self("human-monitor-command", **{"command-line": c})[:420])
            self.shot("acilis-hatasi")
            raise
        self.say(f"açılış {time.time() - t0:.1f} sn")

    def say(self, s):
        self.lines.append(f"  [{self.name}] {s}")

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
            for w in (*want, "/> "):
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

    def close(self):
        if self.q.poll() is None:
            self.q.kill()
        self.q.wait()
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
    vm.case("ls", 'Ls("/Demo");', "Cizgi.HC\nFib.HC")
    vm.case("dosya", 'FileWrite("/Home/a.txt","selam",5); Type("/Home/a.txt");', "selam\n")
    vm.case("getS", 'U8 *s = GetS; "<%s>\\n", s;\nsoru', "<soru>")
    vm.case("help", "Help;", "Ctrl+Alt+C")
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
    try:
        vm.type("ShutDown;\n")
    except (OSError, ValueError):
        pass  # makine son tuş bırakılmadan kapandı
    vm.q.wait(10)
    vm.say("tamam  kapanış")


def acilis(vm):
    pass


def run(name, fn):
    vm = None
    try:
        vm = Vm.__new__(Vm)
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
jobs = [("dil", dil), ("dosya", dosya), ("duzenleyici", duzenleyici), ("grafik", grafik)]
jobs += [(f"acilis{i}", acilis) for i in range(4)]
with concurrent.futures.ThreadPoolExecutor(len(jobs)) as ex:
    fails = sum(ex.map(lambda j: run(*j), jobs))
print("HATA SAYISI:", fails)
sys.exit(bool(fails))
