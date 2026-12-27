use super::*;
use alloc::vec;

fn dosya(tur: u16, kanal: u16, hiz: u32, bit: u16, veri: &[u8]) -> Vec<u8> {
    let mut d = b"RIFF\0\0\0\0WAVE".to_vec();
    // Tek boylu bir ara parça: ardındaki dolgu baytı atlanmalı.
    d.extend(b"LIST\x03\0\0\0abc\0fmt \x10\0\0\0");
    d.extend(tur.to_le_bytes());
    d.extend(kanal.to_le_bytes());
    d.extend(hiz.to_le_bytes());
    d.extend((hiz * kanal as u32 * bit as u32 / 8).to_le_bytes());
    d.extend((kanal * bit / 8).to_le_bytes());
    d.extend(bit.to_le_bytes());
    d.extend(b"data");
    d.extend((veri.len() as u32).to_le_bytes());
    d.extend(veri);
    d
}

#[test]
fn bicimler() {
    let c = |tur, kanal, bit, v: &[u8]| coz(&dosya(tur, kanal, 44100, bit, v)).unwrap();
    assert_eq!(c(1, 1, 16, &[1, 0, 0xFF, 0x7F, 0, 0x80]), Wav { hiz: 44100, stereo: false, veri: vec![1, 32767, -32768] });
    assert_eq!(c(1, 1, 8, &[128, 0, 255]).veri, [0, -32768, 32512]);
    assert_eq!(c(1, 1, 24, &[9, 1, 0, 9, 0, 0x80]).veri, [1, -32768]);
    assert_eq!(c(1, 1, 32, &[9, 9, 1, 0]).veri, [1]);
    let f: Vec<u8> = [0.5f32, -2.0, f32::NAN].iter().flat_map(|x| x.to_le_bytes()).collect();
    assert_eq!(c(3, 1, 32, &f).veri, [16383, -32768, 0]);
    let s = c(1, 2, 16, &[1, 0, 2, 0, 3, 0, 4, 0, 5]);
    assert!(s.stereo && s.veri == [1, 2, 3, 4], "yarım kare atılır");
    assert_eq!(c(1, 3, 8, &[128, 129, 200, 130, 131, 200]).veri, [0, 256, 512, 768]);
}

#[test]
fn bozuk_dosyalar() {
    let iyi = dosya(1, 2, 48000, 16, &[1, 0, 2, 0]);
    // Her yerinden kesilen dosya hata verir ya da çalınır, çekirdeği durdurmaz.
    for n in 0..iyi.len() {
        let _ = coz(&iyi[..n]);
    }
    for i in 0..iyi.len() {
        for b in [0, 1, 0x7F, 0xFF] {
            let mut d = iyi.clone();
            d[i] = b;
            let _ = coz(&d);
        }
    }
    let mut uzun = iyi.clone();
    let n = uzun.len();
    uzun[n - 8..n - 4].fill(0xFF);
    assert_eq!(coz(&uzun).unwrap().veri, [1, 2], "akıştan yazılan dosyada boy bilinmez");
    assert!(coz(b"ID3 mp3").unwrap_err().contains("değil"));
    assert!(coz(&dosya(17, 1, 44100, 4, &[0; 8])).unwrap_err().contains("biçim 17"));
    assert!(coz(&dosya(1, 1, 44100, 16, &[])).unwrap_err().contains("ses yok"));
    assert!(coz(&dosya(1, 0, 44100, 16, &[0; 8])).is_err());
}

#[test]
fn hiz_donusur() {
    let v = [0, 100, 200, 300];
    let yari = adim(24000, 48000);
    let c: Vec<_> = (0..).map_while(|i| ornek(&v, false, i * yari)).collect();
    assert_eq!(c.iter().map(|x| x.0).collect::<Vec<_>>(), [0, 50, 100, 150, 200, 250, 300, 300]);
    assert!(c.iter().all(|x| x.0 == x.1));
    assert_eq!(ornek(&[1, 2, 3, 4], true, 1 << 32), Some((3, 4)));
    assert_eq!(ornek(&[1, 2, 3, 4], true, 2 << 32), None);
    assert_eq!(ornek(&[-32768, 32767], false, 1 << 31), Some((-1, -1)));
    // Bir saniyelik kayıt bir saniye sürer.
    let bir = vec![0i16; 44100];
    let n = (0..).take_while(|i| ornek(&bir, false, i * adim(44100, 48000)).is_some()).count();
    assert!((48000..=48001).contains(&n), "{n}");
}
