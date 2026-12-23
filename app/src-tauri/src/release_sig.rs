//! Check `SHA256SUMS.txt.minisig` against the Fuwa release public key (same rules as fuwa-core and sign-sums.bat).

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use blake2::{Blake2b512, Digest as BlakeDigest};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use sha2::Sha256;
use std::path::Path;

const PUB: &str = include_str!("../../../tools/shared/fuwa-release.pub");
const MAX_SUMS: usize = 16 * 1024;
const MAX_SIG: usize = 8 * 1024;

struct Key {
    keynum: [u8; 8],
    pk: VerifyingKey,
}

fn parse_pubkey(text: &str) -> Result<Key, String> {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("untrusted comment:"))
        .ok_or("The Fuwa release public key file is missing or wrong.")?;
    let raw = B64.decode(line).map_err(|_| "The Fuwa release public key file is missing or wrong.".to_string())?;
    if raw.len() != 42 || raw[0..2] != *b"Ed" {
        return Err("Fuwa checks an Ed25519 minisign key (minisign -G -E). This key is a different kind.".into());
    }
    let mut keynum = [0u8; 8];
    keynum.copy_from_slice(&raw[2..10]);
    let pk = VerifyingKey::from_bytes(raw[10..42].try_into().unwrap())
        .map_err(|_| "The Fuwa release public key file is missing or wrong.".to_string())?;
    Ok(Key { keynum, pk })
}

fn verify_sums(sums: &[u8], sig_text: &str, key: &Key) -> Result<(), String> {
    let lines: Vec<&str> = sig_text.lines().map(|l| l.trim_end_matches(['\r', '\n'])).filter(|l| !l.is_empty()).collect();
    if lines.len() < 4 || !lines[0].starts_with("untrusted comment: ") || !lines[2].starts_with("trusted comment: ") {
        return Err("SHA256SUMS.txt.minisig isn't a minisign signature.".into());
    }
    let trusted = &lines[2]["trusted comment: ".len()..];
    if trusted.chars().any(|c| c != '\t' && c.is_control()) {
        return Err("SHA256SUMS.txt.minisig isn't a minisign signature.".into());
    }
    let raw = B64.decode(lines[1].trim()).map_err(|_| "SHA256SUMS.txt.minisig isn't a minisign signature.".to_string())?;
    if raw.len() != 74 {
        return Err("SHA256SUMS.txt.minisig isn't a minisign signature.".into());
    }
    let alg = &raw[0..2];
    if raw[2..10] != key.keynum {
        return Err("SHA256SUMS.txt.minisig was made by a different key.".into());
    }
    let sig = Signature::from_slice(&raw[10..74]).map_err(|_| "SHA256SUMS.txt.minisig isn't a minisign signature.".to_string())?;
    let signed: Vec<u8> = if alg == b"ED" {
        Blake2b512::digest(sums).to_vec()
    } else if alg == b"Ed" {
        sums.to_vec()
    } else {
        return Err("Fuwa checks Ed25519 minisign signatures, not this other kind.".into());
    };
    key.pk
        .verify(&signed, &sig)
        .map_err(|_| "SHA256SUMS.txt.minisig doesn't match SHA256SUMS.txt.".to_string())?;
    let global = B64.decode(lines[3].trim()).map_err(|_| "SHA256SUMS.txt.minisig isn't a minisign signature.".to_string())?;
    if global.len() != 64 {
        return Err("SHA256SUMS.txt.minisig isn't a minisign signature.".into());
    }
    let global = Signature::from_slice(&global).map_err(|_| "SHA256SUMS.txt.minisig isn't a minisign signature.".to_string())?;
    let mut comment = raw[10..74].to_vec();
    comment.extend_from_slice(trusted.as_bytes());
    key.pk
        .verify(&comment, &global)
        .map_err(|_| "SHA256SUMS.txt.minisig doesn't match SHA256SUMS.txt.".to_string())?;
    Ok(())
}

fn read_limited(path: &Path, max: usize) -> Result<String, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    if data.len() > max {
        return Err(format!("{} is far too large.", path.file_name().and_then(|n| n.to_str()).unwrap_or("file")));
    }
    String::from_utf8(data).map_err(|_| "The checksum file isn't plain text.".to_string())
}

/// Same check as `sign-sums.bat … verify` before a GitHub upload.
pub fn verify_checksum_signature(rel: &Path) -> Result<(), String> {
    let sums_path = rel.join("SHA256SUMS.txt");
    let sig_path = rel.join("SHA256SUMS.txt.minisig");
    let sums = read_limited(&sums_path, MAX_SUMS)?;
    let sig = read_limited(&sig_path, MAX_SIG)?;
    let key = parse_pubkey(PUB)?;
    verify_sums(sums.as_bytes(), &sig, &key)
}

fn sha256_hex(path: &Path) -> Result<String, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", Sha256::digest(&data)))
}

/// Each line in SHA256SUMS.txt must match the file named on that line (build-all.bat layout).
pub fn verify_checksum_entries(rel: &Path, artifacts: &[String]) -> Result<(), String> {
    let sums_path = rel.join("SHA256SUMS.txt");
    let text = read_limited(&sums_path, MAX_SUMS)?;
    let mut listed = std::collections::HashMap::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let (hash, name) = line
            .split_once("  ")
            .ok_or_else(|| format!("SHA256SUMS.txt has a bad line: {line}"))?;
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("SHA256SUMS.txt has a bad hash.".into());
        }
        listed.insert(name.to_string(), hash.to_ascii_lowercase());
    }
    for name in artifacts {
        let expected = listed.get(name).ok_or_else(|| format!("SHA256SUMS.txt doesn't list {name}."))?;
        let path = rel.join(name);
        let got = sha256_hex(&path)?;
        if &got != expected {
            return Err(format!("{name} doesn't match SHA256SUMS.txt."));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_pubkey_is_the_fuwa_release_key() {
        assert!(parse_pubkey(PUB).is_ok());
        assert!(PUB.contains("RWSN03CLnMgIN8rq+RsYDunRnAH0lh1MSnABtFNEhzHP6xBbLqarR0lw"));
    }

    #[test]
    fn bad_signature_is_refused() {
        let key = parse_pubkey(PUB).unwrap();
        let err = verify_sums(b"aa\n", "nope\n", &key).unwrap_err();
        assert!(err.contains("minisign"));
    }

    #[test]
    fn checksum_lines_must_match_files() {
        let dir = std::env::temp_dir().join(format!("fuwa-dev-sums-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.bin"), b"ok").unwrap();
        let hash = format!("{:x}", Sha256::digest(b"ok"));
        std::fs::write(dir.join("SHA256SUMS.txt"), format!("{hash}  a.bin\n")).unwrap();
        verify_checksum_entries(&dir, &["a.bin".into()]).unwrap();
        std::fs::write(dir.join("a.bin"), b"no").unwrap();
        assert!(verify_checksum_entries(&dir, &["a.bin".into()]).unwrap_err().contains("doesn't match"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}