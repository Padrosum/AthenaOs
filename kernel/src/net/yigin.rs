//! TCP/IP: smoltcp'nin karta bağlanması, DHCP, DNS ve bekleyen TCP akışı.
//!
//! [`yokla`] zamanlayıcı döngüsünden çağrılır. Ötekiler [`super::istemci`]nin görevlerinden:
//! beklemeleri gereken yerde `istemci::bekle` ile uyurlar, `AG`den alınan başvuru oraya taşınmaz.
use super::istemci::bekle;
use super::{MAX_FRAME, Nic, rastgele};
use crate::arch;
use crate::global::Global;
use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::{format, vec};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use smoltcp::iface::{Config, Interface, PollResult, SocketHandle, SocketSet};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::{dhcpv4, dns, tcp};
use smoltcp::time::Instant;
use smoltcp::wire::{DnsQueryType, EthernetAddress, HardwareAddress, IpAddress, IpCidr, Ipv4Address, Ipv4Cidr};
use tls::{Akis, Sonuc};

/// Bir yoklamada işlenen en çok çerçeve; ötekiler pencereler bir tur döndükten sonra.
const TUR: u32 = 128;
const ALMA: usize = 256 << 10;
const VERME: usize = 32 << 10;
const BAGLANMA_MS: u64 = 10_000;
const DNS_MS: u64 = 25_000;
/// Bu kadar süre hiçbir şey gelmezse bağlantı bırakılır.
pub const BOS_MS: u64 = 30_000;
/// Kablolu kartın hız görüşmesi bu kadar sürer; hat gelmezse sıra Wi-Fi'nindir.
const HAT_MS: u64 = 3_500;

struct Kart {
    nic: Box<dyn Nic>,
    /// Kullanılmayan ikinci kart: kablolunun yanında Wi-Fi ya da tersi.
    oteki: Option<Box<dyn Nic>>,
    rx: Box<[u8; MAX_FRAME]>,
    /// `rx`te işlenmeyi bekleyen çerçeve.
    rx_n: Option<usize>,
    tx: Box<[u8; MAX_FRAME]>,
    /// Kartın kuyruğu doluyken elde kalan çerçeve; 0 yok.
    tx_n: usize,
    kalan: u32,
}

struct Rx<'a>(&'a [u8]);
struct Tx<'a> {
    nic: &'a mut dyn Nic,
    buf: &'a mut [u8; MAX_FRAME],
    n: &'a mut usize,
}

impl RxToken for Rx<'_> {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(self.0)
    }
}

impl TxToken for Tx<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        let b = &mut self.buf[..len];
        let r = f(b);
        *self.n = if self.nic.send(b) { 0 } else { len };
        r
    }
}

impl Kart {
    /// Kablo takılıysa kablolu, değilse bağlı olan kart öne geçer. Dönen: (değişti, hat var).
    fn sec(&mut self) -> (bool, bool) {
        let k = self.nic.link();
        let o = self.oteki.as_mut().is_some_and(|o| o.link());
        if !o || k && self.nic.name() != WIFI {
            return (false, k);
        }
        core::mem::swap(&mut self.nic, self.oteki.as_mut().expect("öteki kart"));
        // Eldeki çerçeveler eski ağındır.
        (self.rx_n, self.tx_n) = (None, 0);
        for _ in 0..2048 {
            if self.nic.recv(&mut self.rx[..]).is_none() {
                break;
            }
        }
        (true, true)
    }

    fn kartlar(&self) -> impl Iterator<Item = &dyn Nic> {
        core::iter::once(&*self.nic).chain(self.oteki.as_deref())
    }

    fn bak(&mut self) -> bool {
        if self.rx_n.is_none() {
            self.rx_n = self.nic.recv(&mut self.rx[..]).filter(|n| *n <= MAX_FRAME);
        }
        self.rx_n.is_some()
    }
}

impl Device for Kart {
    type RxToken<'a> = Rx<'a>;
    type TxToken<'a> = Tx<'a>;

    fn receive(&mut self, _: Instant) -> Option<(Rx<'_>, Tx<'_>)> {
        if self.kalan == 0 || !self.bak() {
            return None;
        }
        self.kalan -= 1;
        let n = self.rx_n.take()?;
        Some((Rx(&self.rx[..n]), Tx { nic: &mut *self.nic, buf: &mut self.tx, n: &mut self.tx_n }))
    }

    fn transmit(&mut self, _: Instant) -> Option<Tx<'_>> {
        if self.tx_n > 0 {
            if !self.nic.send(&self.tx[..self.tx_n]) {
                return None;
            }
            self.tx_n = 0;
        }
        Some(Tx { nic: &mut *self.nic, buf: &mut self.tx, n: &mut self.tx_n })
    }

    fn capabilities(&self) -> DeviceCapabilities {
        let mut c = DeviceCapabilities::default();
        c.medium = Medium::Ethernet;
        c.max_transmission_unit = MAX_FRAME;
        c
    }
}

struct Ag {
    kart: Kart,
    ag: Interface,
    soketler: SocketSet<'static>,
    dhcp: SocketHandle,
    dns: SocketHandle,
    adres: Option<Ipv4Cidr>,
    gecit: Option<Ipv4Address>,
    dnsler: Vec<Ipv4Address>,
    kablo: bool,
    kabloya_bak: u64,
    /// Kayıtlı Wi-Fi ağları bu anda, hat yoksa aranır.
    wifi_ac: u64,
    /// Soketlere dokunuldu: beklemeden yokla.
    kirli: bool,
    sonraki: u64,
    /// RST'si gidince silinecek TCP soketleri.
    atilan: Vec<SocketHandle>,
}

static AG: Global<Option<Ag>> = Global::new(None);
static ARANDI: AtomicBool = AtomicBool::new(false);

fn an() -> Instant {
    Instant::from_millis(arch::ticks() as i64)
}

/// Wi-Fi kartının adı; ötekiler kabloludur.
pub const WIFI: &str = "mt7921 (Wi-Fi)";

/// Kartı bir kez arar; kablolu kart ya da kablo yoksa sıra kayıtlı Wi-Fi ağlarınındır. Açılışı geciktirmesin diye ilk boş anda ya da ilk istekte çağrılır.
pub fn baslat() {
    if ARANDI.swap(true, Relaxed) {
        return;
    }
    match super::find() {
        Some(nic) => _ = kur(nic),
        None => super::wifi::acilis(),
    }
}

/// Yığını kartın üstüne kurar. Yığın bir kez kurulur: Wi-Fi yeniden açılınca aynı kart sürer,
/// ikinci kart ötekinin yanına konur, üçüncüsü için `false`.
pub fn kur(nic: Box<dyn Nic>) -> bool {
    if let Some(a) = AG.get() {
        if a.kart.kartlar().any(|k| k.name() == nic.name()) {
            return a.kart.kartlar().any(|k| k.name() == nic.name() && k.mac() == nic.mac());
        }
        let bos = a.kart.oteki.is_none();
        a.kart.oteki.get_or_insert(nic);
        return bos;
    }
    let mut kart =
        Kart { nic, oteki: None, rx: Box::new([0; MAX_FRAME]), rx_n: None, tx: Box::new([0; MAX_FRAME]), tx_n: 0, kalan: 0 };
    let mut c = Config::new(HardwareAddress::Ethernet(EthernetAddress(kart.nic.mac())));
    c.random_seed = rastgele::sayi();
    let ag = Interface::new(c, &mut kart, an());
    let mut soketler = SocketSet::new(Vec::new());
    let dhcp = soketler.add(dhcpv4::Socket::new());
    let dns = soketler.add(dns::Socket::new(&[], Vec::new()));
    *AG.get() = Some(Ag {
        kart,
        ag,
        soketler,
        dhcp,
        dns,
        adres: None,
        gecit: None,
        dnsler: Vec::new(),
        kablo: false,
        kabloya_bak: 0,
        wifi_ac: arch::ticks() + HAT_MS,
        kirli: true,
        sonraki: 0,
        atilan: Vec::new(),
    });
    true
}

impl Ag {
    fn dhcp_olaylari(&mut self) {
        while let Some(e) = self.soketler.get_mut::<dhcpv4::Socket>(self.dhcp).poll() {
            (self.adres, self.gecit, self.dnsler) = match e {
                dhcpv4::Event::Configured(c) => (Some(c.address), c.router, c.dns_servers.to_vec()),
                dhcpv4::Event::Deconfigured => (None, None, Vec::new()),
            };
            let adres = self.adres;
            self.ag.update_ip_addrs(|a| {
                a.clear();
                let _ = adres.map(|c| a.push(IpCidr::Ipv4(c)));
            });
            let yollar = self.ag.routes_mut();
            yollar.remove_default_ipv4_route();
            if let Some(g) = self.gecit {
                let _ = yollar.add_default_ipv4_route(g);
            }
            let d: Vec<IpAddress> = self.dnsler.iter().map(|d| IpAddress::Ipv4(*d)).collect();
            self.soketler.get_mut::<dns::Socket>(self.dns).update_servers(&d);
        }
    }
}

/// Bir tur: gelenler, gidenler, süresi dolanlar. Yapacak bir şey yoksa yalnız kartın kuyruğuna
/// bakar. Dönen: (soketlerde bir şey değişti, kartta daha iş var).
pub fn yokla(now: u64) -> (bool, bool) {
    let Some(a) = AG.get() else { return (false, false) };
    if now >= a.kabloya_bak {
        a.kabloya_bak = now + 500;
        let (degisti, k) = a.kart.sec();
        if k {
            a.wifi_ac = a.wifi_ac.max(now + 1000);
        } else if now >= a.wifi_ac {
            a.wifi_ac = u64::MAX;
            super::wifi::acilis();
        }
        if degisti {
            a.ag.set_hardware_addr(HardwareAddress::Ethernet(EthernetAddress(a.kart.nic.mac())));
        }
        if degisti || k != a.kablo {
            // Başka bir ağa takılmış olabilir: adres baştan istenir.
            a.kablo = k;
            a.kirli = true;
            a.soketler.get_mut::<dhcpv4::Socket>(a.dhcp).reset();
        }
    }
    if !a.kart.bak() && !a.kirli && now < a.sonraki {
        return (false, false);
    }
    a.kirli = false;
    a.kart.kalan = TUR;
    let r = a.ag.poll(an(), &mut a.kart, &mut a.soketler);
    for h in a.atilan.drain(..) {
        a.soketler.remove(h);
    }
    a.dhcp_olaylari();
    a.sonraki = a.ag.poll_at(an(), &a.soketler).map_or(u64::MAX, |t| t.total_millis() as u64);
    (r == PollResult::SocketStateChanged, a.kart.kalan == 0)
}

/// Soketlere dokunan görevden sonra; bir sonraki tur beklemesin.
pub fn dokunuldu() {
    if let Some(a) = AG.get() {
        a.kirli = true;
    }
}

pub fn var() -> bool {
    AG.get().is_some()
}

pub fn hazir() -> bool {
    AG.get().as_ref().is_some_and(|a| a.kablo && a.adres.is_some())
}

/// Bu bilgisayarın adresi.
pub fn adres() -> Option<Ipv4Address> {
    AG.get().as_ref().filter(|a| a.kablo).and_then(|a| a.adres).map(|c| c.address())
}

/// Kapanış ve panik.
pub fn kapat() {
    super::mt7921::kapat();
    if let Some(a) = AG.get() {
        a.kart.nic.shut();
        if let Some(o) = &mut a.kart.oteki {
            o.shut();
        }
    }
}

pub fn bilgi() -> String {
    let Some(a) = AG.get() else {
        return format!("{}\n", kartsiz());
    };
    let yaz = |v: Option<String>| v.unwrap_or_else(|| "yok".into());
    let dnsler: Vec<_> = a.dnsler.iter().map(|d| d.to_string()).collect();
    let ad = |n: &dyn Nic| match n.bilgi() {
        b if b.is_empty() => String::from(n.name()),
        b => format!("{} ({b})", n.name()),
    };
    let oteki = match &a.kart.oteki {
        Some(o) if o.name() == WIFI => format!("Öteki   {}: {}\n", ad(&**o), super::wifi::mesaj()),
        Some(o) => format!("Öteki   {}: kablo takılı değil\n", ad(&**o)),
        None => String::new(),
    };
    format!(
        "Kart    {}\n{oteki}MAC     {}\n{}\nAdres   {}\nGeçit   {}\nDNS     {}\nHTTPS   {}\n",
        ad(&*a.kart.nic),
        EthernetAddress(a.kart.nic.mac()),
        if a.kart.nic.name() == WIFI {
            format!("Wi-Fi   {}", super::wifi::mesaj())
        } else {
            format!("Kablo   {}", if a.kablo { "takılı" } else { "takılı değil" })
        },
        a.adres.map_or("bekleniyor (DHCP)".into(), |c| c.to_string()),
        yaz(a.gecit.map(|g| g.to_string())),
        yaz((!dnsler.is_empty()).then(|| dnsler.join(", "))),
        if rastgele::hazir() { "hazır" } else { RASTGELE_YOK },
    )
}

/// Yığın kurulu değilken nedeni.
pub fn kartsiz() -> String {
    if super::mt7921::var() {
        return format!("Wi-Fi bağlı değil ({}); Ayarlar > Wi-Fi'den bağlan", super::wifi::mesaj_ya_da("kapalı"));
    }
    let neden = match super::rtl8168::neden() {
        "" => super::e1000::neden(),
        n => n,
    };
    match neden {
        "" => "Ağ kartı yok (virtio-net, e1000, e1000e, I219, RTL8168 ve MT7921 Wi-Fi tanınır)".into(),
        n => n.into(),
    }
}

pub const RASTGELE_YOK: &str = "kapalı: işlemcide rastgele sayı üreteci (RDRAND) yok";

/// Görevde bağlantı kurulmuşken `AG` hep vardır; bir kez kurulur ve silinmez.
fn ag() -> &'static mut Ag {
    AG.get().as_mut().expect("ağ kurulmadı")
}

// ------------------------------------------------------------ Bekleyen işler

/// DHCP'den adres gelene kadar bekler.
pub fn adres_bekle(id: i64) -> Sonuc<()> {
    let son = arch::ticks() + BAGLANMA_MS;
    while !hazir() {
        if !bekle(id, son)? {
            let a = ag();
            return Err(match (a.kablo, a.kart.nic.name() == WIFI) {
                (true, _) => "Ağ adresi alınamadı (DHCP yanıtı yok)".into(),
                (_, true) => kartsiz(),
                _ if super::mt7921::var() => format!("Ağ kablosu takılı değil. {}", kartsiz()),
                _ => "Ağ kablosu takılı değil".into(),
            });
        }
    }
    Ok(())
}

/// Sunucu adının IPv4 adresleri.
pub fn coz(id: i64, ad: &str) -> Sonuc<Vec<Ipv4Address>> {
    if let Ok(ip) = ad.parse() {
        return Ok(vec![ip]);
    }
    let yok = || format!("Sunucu adı bulunamadı: {ad}");
    let a = ag();
    if a.dnsler.is_empty() {
        return Err("Ağda DNS sunucusu yok".into());
    }
    let s = a.soketler.get_mut::<dns::Socket>(a.dns);
    let q = s.start_query(a.ag.context(), ad.trim_end_matches('.'), DnsQueryType::A).map_err(|_| yok())?;
    let son = arch::ticks() + DNS_MS;
    loop {
        let a = ag();
        let s = a.soketler.get_mut::<dns::Socket>(a.dns);
        match s.get_query_result(q) {
            Ok(ipler) => {
                let v4 = ipler.iter().map(|ip| {
                    let IpAddress::Ipv4(ip) = ip;
                    *ip
                });
                let v4: Vec<_> = v4.collect();
                return if v4.is_empty() { Err(yok()) } else { Ok(v4) };
            }
            Err(dns::GetQueryResultError::Failed) => return Err(yok()),
            Err(dns::GetQueryResultError::Pending) => {}
        }
        let r = bekle(id, son);
        if !matches!(r, Ok(true)) {
            let a = ag();
            a.soketler.get_mut::<dns::Socket>(a.dns).cancel_query(q);
            r?;
            return Err("DNS sunucusu yanıt vermiyor".into());
        }
    }
}

/// `id` isteğinin TCP bağlantısı; bırakılınca kesilir.
pub struct Tcp {
    id: i64,
    h: SocketHandle,
    /// Bu kadar ms hiçbir şey gelmezse ya da gitmezse vazgeçilir.
    pub bos: u64,
    bekle: Bekle,
}

/// Görevin uyuması: ağda bir şey değişince ya da verilen anda uyanır, süre dolduysa `false`.
pub type Bekle = fn(i64, u64) -> Sonuc<bool>;

impl Drop for Tcp {
    fn drop(&mut self) {
        self.soket().abort();
        let a = ag();
        a.atilan.push(self.h);
        a.kirli = true;
    }
}

impl Tcp {
    pub fn baglan(id: i64, ipler: &[Ipv4Address], kapi: u16) -> Sonuc<Self> {
        static YEREL: Global<u16> = Global::new(0);
        let mut hata = String::from("Sunucuya bağlanılamadı");
        for ip in ipler.iter().take(3) {
            let y = YEREL.get();
            *y = if *y < 49152 { 49152 + rastgele::sayi() as u16 % 16000 } else { y.wrapping_add(1) };
            let yerel = (*y).max(49152);
            let mut s = tcp::Socket::new(
                tcp::SocketBuffer::new(vec![0; ALMA]),
                tcp::SocketBuffer::new(vec![0; VERME]),
            );
            s.set_nagle_enabled(false);
            let a = ag();
            s.connect(a.ag.context(), (*ip, kapi), yerel).map_err(|_| format!("{ip}:{kapi} adresine bağlanılamaz"))?;
            let t = Self { id, h: a.soketler.add(s), bos: BOS_MS, bekle };
            let son = arch::ticks() + BAGLANMA_MS;
            loop {
                match t.soket().state() {
                    tcp::State::Established | tcp::State::CloseWait => return Ok(t),
                    tcp::State::Closed => {
                        hata = format!("Sunucu bağlantıyı kabul etmedi ({ip}:{kapi})");
                        break;
                    }
                    _ => {}
                }
                if !bekle(id, son)? {
                    hata = format!("Sunucuya ulaşılamadı ({ip}:{kapi})");
                    break;
                }
            }
        }
        Err(hata)
    }

    /// Kapıyı dinler, biri bağlanınca döner. Aynı kapıyı birkaç görev dinleyebilir.
    pub fn dinle(id: i64, kapi: u16, bekle: Bekle) -> Sonuc<Self> {
        let mut s = tcp::Socket::new(tcp::SocketBuffer::new(vec![0; ALMA]), tcp::SocketBuffer::new(vec![0; 2 * VERME]));
        s.set_nagle_enabled(false);
        s.listen(kapi).map_err(|_| format!("{kapi} kapısı dinlenemiyor"))?;
        let a = ag();
        let t = Self { id, h: a.soketler.add(s), bos: BOS_MS, bekle };
        a.kirli = true;
        loop {
            match t.soket().state() {
                tcp::State::Established | tcp::State::CloseWait => return Ok(t),
                tcp::State::Listen | tcp::State::SynReceived => {}
                _ => return Err(KOPTU.into()),
            }
            bekle(id, u64::MAX)?;
        }
    }

    /// Yazılanların hepsi karşıya ulaşana kadar bekler ve bağlantıyı kapatır.
    pub fn bitir(&mut self) -> Sonuc<()> {
        self.soket().close();
        ag().kirli = true;
        let mut son = arch::ticks() + self.bos;
        let mut kalan = usize::MAX;
        loop {
            let s = self.soket();
            match s.state() {
                tcp::State::Closed | tcp::State::TimeWait => {
                    return if s.send_queue() == 0 { Ok(()) } else { Err(KOPTU.into()) };
                }
                // Hepsi alındı; karşı taraf kapatmıyorsa çok beklenmez.
                tcp::State::FinWait2 if kalan != 0 => (kalan, son) = (0, arch::ticks() + 1000),
                _ if s.send_queue() < kalan => (kalan, son) = (s.send_queue(), arch::ticks() + self.bos),
                _ => {}
            }
            // Okunmayan veri pencereyi kapatıp kapanışı geciktirmesin.
            while self.soket().can_recv() {
                let _ = self.soket().recv(|b| (b.len(), ()));
            }
            if !(self.bekle)(self.id, son)? {
                return if matches!(self.soket().state(), tcp::State::FinWait2) { Ok(()) } else { Err(KOPTU.into()) };
            }
        }
    }

    /// Başvuru `bekle`nin öte yanına taşınmaz.
    fn soket(&self) -> &'static mut tcp::Socket<'static> {
        ag().soketler.get_mut(self.h)
    }
}

const KOPTU: &str = "Bağlantı koptu";

impl Akis for Tcp {
    fn oku(&mut self, buf: &mut [u8]) -> Sonuc<usize> {
        let son = arch::ticks() + self.bos;
        loop {
            let s = self.soket();
            if s.can_recv() {
                ag().kirli = true;
                return self.soket().recv_slice(buf).map_err(|_| KOPTU.into());
            }
            match s.state() {
                tcp::State::CloseWait => return Ok(0),
                tcp::State::Established => {}
                _ => return Err(KOPTU.into()),
            }
            if !(self.bekle)(self.id, son)? {
                return Err("Sunucu yanıt vermiyor".into());
            }
        }
    }

    fn yaz(&mut self, mut veri: &[u8]) -> Sonuc<()> {
        let mut son = arch::ticks() + self.bos;
        while !veri.is_empty() {
            let n = self.soket().send_slice(veri).map_err(|_| String::from(KOPTU))?;
            ag().kirli = true;
            veri = &veri[n..];
            if n > 0 {
                son = arch::ticks() + self.bos;
            } else if !(self.bekle)(self.id, son)? {
                return Err("Sunucu yanıt vermiyor".into());
            }
        }
        Ok(())
    }
}
