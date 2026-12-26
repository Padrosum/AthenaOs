// Modülü Node'da sınar: node holyp-web/sina.mjs
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

const yol = new URL("./target/wasm32-unknown-unknown/release/holyp_web.wasm", import.meta.url);
const modul = new WebAssembly.Module(readFileSync(yol));

function ac() {
  let cikti = "", kareler = 0, son = null, m;
  const al = (p, n) => new Uint8Array(m.memory.buffer, p, n).slice();
  m = new WebAssembly.Instance(modul, { konak: {
    yaz: (p, n) => { cikti += new TextDecoder().decode(al(p, n)); },
    kare: (p, n) => { kareler++; son = al(p, n); },
    saat: () => Date.now(),
    temizle: () => { cikti = ""; },
  } }).exports;
  return (src, sure = 5000) => {
    cikti = ""; kareler = 0;
    const b = new TextEncoder().encode(src), p = m.ayir(b.length);
    new Uint8Array(m.memory.buffer).set(b, p);
    const kod = m.calistir(p, b.length, sure);
    return { kod, cikti, kareler, son };
  };
}

const c = ac();
assert.equal(c('"Merhaba %d\\n", 6 * 7;').cikti, "Merhaba 42\n");
assert.equal(c('"şğıİ çöü\\n";').cikti, "şğıİ çöü\n");
c("I64 F(I64 n) { if (n < 2) return n; return F(n - 1) + F(n - 2); }");
assert.match(c("F(20);").cikti, /ans=6765/); // tanımlar satırlar arasında kalır
assert.equal(c('F64 a = 1.5; "%.2f %d\\n", a * 2, 0x7FFFFFFFFFFFFFFF;').cikti, "3.00 9223372036854775807\n");
assert.equal(c("U0 X() {").kod, 2);

let r = c("GrRect(10, 20, 30, 40, 4); GrLine(0, 0, 639, 479, 15); GrFlip;");
assert.equal(r.kod, 0);
assert.equal(r.son[20 * 640 + 10], 4);
assert.equal(r.son[479 * 640 + 639], 15);
assert.equal(r.son[5 * 640 + 600], 255);

r = c("Yok(1);");
assert.equal(r.kod, 1);
assert.match(r.cikti, /^\$FG,4\$/);
assert.equal(c('"%d\\n", 5;').cikti, "5\n"); // hatadan sonra oturum sürer

r = c("I64 G(I64 n) { return G(n + 1) + 1; } G(0);");
assert.equal(r.kod, 1, "sonsuz özyineleme hata vermeli");
r = c("I64 z; for (z = 0; z < 100000; z++) MAlloc(1 << 20);");
assert.equal(r.kod, 1, "bellek sınırı hata vermeli");
console.log(r.cikti.trim());

const t = Date.now();
r = ac()("while (1) {}", 300);
assert.equal(r.kod, 1);
assert(Date.now() - t < 1500, "sonsuz döngü kesilmeli");
console.log(r.cikti.trim());
console.log("holyp-web: tamam");
