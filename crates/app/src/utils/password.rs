//! ≈ `apps/dokploy/src/lib/password-utils.ts`

/// `generateRandomPassword` de `lib/password-utils.ts` (alfanumérico, `/dev/urandom`).
pub fn generate_password(len: usize) -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::io::Read;
    const CHARSET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut bytes = vec![0u8; len * 4];
    let from_os = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_ok();
    if !from_os {
        let state = std::collections::hash_map::RandomState::new();
        for (i, chunk) in bytes.chunks_mut(8).enumerate() {
            let mut h = state.build_hasher();
            h.write_usize(i);
            h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
            let v = h.finish().to_le_bytes();
            chunk.copy_from_slice(&v[..chunk.len()]);
        }
    }
    bytes
        .chunks(4)
        .map(|c| CHARSET[u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize % CHARSET.len()] as char)
        .collect()
}


#[cfg(test)]
mod tests {
    #[test]
    fn password_like_dokploy() {
        let p = super::generate_password(24);
        assert_eq!(p.len(), 24);
        assert!(p.chars().all(|c| c.is_ascii_alphanumeric()));
    }
}
