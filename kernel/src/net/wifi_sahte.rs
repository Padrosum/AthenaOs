//! Yalnız `wifi-sim`: sahte karta karşı gerçek bir erişim noktası. Şifreli veri QEMU'nun virtio
//! ağ kartına köprülenir; böylece DHCP, DNS ve HTTPS bütün Wi-Fi yolundan geçer.
//!
//! Doğrulama tarafı LeandrOS'un `sta_tests.rs`indeki erişim noktasından uyarlandı (GPL-3.0).
//! Rastgele sayıları sabittir, sınama dışında kullanılmaz.
use super::{MAX_FRAME, Nic, virtio};
use crate::{arch, pci};
use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use mt76::bus::{Mmio, SharedMem};
use mt76::sim::{self, Air, AirFrame, RxExtra, Sec, Sim, SimAp, SimConfig, StaticAir};
use wifi80211::wifi_crypto::{self as wc, key_info as ki};
use wifi80211::{wifi_frame as wf, wifi_ht as ht, wifi_sae as sae};

const CCMP: u32 = 0x000f_ac04;
const AN: [u8; 32] = [0xA5; 32];
const GTK: [u8; 16] = [0x77; 16];
const IGTK: [u8; 16] = [0x42; 16];
const RSSI: i8 = -48;

struct Nokta {
    ad: &'static [u8],
    parola: &'static [u8],
    bssid: [u8; 6],
    kanal: u8,
    sec: Sec,
}

const NOKTALAR: [Nokta; 2] = [
    Nokta { ad: "Ev Ağı".as_bytes(), parola: b"dogru parola", bssid: [2, 0, 0, 0, 0, 1], kanal: 36, sec: Sec::Wpa2Psk },
    Nokta { ad: b"Yeni WPA3", parola: b"dogru parola", bssid: [2, 0, 0, 0, 0, 3], kanal: 6, sec: Sec::Sae },
];

#[derive(Default)]
struct Ortak {
    /// İstasyondan gelen, köprüye gidecek Ethernet çerçeveleri.
    giden: VecDeque<Vec<u8>>,
    /// Bağlı istasyonun noktası; el sıkışma bitince dolar.
    bagli: Option<usize>,
}

struct Hava {
    ortak: Rc<RefCell<Ortak>>,
    diger: StaticAir,
    sta: [u8; 6],
    nokta: usize,
    pmk: [u8; 32],
    sae: Option<sae::Sae>,
    kck: Option<[u8; 16]>,
    sayac: u64,
    sira: u16,
}

fn rng(b: &mut [u8]) {
    static T: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0x5EED);
    for x in b {
        let s = T.load(core::sync::atomic::Ordering::Relaxed);
        let s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        T.store(s, core::sync::atomic::Ordering::Relaxed);
        *x = (s >> 33) as u8;
    }
}

fn isaret(n: &Nokta) -> SimAp {
    let band = if n.kanal > 14 { 2 } else { 1 };
    SimAp { ssid: n.ad.into(), bssid: n.bssid, band, chan: n.kanal, rssi: RSSI, sec: n.sec, hidden: false }
}

impl Hava {
    fn n(&self) -> &'static Nokta {
        &NOKTALAR[self.nokta]
    }

    fn yonetim(&self, tur: u16, govde: &[u8]) -> AirFrame {
        let b = &self.n().bssid;
        let mut v = tur.to_le_bytes().to_vec();
        v.extend_from_slice(&[0, 0]);
        for a in [&self.sta, b, b] {
            v.extend_from_slice(a);
        }
        v.extend_from_slice(&[0, 0]);
        v.extend_from_slice(govde);
        AirFrame { frame: v, rssi: RSSI }
    }

    fn rsne(&self) -> Vec<u8> {
        match self.n().sec {
            Sec::Sae => wc::rsn_ie_build(CCMP, 8, wc::RSN_CAP_MFPC | wc::RSN_CAP_MFPR, None),
            _ => wc::rsn_ie_psk(CCMP).to_vec(),
        }
    }

    /// EAPOL-Key; `kck` varsa imzalanır.
    fn anahtar(&mut self, bayrak: u16, veri: &[u8], kck: Option<&[u8; 16]>) -> AirFrame {
        self.sayac += 1;
        self.sira += 1;
        let surum = if self.n().sec == Sec::Sae { 0 } else { 2 };
        let b = surum | ki::TYPE_PAIRWISE | ki::ACK | bayrak;
        let mut m = wc::build_eapol_key(2, b, 16, &self.sayac.to_be_bytes(), &AN, veri);
        if let Some(k) = kck {
            wc::eapol_set_mic(k, &mut m);
        }
        let mut e = self.sta.to_vec();
        e.extend_from_slice(&self.n().bssid);
        e.extend_from_slice(&wc::ETHERTYPE_EAPOL.to_be_bytes());
        e.extend_from_slice(&m);
        AirFrame { frame: ht::build_qos_data_from_ap(&e, &self.n().bssid, 0, self.sira, false).unwrap(), rssi: RSSI }
    }

    fn eapol(&mut self, pdu: &[u8]) -> Vec<AirFrame> {
        let Some(k) = wc::parse_eapol_key(pdu) else { return vec![] };
        if k.nonce == [0; 32] {
            if self.kck.is_some_and(|k| wc::eapol_mic_ok(&k, pdu)) {
                self.ortak.borrow_mut().bagli = Some(self.nokta);
            }
            return vec![];
        }
        let sae = self.n().sec == Sec::Sae;
        let turet = if sae { wc::derive_ptk_sha256 } else { wc::derive_ptk };
        let ptk = turet(&self.pmk, &self.n().bssid, &self.sta, &AN, &k.nonce);
        if !wc::eapol_mic_ok(&ptk.kck, pdu) {
            return vec![]; // yanlış parola: gerçek nokta da susar
        }
        let mut kd = self.rsne();
        kd.extend_from_slice(&[0xdd, 22, 0x00, 0x0f, 0xac, 0x01, 0x01, 0x00]);
        kd.extend_from_slice(&GTK);
        if sae {
            kd.extend_from_slice(&[0xdd, 28, 0x00, 0x0f, 0xac, 0x09, 4, 0, 0, 0, 0, 0, 0, 0]);
            kd.extend_from_slice(&IGTK);
        }
        kd.push(0xdd);
        while kd.len() % 8 != 0 {
            kd.push(0);
        }
        let sarili = wc::aes_key_wrap(&ptk.kek, &kd);
        self.kck = Some(ptk.kck);
        let f = ki::INSTALL | ki::MIC | ki::SECURE | ki::ENCRYPTED_KEY_DATA;
        vec![self.anahtar(f, &sarili, Some(&ptk.kck))]
    }

    fn kimlik(&mut self, f: &[u8]) -> Vec<AirFrame> {
        if f.get(24..26) == Some(&[0, 0]) {
            return vec![self.yonetim(wf::fc::STYPE_AUTH, &[0, 0, 2, 0, 0, 0])];
        }
        let Some(a) = wf::auth_body(f).and_then(sae::parse_auth) else { return vec![] };
        if a.seq == 1 {
            let n = self.n();
            let Some((_, commit)) = sae::split_commit(false, a.rest) else { return vec![] };
            let pwe = sae::pwe_hunt_and_peck(n.parola, &n.bssid, &self.sta, None, &mut rng).unwrap();
            let mut s = sae::Sae::new(pwe, &mut rng).unwrap();
            if s.process_commit(commit).is_err() {
                return vec![];
            }
            self.pmk = s.pmk;
            let y = self.yonetim(wf::fc::STYPE_AUTH, &sae::commit_frame(sae::STATUS_SUCCESS, &[], &s.commit_body()));
            self.sae = Some(s);
            return vec![y];
        }
        // Parola yanlışsa istasyonun onayı tutmaz; nokta susar.
        let Some(s) = self.sae.as_mut().filter(|s| s.verify_confirm(a.rest).is_ok()) else { return vec![] };
        let c = sae::confirm_frame(&s.confirm_body().unwrap());
        vec![self.yonetim(wf::fc::STYPE_AUTH, &c)]
    }
}

impl Air for Hava {
    fn on_scan_channel(&mut self, band: u8, chan: u8) -> Vec<AirFrame> {
        self.diger.on_scan_channel(band, chan)
    }

    fn on_tx(&mut self, f: &[u8], chan: u8) -> Vec<AirFrame> {
        let Some(fc) = wf::frame_control(f) else { return vec![] };
        let Some(i) = NOKTALAR.iter().position(|n| f.get(4..10) == Some(&n.bssid) && n.kanal == chan) else {
            return self.diger.on_tx(f, chan);
        };
        if wf::is_mgmt(fc) {
            return match wf::subtype(fc) {
                wf::fc::STYPE_AUTH => {
                    if self.nokta != i || f.get(24..26) == Some(&[0, 0]) {
                        self.pmk = wc::wpa_psk(NOKTALAR[i].parola, NOKTALAR[i].ad);
                    }
                    self.nokta = i;
                    self.kck = None;
                    self.kimlik(f)
                }
                wf::fc::STYPE_ASSOC_REQ => {
                    let mut b = vec![0x11, 0x04, 0, 0, 7, 0xC0];
                    b.extend_from_slice(&[1, 8, 0x8c, 0x12, 0x98, 0x24, 0xb0, 0x48, 0x60, 0x6c]);
                    let y = self.yonetim(wf::fc::STYPE_ASSOC_RESP, &b);
                    vec![y, self.anahtar(0, &[], None)]
                }
                wf::fc::STYPE_DEAUTH | wf::fc::STYPE_DISASSOC => {
                    self.ortak.borrow_mut().bagli = None;
                    vec![]
                }
                _ => vec![],
            };
        }
        // Kart şifrelemeyi kendi yapar; burada çerçeve düz, yalnız biti kalkıktır.
        let Some(g) = f.get(wf::hdr_len(fc)..).filter(|g| wf::is_data(fc) && g.len() > 8) else { return vec![] };
        if g[6..8] == [0x88, 0x8E] {
            return self.eapol(&g[8..]);
        }
        let mut o = self.ortak.borrow_mut();
        if o.bagli == Some(i) && fc & wf::fc::PROTECTED != 0 {
            o.giden.push_back([&f[16..22], &f[10..16], &g[6..]].concat());
        }
        vec![]
    }
}

/// Sahte kart ve köprü. Kart her yoklandığında ağdan gelenler havaya verilir.
pub struct Kopru {
    sim: Sim<SharedMem>,
    ortak: Rc<RefCell<Ortak>>,
    nic: Option<Box<dyn Nic>>,
    pn: u64,
    sira: u16,
    isaret: u64,
}

pub fn kopru(fw: [&[u8]; 2], mem: SharedMem) -> Result<Kopru, alloc::string::String> {
    let nic = virtio::find(&pci::scan());
    let mut cfg = SimConfig::default();
    if let Some(n) = &nic {
        cfg.mac = n.mac();
    }
    let sta = cfg.mac;
    let mut sim = Sim::new(cfg, fw[0], fw[1], mem).map_err(|e| alloc::format!("sahte kart: {e:?}"))?;
    let ap = |ad: &str, son, band, chan, rssi, sec| SimAp {
        ssid: ad.as_bytes().to_vec(), bssid: [2, 0x57, 0x53, 0, 0, son], band, chan, rssi, sec, hidden: false,
    };
    let mut aglar: Vec<SimAp> = NOKTALAR.iter().map(isaret).collect();
    aglar.push(ap("Komşu $FG,4$", 1, 1, 11, -80, Sec::Wpa2Psk));
    aglar.push(ap("Kafe", 2, 1, 1, -70, Sec::Open));
    let ortak = Rc::new(RefCell::new(Ortak::default()));
    sim.set_air(Box::new(Hava {
        ortak: ortak.clone(), diger: StaticAir::new(aglar), sta, nokta: 0, pmk: [0; 32], sae: None, kck: None, sayac: 0, sira: 0,
    }));
    Ok(Kopru { sim, ortak, nic, pn: 0, sira: 100, isaret: 0 })
}

impl Kopru {
    fn cevir(&mut self) {
        self.sim.tx_frames.clear();
        self.sim.cmd_log.clear();
        let Some(i) = self.ortak.borrow().bagli else {
            self.pn = 0;
            return;
        };
        let (n, Some(nic)) = (&NOKTALAR[i], &mut self.nic) else { return };
        // Sanal kablo çekilince nokta da susar: sinyal kaybı böyle sınanır.
        if arch::ticks() >= self.isaret {
            self.isaret = arch::ticks() + 100;
            if nic.link() {
                let f = isaret(n).beacon_frame(false, &[0xFF; 6], 1);
                self.sim.inject_rx(sim::mk_rx_frame_ch(&f, RSSI, n.kanal));
            }
        }
        while let Some(e) = self.ortak.borrow_mut().giden.pop_front() {
            nic.send(&e);
        }
        let mut b = [0; MAX_FRAME];
        for _ in 0..8 {
            let Some(k) = nic.recv(&mut b) else { break };
            self.sira = (self.sira + 1) & 0xFFF;
            self.pn += 1;
            let Some(mut f) = ht::build_qos_data_from_ap(&b[..k], &n.bssid, 0, self.sira, false) else { continue };
            f[1] |= 0x40;
            let pn = self.pn.to_be_bytes();
            let x = RxExtra {
                group4: true,
                ccmp_pn: Some([pn[2], pn[3], pn[4], pn[5], pn[6], pn[7]]),
                key_id: b[0] & 1,
                wlan_idx: 1,
                ..Default::default()
            };
            self.sim.inject_rx(sim::mk_rx_frame_ext(&f, RSSI, n.kanal, &x));
        }
    }
}

impl Mmio for Kopru {
    fn rr(&mut self, addr: u32) -> u32 {
        self.cevir();
        self.sim.rr(addr)
    }
    fn wr(&mut self, addr: u32, val: u32) {
        self.sim.wr(addr, val);
    }
    fn pause(&mut self) {
        self.sim.pause();
    }
}

impl Drop for Kopru {
    fn drop(&mut self) {
        let e = self.sim.take_errors();
        super::wifi::yaz(&if e.is_empty() { "sahte kart: hata yok".into() } else { alloc::format!("SAHTE KART YANLIŞ KULLANILDI: {e:?}") });
        if let Some(n) = &mut self.nic {
            n.shut();
        }
    }
}
