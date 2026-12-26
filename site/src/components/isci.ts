// HolyP'yi sayfadan ayrı koşturan Web Worker. Program kilitlense de sayfa çalışır.
import wasmUrl from "../wasm/holyp.wasm?url";

const SURE_MS = 15_000;
const EN_COK = 20_000; // bir çalıştırmada sayfaya giden en çok karakter

let yazi = "";
let giden = 0;
let son = 0;

function bosalt() {
  if (yazi) postMessage({ tur: "yazi", yazi });
  yazi = "";
  son = performance.now();
}

type Modul = {
  memory: WebAssembly.Memory;
  ayir(n: number): number;
  calistir(p: number, n: number, sure: number): number;
};
let m: Modul;
const al = (p: number, n: number) => new Uint8Array(m.memory.buffer, p, n).slice();

const hazir = (async () => {
  const cevap = await fetch(wasmUrl);
  if (!cevap.ok) throw new Error(String(cevap.status));
  const { instance } = await WebAssembly.instantiate(await cevap.arrayBuffer(), {
    konak: {
      yaz(p: number, n: number) {
        if (giden > EN_COK) return;
        const s = new TextDecoder().decode(al(p, n));
        giden += s.length;
        yazi += s;
        if (performance.now() - son > 50) bosalt();
      },
      kare(p: number, n: number) {
        const px = al(p, n);
        postMessage({ tur: "kare", px }, { transfer: [px.buffer] });
      },
      saat: () => Date.now(),
      temizle() {
        yazi = "";
        postMessage({ tur: "temizle" });
      },
    },
  });
  m = instance.exports as unknown as Modul;
})();

function calistir(kod: string) {
  const b = new TextEncoder().encode(kod);
  const p = m.ayir(b.length);
  new Uint8Array(m.memory.buffer).set(b, p);
  return m.calistir(p, b.length, SURE_MS);
}

onmessage = async (e: MessageEvent<string>) => {
  try {
    await hazir;
  } catch {
    return postMessage({ tur: "yuklenemedi" });
  }
  postMessage({ tur: "basladi" });
  giden = 0;
  try {
    calistir("GrCls;");
    // Açık kalan ayraç kabukta yeni satır bekletir; burada derleyicinin hatası gösterilsin.
    if (calistir(e.data) === 2) yazi += "$FG,4$error: { ( [ ?$FG$\n";
    bosalt();
    postMessage({ tur: "bitti" });
  } catch {
    postMessage({ tur: "coktu" });
  }
};
