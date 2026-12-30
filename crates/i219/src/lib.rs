//! Intel I219: yonga setindeki MAC ile dışarıdaki PHY'nin açılışı, sıfırlanması ve bağlantı ayarları.
//!
//! Adımlar ve yazmaç değerleri Intel'in FreeBSD'deki BSD lisanslı sürücüsünden uyarlandı
//! (`e1000_ich8lan.c`, `e1000_phy.c`, `if_em.c`). Halkalar ve çerçeveler e1000 ailesiyle aynıdır,
//! onlara çekirdekteki `e1000` sürücüsü bakar.
//!
//! PHY'yi açılışta ürün yazılımı kurar. Bu yüzden PHY yalnız erişilemiyorsa sıfırlanır.
//! Donanıma yalnız [`Io`] ile dokunulur; sınamalar arkasına sahte bir kart koyar.
#![no_std]

pub trait Io {
    fn oku(&self, r: u32) -> u32;
    fn yaz(&self, r: u32, v: u32);
    /// PCI ayar alanından 16 bit.
    fn ayar(&self, r: u8) -> u16;
    /// Kartın belleğe erişimini açar ya da kapatır.
    fn dma(&self, acik: bool);
    /// Kartın gördüğü adrese 16 baytlık bir tanımlayıcı yazar; adres kullanılamazsa `false`.
    fn bellek_yaz(&self, adres: u64, v: [u32; 4]) -> bool;
    fn us(&self, us: u64);
}

/// Yonga seti kuşağı; sıra yaşa göredir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Nesil {
    Spt,
    Cnp,
    Tgp,
    Adp,
    Mtp,
    Ptp,
    Nvp,
}

/// PCI aygıt numarasından kuşak; I219 değilse `None`.
pub fn nesil(aygit: u16) -> Option<Nesil> {
    Some(match aygit {
        0x156F | 0x1570 | 0x15B7..=0x15B9 | 0x15D6..=0x15D8 | 0x15E3 | 0x0D53 | 0x0D55 => Nesil::Spt,
        0x15BB..=0x15BE | 0x15DF..=0x15E2 | 0x0D4C..=0x0D4F => Nesil::Cnp,
        0x15F4 | 0x15F5 | 0x15F9..=0x15FC => Nesil::Tgp,
        0x1A1C..=0x1A1F | 0x550C | 0x550D | 0x0DC5..=0x0DC8 => Nesil::Adp,
        0x550A | 0x550B | 0x550E..=0x5511 => Nesil::Mtp,
        0x57A0 | 0x57A1 | 0x57B3..=0x57B8 => Nesil::Ptp,
        0x57B9 | 0x57BA => Nesil::Nvp,
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hata {
    /// Yazmaçlar okunamıyor.
    Yok,
    /// PHY kilidi yönetim yazılımında (ME) kaldı.
    Kilit,
    /// PHY yanıt vermiyor.
    Phy,
    /// Sıfırlama bitmedi.
    Sifirlama,
}

// ------------------------------------------------------------------- Yazmaçlar

const CTRL: u32 = 0x0000;
const STATUS: u32 = 0x0008;
const STRAP: u32 = 0x000C;
const FEXTNVM6: u32 = 0x0010;
const CTRL_EXT: u32 = 0x0018;
const MDIC: u32 = 0x0020;
const FEXTNVM4: u32 = 0x0024;
const FEXTNVM: u32 = 0x0028;
const KMRN: u32 = 0x0034;
const FEXTNVM3: u32 = 0x003C;
const ICR: u32 = 0x00C0;
const IMC: u32 = 0x00D8;
const FEXTNVM7: u32 = 0x00E4;
const RCTL: u32 = 0x0100;
const TCTL: u32 = 0x0400;
const TIPG: u32 = 0x0410;
const EXTCNF: u32 = 0x0F00;
const PHY_CTRL: u32 = 0x0F10;
const PCIEANACFG: u32 = 0x0F18;
const IOSFPC: u32 = 0x0F28;
const PBA: u32 = 0x1000;
const PBECCSTS: u32 = 0x100C;
const RXDCTL: u32 = 0x2828;
const KABGTXD: u32 = 0x3004;
const TDBAL: u32 = 0x3800;
const TDBAH: u32 = 0x3804;
const TDLEN: u32 = 0x3808;
const TDT: u32 = 0x3818;
const TXDCTL: u32 = 0x3828;
const TARC0: u32 = 0x3840;
const KUYRUK1: u32 = 0x100;
const RFCTL: u32 = 0x5008;
const WUFC: u32 = 0x5808;
const H2ME: u32 = 0x5B50;
const FWSM: u32 = 0x5B54;
const FEXTNVM11: u32 = 0x5BBC;
const FEXTNVM12: u32 = 0x5BC0;
const FFLT_DBG: u32 = 0x5F04;

const CTRL_MASTER_KAPA: u32 = 1 << 2;
const CTRL_SLU: u32 = 1 << 6;
const CTRL_ZORLA: u32 = 1 << 11 | 1 << 12;
const CTRL_LANPHYPC_BIZDE: u32 = 1 << 16;
const CTRL_LANPHYPC: u32 = 1 << 17;
const CTRL_MEHE: u32 = 1 << 19;
const CTRL_RST: u32 = 1 << 26;
const CTRL_PHY_RST: u32 = 1 << 31;
const STATUS_FD: u32 = 1;
const STATUS_LU: u32 = 1 << 1;
const STATUS_HIZ: u32 = 0xC0;
const STATUS_LAN_HAZIR: u32 = 1 << 9;
const STATUS_PHYRA: u32 = 1 << 10;
const STATUS_MASTER: u32 = 1 << 19;
const EXT_LPCD: u32 = 1 << 2;
const EXT_DPG: u32 = 1 << 3;
const EXT_SMBUS: u32 = 1 << 11;
const EXT_RO_KAPA: u32 = 1 << 17;
const EXT_PHYPDEN: u32 = 1 << 20;
const MDIC_YAZ: u32 = 1 << 26;
const MDIC_OKU: u32 = 1 << 27;
const MDIC_HAZIR: u32 = 1 << 28;
const MDIC_HATA: u32 = 1 << 30;
const SWFLAG: u32 = 1 << 5;
const FWSM_PHY_SERBEST: u32 = 1 << 6;
const FWSM_ULP: u32 = 1 << 10;
const FWSM_ME: u32 = 1 << 15;
const H2ME_ULP: u32 = 1 << 11;
const H2ME_UYGULA: u32 = 1 << 12;
const TCTL_EN: u32 = 1 << 1;
const TCTL_PSP: u32 = 1 << 3;
const RCTL_EN: u32 = 1 << 1;
/// PCI ayar alanı: halka durumu ve "boşaltılmalı" biti.
const HALKA_DURUMU: u8 = 0xE4;
const BOSALT: u16 = 1 << 8;

// PHY yazmaçları: sayfa * 32 + numara.
const fn phy(sayfa: u32, no: u32) -> u32 {
    sayfa << 5 | no
}
const BMCR: u32 = 0;
const PHY_ID1: u32 = 2;
const ILAN: u32 = 4;
const ILAN_1000: u32 = 9;
const EMI_ADRES: u32 = 0x10;
const EMI_VERI: u32 = 0x11;
const PHY_CTRL2: u32 = 18;
const PHY_CFG: u32 = 22;
const OEM: u32 = phy(768, 25);
const PORT_CFG: u32 = phy(769, 17);
const SMB: u32 = phy(769, 23);
const PM: u32 = phy(770, 17);
const SURELER: u32 = phy(770, 21);
const PLL: u32 = phy(772, 28);
const GOSTERGE: u32 = phy(776, 20);
const ULP: u32 = phy(779, 16);
const ULP_BITLERI: u16 = 0x1000 | 0x0800 | 0x0400 | 0x0100 | 0x0040 | 0x0020 | 0x0010 | 0x0004;
const ULP_BASLA: u16 = 1;

/// MDIC bir işi en geç bu kadar µs'de bitirir.
const MDIC_SURE: u64 = 96_000;

pub struct I219<I> {
    pub io: I,
    nesil: Nesil,
}

impl<I: Io> I219<I> {
    pub fn new(io: I, nesil: Nesil) -> Self {
        Self { io, nesil }
    }

    fn degis(&self, r: u32, sil: u32, koy: u32) {
        self.io.yaz(r, self.io.oku(r) & !sil | koy);
    }

    /// `ok` doğru olana dek `adim` µs aralıkla en çok `us` bekler.
    fn bekle(&self, us: u64, adim: u64, mut ok: impl FnMut() -> bool) -> bool {
        let mut gecen = 0;
        while !ok() {
            if gecen >= us {
                return false;
            }
            self.io.us(adim);
            gecen += adim;
        }
        true
    }

    // --------------------------------------------------------------- PHY

    /// PHY kilidini alıp `is`i yapar; kilit yönetim yazılımıyla ortaktır.
    fn kilitli<T>(&self, us: u64, is: impl FnOnce(&Self) -> Result<T, Hata>) -> Result<T, Hata> {
        let dolu = || self.io.oku(EXTCNF) & SWFLAG != 0;
        if !self.bekle(us, 100, || !dolu()) {
            return Err(Hata::Kilit);
        }
        self.degis(EXTCNF, 0, SWFLAG);
        if !self.bekle(us, 100, dolu) {
            self.degis(EXTCNF, SWFLAG, 0);
            return Err(Hata::Kilit);
        }
        let r = is(self);
        self.degis(EXTCNF, SWFLAG, 0);
        r
    }

    fn mdic(&self, adres: u32, no: u32, is: u32) -> Result<u16, Hata> {
        self.io.yaz(MDIC, no << 16 | adres << 21 | is);
        let mut v = 0;
        let bitti = self.bekle(MDIC_SURE, 50, || {
            v = self.io.oku(MDIC);
            v & MDIC_HAZIR != 0
        });
        if !bitti || v & MDIC_HATA != 0 || v >> 16 & 0x1F != no {
            return Err(Hata::Phy);
        }
        Ok(v as u16)
    }

    /// Sayfayı seçer; dönen değer PHY adresi ve yazmaç numarası.
    fn sayfa(&self, r: u32) -> Result<(u32, u32), Hata> {
        let (sayfa, no) = (r >> 5, r & 0x1F);
        let adres = if sayfa >= 768 { 1 } else { 2 };
        if no > 0xF {
            let s = if sayfa == 768 { 0 } else { sayfa };
            self.mdic(1, 0x1F, MDIC_YAZ | s << 5)?;
        }
        Ok((adres, no))
    }

    fn phy_oku(&self, r: u32) -> Result<u16, Hata> {
        let (a, no) = self.sayfa(r)?;
        self.mdic(a, no, MDIC_OKU)
    }

    fn phy_yaz(&self, r: u32, v: u16) -> Result<(), Hata> {
        let (a, no) = self.sayfa(r)?;
        self.mdic(a, no, MDIC_YAZ | u32::from(v)).map(|_| ())
    }

    fn phy_degis(&self, r: u32, sil: u16, koy: u16) -> Result<(), Hata> {
        let v = self.phy_oku(r)?;
        self.phy_yaz(r, v & !sil | koy)
    }

    fn me(&self) -> bool {
        self.io.oku(FWSM) & FWSM_ME != 0
    }

    /// Yönetim yazılımı PHY'nin sıfırlanmasını engelliyor mu?
    fn phy_engelli(&self) -> bool {
        !self.bekle(300_000, 10_000, || self.io.oku(FWSM) & FWSM_PHY_SERBEST != 0)
    }

    /// PHY kimliğini okuyabiliyor mu? Okuyorsa ve ME yoksa iki tarafı da SMBus kipinden çıkarır.
    fn erisim(&self) -> bool {
        let var = (0..2).any(|_| matches!(self.phy_oku(PHY_ID1), Ok(v) if v != 0 && v != 0xFFFF));
        if var && !self.me() {
            // Arabirim değişirken MDIC hatası beklenir.
            let _ = self.phy_degis(SMB, 1, 0);
            self.degis(CTRL_EXT, EXT_SMBUS, 0);
        }
        var
    }

    /// PHY'nin gücünü keser ve geri verir.
    fn guc_cevir(&self) {
        self.degis(FEXTNVM3, 0x0C00_0000, 0x0800_0000);
        self.degis(CTRL, CTRL_LANPHYPC, CTRL_LANPHYPC_BIZDE);
        self.io.oku(STATUS);
        self.io.us(1000);
        self.degis(CTRL, CTRL_LANPHYPC_BIZDE, 0);
        self.io.oku(STATUS);
        self.io.us(5000);
        self.bekle(100_000, 5000, || self.io.oku(CTRL_EXT) & EXT_LPCD != 0);
        self.io.us(30_000);
    }

    /// PHY ulaşılamıyorsa uyandırır: düşük güç kipinde (ULP) ya da SMBus'ta kalmış olabilir.
    fn uyandir(&self) -> Result<(), Hata> {
        if self.me() && self.io.oku(FWSM) & FWSM_ULP != 0 {
            // ULP'yi ME kurmuş; çıkmasını da ondan isteriz.
            self.degis(H2ME, H2ME_ULP, H2ME_UYGULA);
            self.bekle(2_500_000, 10_000, || self.io.oku(FWSM) & FWSM_ULP == 0);
            self.degis(H2ME, H2ME_UYGULA, 0);
        }
        let sifirla = self.kilitli(1_000_000, |k| {
            if k.nesil >= Nesil::Mtp {
                let _ = k.k1_suresi();
            }
            let mut sifirla = false;
            if !k.erisim() {
                k.degis(CTRL_EXT, 0, EXT_SMBUS);
                k.io.us(50_000);
                if !k.erisim() {
                    if k.phy_engelli() {
                        return Err(Hata::Phy);
                    }
                    k.guc_cevir();
                    if !k.erisim() {
                        k.degis(CTRL_EXT, EXT_SMBUS, 0);
                        if !k.erisim() {
                            return Err(Hata::Phy);
                        }
                    }
                }
                sifirla = true;
            }
            if !k.me() && k.phy_oku(ULP).is_ok_and(|v| v & ULP_BITLERI != 0) {
                k.phy_degis(PM, 0, 0x4000)?; // ULP, K1'i kapatmıştı
                k.phy_degis(ULP, ULP_BITLERI, 0)?;
                k.phy_degis(ULP, 0, ULP_BASLA)?;
                k.degis(FEXTNVM7, 0x20, 0);
                sifirla = true;
            }
            Ok(sifirla)
        })?;
        if sifirla && !self.phy_engelli() {
            self.phy_sifirla()?;
        }
        Ok(())
    }

    fn phy_sifirla(&self) -> Result<(), Hata> {
        self.kilitli(1_000_000, |k| {
            let c = k.io.oku(CTRL);
            k.io.yaz(CTRL, c | CTRL_PHY_RST);
            k.io.oku(STATUS);
            k.io.us(100);
            k.io.yaz(CTRL, c);
            k.io.oku(STATUS);
            k.io.us(150);
            Ok(())
        })?;
        self.io.us(10_000);
        self.bekle(150_000, 100, || self.io.oku(STATUS) & STATUS_LAN_HAZIR != 0);
        self.degis(STATUS, STATUS_LAN_HAZIR | STATUS_PHYRA, 0);
        self.io.us(50_000);
        self.kilitli(1_000_000, |k| k.phy_degis(PORT_CFG, 1 << 4, 0))
    }

    /// Meteor Lake ve sonrası: MAC ile PHY saatleri K1'den çıkarken kaymasın.
    fn k1_suresi(&self) -> Result<(), Hata> {
        self.degis(FEXTNVM12, 0x00C0_0000, 0x0080_0000);
        self.io.us(1000);
        self.phy_degis(SURELER, 0x0FC0, 0x0F00)
    }

    fn kmrn_oku(&self, no: u32) -> u16 {
        self.io.yaz(KMRN, no << 16 | 1 << 21);
        self.io.oku(STATUS);
        self.io.us(2);
        self.io.oku(KMRN) as u16
    }
    fn kmrn_yaz(&self, no: u32, v: u16) {
        self.io.yaz(KMRN, no << 16 | u32::from(v));
        self.io.oku(STATUS);
        self.io.us(2);
    }

    // --------------------------------------------------------------- Sıfırlama

    /// Halkada iş kalmışken sıfırlanan I219 takılır ve yalnız PCI sıfırlamasıyla açılır; önce boşaltılır.
    fn halkalari_bosalt(&self) {
        let io = &self.io;
        self.degis(FEXTNVM11, 0, 1 << 13);
        let dolu = || io.ayar(HALKA_DURUMU) & BOSALT != 0;
        let boy = io.oku(TDLEN);
        if boy == 0 || !dolu() {
            return;
        }
        // Kuyruğun ucuna, halkanın kendisini gösteren boş bir çerçeve.
        let (n, i) = (boy / 16, io.oku(TDT));
        let halka = u64::from(io.oku(TDBAH)) << 32 | u64::from(io.oku(TDBAL) & !0xF);
        if i < n && io.bellek_yaz(halka + u64::from(i) * 16, [halka as u32, (halka >> 32) as u32, 1 << 25 | 512, 0]) {
            io.dma(true);
            self.degis(TCTL, 0, TCTL_EN);
            io.yaz(TDT, (i + 1) % n);
            io.oku(STATUS);
            io.us(250);
        }
        if dolu() {
            // Alma halkası: eşikleri değiştirip bir an açmak onu boşaltır.
            let r = io.oku(RCTL) & !RCTL_EN;
            io.yaz(RCTL, r);
            io.oku(STATUS);
            io.us(150);
            self.degis(RXDCTL, 0x3FFF, 0x1F | 1 << 8 | 1 << 24);
            io.dma(true);
            io.yaz(RCTL, r | RCTL_EN);
            io.oku(STATUS);
            io.us(150);
            io.yaz(RCTL, r);
            io.oku(STATUS);
        }
    }

    /// MAC'i sıfırlar; PHY'ye dokunmaz. Dönüşte kart belleğe erişmez.
    fn sifirla(&self) -> Result<(), Hata> {
        let io = &self.io;
        io.yaz(IMC, u32::MAX);
        self.halkalari_bosalt();
        self.degis(CTRL, 0, CTRL_MASTER_KAPA);
        self.bekle(80_000, 100, || io.oku(STATUS) & STATUS_MASTER == 0);
        io.yaz(RCTL, 0);
        io.yaz(TCTL, TCTL_PSP);
        io.oku(STATUS);
        io.us(10_000);
        io.dma(false);
        // Kilit alınamasa da sıfırlanır; sıfırlama kilidi bırakır.
        let c = io.oku(CTRL) & !CTRL_PHY_RST;
        let _ = self.kilitli(100_000, |k| {
            // Ayar alanı okumaları, sıfırlama sırasında yazmaca dokunulmadan geçen süreyi sağlar.
            io.yaz(STRAP, io.ayar(0).into());
            io.yaz(CTRL, c | CTRL_RST);
            k.io.us(20_000);
            io.yaz(STRAP, io.ayar(0).into());
            Ok(())
        })
        .or_else(|_| {
            io.yaz(CTRL, c | CTRL_RST);
            io.us(20_000);
            Ok::<_, Hata>(())
        });
        let mut v = 0;
        let bitti = self.bekle(500_000, 1000, || {
            v = io.oku(CTRL);
            v == u32::MAX || v & CTRL_RST == 0
        });
        if !bitti || v == u32::MAX {
            return Err(Hata::Sifirlama);
        }
        io.yaz(IMC, u32::MAX);
        io.oku(ICR);
        Ok(())
    }

    /// Kartı durdurur. `false`: kart durmamış olabilir, belleği geri verilmemeli.
    pub fn kapat(&self) -> bool {
        self.sifirla().is_ok()
    }

    /// Kartı bilinen duruma getirir ve bağlantıyı başlatır. Halkaları ve alma/göndermeyi çağıran kurar.
    pub fn ac(&self) -> Result<(), Hata> {
        let io = &self.io;
        if io.oku(STATUS) == u32::MAX {
            return Err(Hata::Yok);
        }
        self.sifirla()?;
        self.uyandir()?;

        self.degis(KABGTXD, 0, 0x0005_0000);
        if self.nesil >= Nesil::Ptp {
            self.degis(CTRL_EXT, EXT_DPG, 0);
        }
        io.yaz(WUFC, 0);
        io.yaz(PBA, 26); // alma tamponu 26 KB
        self.degis(CTRL_EXT, 0, 1 << 22 | EXT_PHYPDEN | EXT_RO_KAPA);
        for k in [0, KUYRUK1] {
            // Tanımlayıcı birer birer geri yazılır, 31'i önden okunur.
            self.degis(TXDCTL + k, 0x003F_003F, 1 << 22 | 1 << 24 | 1 << 16 | 0x1F);
        }
        self.degis(TARC0, 0, 1 << 23 | 1 << 24 | 1 << 26 | 1 << 27);
        self.degis(TARC0 + KUYRUK1, 0, 1 << 24 | 1 << 26 | 1 << 28 | 1 << 30);
        self.degis(RFCTL, 0, 0xC0);
        self.degis(PBECCSTS, 0, 1 << 16);
        if self.nesil == Nesil::Spt {
            // Gönderilen verinin bozulmasına karşı.
            self.degis(IOSFPC, 0, 1 << 16);
            self.degis(TARC0, 0x3000_0000, 0x2000_0000);
        }
        if self.nesil >= Nesil::Tgp {
            self.degis(FFLT_DBG, 0, 1 << 12);
        }
        self.degis(CTRL, CTRL_ZORLA, CTRL_SLU | CTRL_MEHE);

        self.kilitli(1_000_000, |k| {
            if k.nesil >= Nesil::Mtp {
                k.k1_suresi()?;
            }
            k.phy_degis(PHY_CFG, 0, 1 << 15 | 3 << 10)?;
            k.phy_degis(PHY_CTRL2, 0x0600, 0x0400)?; // düz ya da çapraz kabloyu kendisi bulur
            if io.oku(FEXTNVM) & 1 << 27 != 0 {
                let p = io.oku(PHY_CTRL);
                let kapali = if p & 0x40 != 0 { 0x40 } else { 0 } | if p & 2 != 0 { 4 } else { 0 };
                k.phy_degis(OEM, 0x44, kapali)?;
            }
            k.phy_yaz(ILAN, 0x01E1)?; // 10 ve 100, iki yön de
            k.phy_yaz(ILAN_1000, 0x0200)?; // 1000 tam çift yön
            k.phy_degis(BMCR, 0x0C00, 0x1200) // uyanık, pazarlığı baştan başlat
        })
    }

    /// Kablo ve hız: `(Mbit/s, tam çift yön)`; bağlantı yoksa `None`.
    pub fn hat(&self) -> Option<(u32, bool)> {
        let s = self.io.oku(STATUS);
        if s == u32::MAX || s & STATUS_LU == 0 {
            return None;
        }
        let hiz = match s & STATUS_HIZ {
            0 => 10,
            0x40 => 100,
            _ => 1000,
        };
        Some((hiz, s & STATUS_FD != 0))
    }

    /// Bağlantı kurulunca hıza göre ayarlar. Kilit doluysa beklemez, `Err(Kilit)` döner; yeniden çağrılır.
    pub fn baglandi(&self, (hiz, cift): (u32, bool)) -> Result<(), Hata> {
        let (bosluk, emi) = match (hiz, cift) {
            (10, false) => (0xFF, 0),
            (1000, _) | (_, false) => (0x08, 1),
            _ => (0x0C, 1),
        };
        self.degis(TIPG, 0x3FF, bosluk);
        self.kilitli(1000, |k| {
            k.phy_yaz(EMI_ADRES, 0xB20C)?;
            k.phy_yaz(EMI_VERI, emi)?;
            let pll = match hiz {
                1000 if k.nesil >= Nesil::Mtp => 0x1D5,
                1000 => 0xFA,
                _ => 0x3E8,
            };
            k.phy_degis(PLL, 0x7FF, pll)?;
            if hiz == 1000 {
                k.phy_degis(PM, 0, 0x200)?;
                let v = k.phy_oku(GOSTERGE)?;
                if v >> 2 & 0x3FF < 0x18 {
                    k.phy_yaz(GOSTERGE, v & !(0x3FF << 2) | 0x18 << 2)?;
                }
            } else {
                k.phy_yaz(GOSTERGE, 0xC023)?;
            }
            // K0s'ta en az bekleme.
            let v = k.kmrn_oku(0x1E);
            k.kmrn_yaz(0x1E, v & !0x70 | 1 << 4);
            Ok(())
        })?;
        self.degis(FEXTNVM4, 7, 7);
        if self.nesil == Nesil::Spt {
            let v = self.io.oku(PCIEANACFG) & 1 << 31;
            self.degis(FEXTNVM6, 1 << 31, v);
        }
        Ok(())
    }
}
