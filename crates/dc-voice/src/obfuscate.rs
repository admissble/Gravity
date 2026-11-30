//! UDP traffic obfuscation for Discord voice and media sockets.
//!
//! Defeats DPI (Deep Packet Inspection) fingerprinting of Discord's fixed-size IP discovery
//! packets and constant-cadence 20 ms RTP streams while remaining 100% compatible with
//! Discord's direct voice servers (non-RTP chaff datagrams are silently discarded by the SFU).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Global toggle for UDP anti-DPI obfuscation (enabled by default in Gravity).
static OBFUSCATION_ENABLED: AtomicBool = AtomicBool::new(true);

pub fn is_enabled() -> bool {
    OBFUSCATION_ENABLED.load(Ordering::Acquire)
}

pub fn set_enabled(enabled: bool) {
    OBFUSCATION_ENABLED.store(enabled, Ordering::Release);
}

/// Fast deterministic-free-seed PRNG (SplitMix64) for packet padding and chaff generation.
/// Avoids locking or allocating on the hot UDP audio send path.
pub struct Obfuscator {
    state: u64,
    packets_until_chaff: u32,
}

impl Obfuscator {
    pub fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        let mixed = seed ^ COUNTER.fetch_add(1, Ordering::Relaxed).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mut me = Self {
            state: mixed | 1,
            packets_until_chaff: 9,
        };
        me.packets_until_chaff = me.next_chaff_interval();
        me
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_chaff_interval(&mut self) -> u32 {
        35 + (self.next_u64() % 25) as u32
    }

    /// Fill `buf` with non-RTP/non-RTCP pseudo-random bytes (mimicking STUN/QUIC/DTLS entropy)
    /// so DPI classifiers cannot lock onto a constant 20 ms RTP cadence or packet-size histogram.
    /// Returns `Some(len)` when a chaff datagram should be emitted after a real packet.
    pub fn maybe_chaff(&mut self, buf: &mut [u8; 128]) -> Option<usize> {
        if !is_enabled() {
            return None;
        }
        if self.packets_until_chaff > 0 {
            self.packets_until_chaff -= 1;
            return None;
        }
        self.packets_until_chaff = self.next_chaff_interval();
        let len = 28 + (self.next_u64() as usize % 84);
        // Ensure the first byte does NOT have RTP/RTCP version 2 bits (0b10xxxxxx = 0x80..0xBF)
        // and does NOT match Discord IP discovery (0x00, 0x01 / 0x00, 0x02).
        // Mimic QUIC short-header / DTLS-like leading byte (0x40..0x7F or 0x16..0x17).
        let first = if (self.next_u64() & 1) == 0 {
            0x40 | (self.next_u64() as u8 & 0x3F)
        } else {
            0x17
        };
        buf[0] = first;
        let mut i = 1;
        while i < len {
            let chunk = self.next_u64().to_le_bytes();
            let take = (len - i).min(8);
            buf[i..i + take].copy_from_slice(&chunk[..take]);
            i += take;
        }
        Some(len)
    }
}

impl Default for Obfuscator {
    fn default() -> Self {
        Self::new()
    }
}

/// Fill unused tail bytes `[8..72]` of a 74-byte Discord IP discovery request with random data
/// when obfuscation is enabled, defeating static zero-padded DPI signatures.
pub fn obfuscate_discovery_tail(tail: &mut [u8]) {
    if !is_enabled() {
        return;
    }
    let mut obf = Obfuscator::new();
    for chunk in tail.chunks_mut(8) {
        let bytes = obf.next_u64().to_le_bytes();
        chunk.copy_from_slice(&bytes[..chunk.len()]);
    }
}

/// Emit a best-effort anti-DPI chaff datagram on `socket` when obfuscation is enabled.
pub(crate) fn maybe_emit_chaff(socket: &tokio::net::UdpSocket) {
    if !is_enabled() {
        return;
    }
    thread_local! {
        static OBF: std::cell::RefCell<Obfuscator> = std::cell::RefCell::new(Obfuscator::new());
    }
    let mut buf = [0u8; 128];
    let len = OBF.with(|obf| obf.borrow_mut().maybe_chaff(&mut buf));
    if let Some(len) = len {
        let _ = socket.try_send(&buf[..len]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaff_never_looks_like_rtp_or_discovery() {
        let mut obf = Obfuscator::new();
        let mut buf = [0u8; 128];
        let mut emitted = 0;
        for _ in 0..100 {
            if let Some(len) = obf.maybe_chaff(&mut buf) {
                emitted += 1;
                assert!((28..=112).contains(&len));
                assert_ne!(buf[0] >> 6, 2, "must not look like RTP/RTCP v2");
                assert_ne!(buf[0], 0x00, "must not look like IP discovery");
            }
        }
        assert!(emitted >= 2);
    }

    #[test]
    fn discovery_tail_is_non_zero_when_enabled() {
        set_enabled(true);
        let mut tail = [0u8; 64];
        obfuscate_discovery_tail(&mut tail);
        assert!(tail.iter().any(|&b| b != 0));
    }
}
