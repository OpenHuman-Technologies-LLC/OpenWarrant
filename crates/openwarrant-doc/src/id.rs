// SPDX-License-Identifier: Apache-2.0
//! Ids (§5.1): `<NS>-<code>`, the code at least 4 Crockford base32 characters.

use sha2::{Digest, Sha256};
use std::collections::HashSet;

/// Crockford base32: `0-9` and `A-Z` without `I L O U`.
pub const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// `<NS>-<code>`: NS is `[A-Z][A-Z0-9]*`, code is 4 or more Crockford characters.
pub fn valid_id(id: &str) -> bool {
    let Some((ns, code)) = id.split_once('-') else {
        return false;
    };
    ns.bytes().next().is_some_and(|b| b.is_ascii_uppercase())
        && ns
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && code.len() >= 4
        && code.bytes().all(|b| CROCKFORD.contains(&b))
}

/// Mint an id from a hash of the title, the time and the creating session.
/// The code is the first 4 characters of the hash's base32; on a collision
/// with `taken` it is extended one character at a time until unique.
pub fn mint_id(
    ns: &str,
    title: &str,
    time: &str,
    session: &str,
    taken: &HashSet<String>,
) -> String {
    let mut salt = 0u32;
    loop {
        let mut h = Sha256::new();
        for part in [title, time, session] {
            h.update(part.as_bytes());
            h.update([0]);
        }
        if salt > 0 {
            h.update(salt.to_be_bytes());
        }
        let code = base32(&h.finalize());
        for n in 4..=code.len() {
            let id = format!("{ns}-{}", &code[..n]);
            if !taken.contains(&id) {
                return id;
            }
        }
        salt += 1; // every prefix of the 52-character code taken: rehash.
    }
}

fn base32(bytes: &[u8]) -> String {
    let (mut out, mut acc, mut bits) = (String::new(), 0u32, 0);
    for &b in bytes {
        acc = (acc << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(CROCKFORD[((acc >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(CROCKFORD[((acc << (5 - bits)) & 31) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_valid_deterministic_and_extended_on_collision() {
        let none = HashSet::new();
        let a = mint_id("OW", "Refresh tokens", "2026-12-05T18:00:00Z", "s1", &none);
        assert!(valid_id(&a) && a.len() == 7, "{a}");
        assert_eq!(
            a,
            mint_id("OW", "Refresh tokens", "2026-12-05T18:00:00Z", "s1", &none)
        );
        assert_ne!(
            a,
            mint_id("OW", "Refresh tokens", "2026-12-05T18:00:00Z", "s2", &none)
        );
        let b = mint_id(
            "OW",
            "Refresh tokens",
            "2026-12-05T18:00:00Z",
            "s1",
            &HashSet::from([a.clone()]),
        );
        assert!(b.starts_with(&a) && b.len() == 8, "{b}");
    }

    #[test]
    fn id_syntax() {
        for good in ["OW-7K3Q", "OW-AAAAA", "X1-0000"] {
            assert!(valid_id(good), "{good}");
        }
        for bad in [
            "OW-7K3",
            "ow-7K3Q",
            "OW-7K3I",
            "OW-7K3U",
            "OW7K3Q",
            "-7K3Q",
            "1W-7K3Q",
            "OW-7K3Q-X",
        ] {
            assert!(!valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn base32_of_known_bytes() {
        assert_eq!(base32(&[0xff, 0x00]), "ZW00");
        assert_eq!(base32(&[0; 32]).len(), 52);
    }
}
