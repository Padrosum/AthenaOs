//! HD Audio: PC hoparlörünün yerine geçen kare dalga.

/// İlk çalışan denetleyiciyi ve hoparlör/kulaklık çıkışını hazırlar.
pub fn init() {}

/// Ton değişince ve saat kesmesinden çağrılır; 0 susturur. Ses kartı yoksa bir şey yapmaz.
pub fn tone(_hz: u32) {}

/// Saat kesmesinden saniyede 1000 kez çağrılır: örnekleri tampona yazar. Bellek ayırmamalı.
pub fn on_tick() {}
