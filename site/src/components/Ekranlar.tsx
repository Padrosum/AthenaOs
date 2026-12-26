import { Tabs } from "@base-ui/react/tabs";
import { Dialog } from "radix-ui";
import type { Metin } from "../metin";

export default function Ekranlar({ m, resimler }: { m: Metin["ekranlar"]; resimler: Record<string, string> }) {
  return (
    <Tabs.Root className="ekranlar" defaultValue={m.liste[0].resim} orientation="vertical">
      <Tabs.List className="ekran-liste" aria-label={m.h2} activateOnFocus>
        {m.liste.map((e) => (
          <Tabs.Tab key={e.resim} value={e.resim} className="ekran-sekme">
            {e.ad}
          </Tabs.Tab>
        ))}
      </Tabs.List>
      {m.liste.map((e) => (
        <Tabs.Panel key={e.resim} value={e.resim} keepMounted className="ekran-panel">
          <Dialog.Root>
            <figure>
              <Dialog.Trigger className="resim-dugme" aria-label={`${m.buyut}: ${e.ad}`}>
                <img src={resimler[e.resim]} width={640} height={480} alt={e.alt} loading="lazy" />
              </Dialog.Trigger>
              <figcaption>{e.yazi}</figcaption>
            </figure>
            <Dialog.Portal>
              <Dialog.Overlay className="perde" />
              <Dialog.Content className="buyuk" aria-describedby={undefined}>
                <div className="buyuk-ust">
                  <Dialog.Title>{e.ad}</Dialog.Title>
                  <Dialog.Close className="dugme dugme-acik">{m.kapat}</Dialog.Close>
                </div>
                <img src={resimler[e.resim]} width={640} height={480} alt={e.alt} />
              </Dialog.Content>
            </Dialog.Portal>
          </Dialog.Root>
        </Tabs.Panel>
      ))}
    </Tabs.Root>
  );
}
