import { useState } from "react";
import { Tabs } from "@base-ui/react/tabs";
import { ISO, ISO_URL, USB, USB_URL, type Metin } from "../metin";

const KOMUT = {
  usb: `xz -dc ${USB} | sudo dd of=/dev/sdX bs=4M conv=fsync`,
  vm: `qemu-system-x86_64 -M q35 -enable-kvm -cpu host -m 1G \\
  -vga std -nic user,model=virtio-net-pci \\
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/edk2/x64/OVMF_CODE.4m.fd \\
  -cdrom ${ISO}`,
};
const ADRES = { usb: USB_URL, vm: ISO_URL };

function Komut({ komut, m }: { komut: string; m: Metin["indir"] }) {
  const [oldu, setOldu] = useState(false);
  return (
    <div className="komut">
      <pre tabIndex={0}>
        <code>{komut}</code>
      </pre>
      <button
        type="button"
        className="dugme dugme-cizgi"
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(komut);
            setOldu(true);
            setTimeout(() => setOldu(false), 2000);
          } catch {
            // Pano izni yoksa komut elle seçilebilir.
          }
        }}
      >
        <span aria-live="polite">{oldu ? m.kopyalandi : m.kopyala}</span>
      </button>
    </div>
  );
}

export default function Indir({ m }: { m: Metin["indir"] }) {
  return (
    <Tabs.Root className="indir" defaultValue="usb">
      <Tabs.List className="indir-liste" aria-label={m.h2} activateOnFocus>
        {(["usb", "vm"] as const).map((t) => (
          <Tabs.Tab key={t} value={t} className="indir-sekme">
            {m[t].ad}
          </Tabs.Tab>
        ))}
      </Tabs.List>
      {(["usb", "vm"] as const).map((t) => (
        <Tabs.Panel key={t} value={t} keepMounted className="indir-panel">
          <div>
            <a className="dugme dugme-acik dugme-buyuk" href={ADRES[t]}>
              {m[t].dugme}
            </a>
            <p>{m[t].yazi}</p>
            {t === "usb" && <p className="uyari">{m.usb.uyari}</p>}
          </div>
          <div className="adimlar">
            <ol>
              {m[t].adimlar.map((a) => (
                <li key={a}>{a}</li>
              ))}
            </ol>
            <h3>{m[t].komut}</h3>
            <Komut komut={KOMUT[t]} m={m} />
          </div>
        </Tabs.Panel>
      ))}
    </Tabs.Root>
  );
}
