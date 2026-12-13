//! The key that signs emrac's releases: its fingerprint and public key are part of the binary
//! (`crates/emrac-core/data/release-key.fpr` and `release-key.asc`), so a signature can be
//! checked without that key being in anyone's gpg keyring. Both files are empty until the first
//! signed release; while they are, signing stays optional as before.

pub const FINGERPRINT: &str = include_str!("../data/release-key.fpr");
pub const PUBLIC_KEY: &str = include_str!("../data/release-key.asc");

/// The release key's fingerprint, upper case; empty before the first signed release.
pub fn fingerprint() -> String {
    FINGERPRINT
        .split_whitespace()
        .collect::<String>()
        .to_ascii_uppercase()
}

/// Whether `fpr` is the built-in release key.
pub fn is_builtin(fpr: &str) -> bool {
    let b = fingerprint();
    !b.is_empty() && !PUBLIC_KEY.trim().is_empty() && b == fpr.trim().to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_agree_with_each_other() {
        // both empty (before the first signed release) or both filled in
        assert_eq!(fingerprint().is_empty(), PUBLIC_KEY.trim().is_empty());
        let f = fingerprint();
        assert!(
            f.is_empty() || (f.len() == 40 && f.bytes().all(|b| b.is_ascii_hexdigit())),
            "{f}"
        );
        if !f.is_empty() {
            assert!(PUBLIC_KEY.contains("BEGIN PGP PUBLIC KEY BLOCK"));
        }
    }

    #[test]
    fn an_empty_key_is_never_trusted_as_the_builtin() {
        assert!(!is_builtin(""));
        assert!(
            !is_builtin("0123456789ABCDEF0123456789ABCDEF01234567") || !fingerprint().is_empty()
        );
    }
}
