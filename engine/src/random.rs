use hmac::{Hmac, Mac};
use sha2::Sha256;

#[derive(Debug, Clone)]
pub(crate) enum Random {
    Legacy { seed: u32, cursor: u32 },
    Secret { key: [u8; 32], cursor: u64 },
}

impl Random {
    pub(crate) fn legacy(seed: u32) -> Self {
        Self::Legacy { seed, cursor: seed }
    }

    pub(crate) fn secret(key: [u8; 32]) -> Self {
        Self::Secret { key, cursor: 0 }
    }

    pub(crate) fn index(&mut self, len: usize) -> usize {
        match self {
            Self::Legacy { cursor, .. } => legacy_index(next(cursor), len),
            Self::Secret { key, cursor } => {
                let take = *cursor;
                *cursor += 1;
                secret_index(key, b"deck-and-mystery", take, len)
            }
        }
    }

    pub(crate) fn growth(&self, event: u32, len: usize) -> usize {
        match self {
            Self::Legacy { seed, .. } => legacy_index(next(&mut seed.wrapping_add(event)), len),
            Self::Secret { key, .. } => secret_index(key, b"growth", u64::from(event), len),
        }
    }
}

fn next(cursor: &mut u32) -> u32 {
    *cursor = cursor.wrapping_add(0x6D2B79F5);
    let mut t = *cursor;
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    t ^ (t >> 14)
}

fn legacy_index(number: u32, len: usize) -> usize {
    ((u64::from(number) * len as u64) >> 32) as usize
}

fn secret_index(key: &[u8; 32], domain: &[u8], event: u64, len: usize) -> usize {
    let modulus = len as u64;
    let threshold = modulus.wrapping_neg() % modulus;
    for attempt in 0_u64.. {
        let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts 32-byte keys");
        mac.update(domain);
        mac.update(&event.to_le_bytes());
        mac.update(&attempt.to_le_bytes());
        let bytes = mac.finalize().into_bytes();
        let number = u64::from_le_bytes(bytes[..8].try_into().expect("eight bytes"));
        if number >= threshold {
            return (number % modulus) as usize;
        }
    }
    unreachable!()
}
