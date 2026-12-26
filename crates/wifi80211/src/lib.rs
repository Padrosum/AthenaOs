//! 802.11 istasyonunun donanımdan bağımsız kısmı: çerçeveler, WPA2/WPA3 ve bağlanma sırası.
//!
//! LeandrOS'tan alındı (https://github.com/forain/leandros, `drivers/src`, aadc1e7; GPL-3.0).
//! Dosyalar özgün hâliyle durur ki yeni sürümü almak kolay olsun.
#![no_std]
#![allow(dead_code, clippy::all)]
extern crate alloc;

pub mod iwl_sae;
pub mod wifi_crypto;
pub mod wifi_frame;
pub mod wifi_he;
pub mod wifi_ht;
pub mod wifi_sae;
pub mod wifi_sta;
