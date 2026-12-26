import { useEffect, useRef, useState } from "react";
import { Toggle } from "@base-ui/react/toggle";
import { ToggleGroup } from "@base-ui/react/toggle-group";
import type { Metin } from "../metin";
import { PALET } from "./palet";

type Ileti =
  | { tur: "yazi"; yazi: string }
  | { tur: "kare"; px: Uint8Array }
  | { tur: "temizle" | "basladi" | "bitti" | "coktu" | "yuklenemedi" };

/** `$FG,4$` renk kodlarını parçalara böler; `$$` tek `$` olur. */
function parcala(s: string) {
  const out: { renk?: number; yazi: string }[] = [];
  let renk: number | undefined;
  for (const p of s.split(/(\$\$|\$FG(?:,\d+)?\$)/)) {
    if (p.startsWith("$FG")) renk = p === "$FG$" ? undefined : Number(p.slice(4, -1));
    else if (p) out.push({ renk, yazi: p === "$$" ? "$" : p });
  }
  return out;
}

export default function Deneme({ m, poster }: { m: Metin["dene"]; poster: string }) {
  const [secili, setSecili] = useState(0);
  const [kod, setKod] = useState<string>(m.liste[0].kod);
  const [yazi, setYazi] = useState("");
  const [durum, setDurum] = useState<"bos" | "yukleniyor" | "calisiyor">("bos");
  const [acildi, setAcildi] = useState(false);
  const isci = useRef<Worker | null>(null);
  const tuval = useRef<HTMLCanvasElement>(null);
  const kare = useRef<Uint8Array | null>(null);
  const bekleyen = useRef(0);

  function ciz() {
    bekleyen.current = 0;
    const g = tuval.current?.getContext("2d");
    if (!g || !kare.current) return;
    const r = g.createImageData(640, 480);
    const hedef = new Uint32Array(r.data.buffer);
    kare.current.forEach((c, i) => (hedef[i] = PALET[c] ?? 0));
    g.putImageData(r, 0, 0);
  }

  function birak() {
    isci.current?.terminate();
    isci.current = null;
  }

  function ac() {
    const w = new Worker(new URL("./isci.ts", import.meta.url), { type: "module" });
    const bitir = (not?: string) => {
      setDurum("bos");
      if (not) setYazi((y) => y + not + "\n");
    };
    w.onmessage = ({ data }: MessageEvent<Ileti>) => {
      switch (data.tur) {
        case "basladi":
          setAcildi(true);
          return setDurum("calisiyor");
        case "yazi":
          return setYazi((y) => y + data.yazi);
        case "temizle":
          return setYazi("");
        case "kare":
          kare.current = data.px;
          bekleyen.current ||= requestAnimationFrame(ciz);
          return;
        case "bitti":
          return bitir();
        case "coktu":
          birak();
          return bitir(m.coktu);
        case "yuklenemedi":
          birak();
          setAcildi(true);
          return bitir(m.yuklenemedi);
      }
    };
    w.onerror = () => {
      birak();
      setAcildi(true);
      bitir(m.yuklenemedi);
    };
    return w;
  }

  function calistir(src = kod) {
    if (durum !== "bos") return;
    setYazi("");
    setDurum("yukleniyor");
    isci.current ??= ac();
    isci.current.postMessage(src);
  }

  function durdur() {
    birak();
    setDurum("bos");
    setYazi((y) => y + m.durdu + "\n");
  }

  useEffect(() => {
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) calistir();
    return () => {
      birak();
      cancelAnimationFrame(bekleyen.current);
    };
  }, []);

  return (
    <div className="dene">
      <div className="dene-kod">
        <ToggleGroup
          className="ornekler"
          aria-label={m.ornekler}
          value={[String(secili)]}
          onValueChange={([v]) => {
            if (v === undefined) return;
            setSecili(Number(v));
            setKod(m.liste[Number(v)].kod);
          }}
        >
          {m.liste.map((o, i) => (
            <Toggle key={o.ad} value={String(i)} className="ornek">
              {o.ad}
            </Toggle>
          ))}
        </ToggleGroup>
        <textarea
          aria-label={m.kod}
          value={kod}
          onChange={(e) => setKod(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
              e.preventDefault();
              calistir();
            }
          }}
          spellCheck={false}
          autoCapitalize="off"
          autoCorrect="off"
          wrap="off"
        />
        <div className="dene-alt">
          {durum === "bos" ? (
            <button type="button" className="dugme dugme-acik" onClick={() => calistir()}>
              {m.calistir}
            </button>
          ) : (
            <button type="button" className="dugme dugme-acik" onClick={durdur}>
              {m.durdur}
            </button>
          )}
          <kbd>Ctrl+Enter</kbd>
        </div>
      </div>
      <div className="ekran">
        {!acildi && <img src={poster} width={640} height={480} alt={m.ekran} />}
        <pre role="log" aria-label={m.cikti} tabIndex={0}>
          {parcala(yazi).map((p, i) => (
            <span key={i} data-renk={p.renk}>
              {p.yazi}
            </span>
          ))}
        </pre>
        <canvas ref={tuval} width={640} height={480} role="img" aria-label={m.ekran} hidden={!acildi} />
        <p className="gorunmez" role="status">
          {durum === "yukleniyor" ? m.yukleniyor : ""}
        </p>
      </div>
    </div>
  );
}
