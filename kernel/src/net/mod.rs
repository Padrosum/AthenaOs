//! Ağ: kart sürücüleri, TCP/IP ve HTTP.

/// Ethernet kartı; yoklamalıdır, hiçbir işlevi beklemez.
#[allow(dead_code)]
pub trait Nic {
    fn mac(&self) -> [u8; 6];
    /// Kablo takılı mı?
    fn link(&mut self) -> bool;
    /// Gelen bir çerçeveyi (FCS'siz, en çok 1514 bayt) `buf`a yazar.
    fn recv(&mut self, buf: &mut [u8]) -> Option<usize>;
    /// Çerçeveyi kuyruğa koyar; yer yoksa ya da kart bozulduysa `false`.
    fn send(&mut self, frame: &[u8]) -> bool;
    /// Kapanış ve panik: DMA durur.
    fn shut(&mut self);
}
