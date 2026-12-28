// SPDX-License-Identifier: BSD-3-Clause-Clear
//! MediaTek MT7921 / MT7961 Wi-Fi sürücüsünün donanımdan bağımsız kısmı.
//!
//! LeandrOS'tan alındı (https://github.com/forain/leandros, `drivers/src/mt76`, aadc1e7); orası da
//! Linux'un mt76 sürücüsünden çevirmiş. Telif ve koşullar: `LICENSE.mt76`. Dosyalar olabildiğince
//! özgün hâliyle durur ki yeni sürümü almak kolay olsun; KatharsisOS'a özgü kısım `kernel/src/net/mt7921.rs`.
#![no_std]
#![allow(dead_code, clippy::all)]
extern crate alloc;

pub mod bus;
pub mod dma;
pub mod fw;
pub mod mcu;
pub mod op;
pub mod regs;
/// Sahte kart ve hava: sınamalar ve çekirdeğin `wifi-sim` özelliği için; kullanılmazsa derlemeye girmez.
pub mod sim;
pub mod sta;

// `sta.rs` bunları özgün adlarıyla arar.
use wifi80211::{iwl_sae, wifi_crypto, wifi_frame, wifi_ht, wifi_sta};
