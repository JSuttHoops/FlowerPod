//! Optional integrity information on alternate enclosures applies to the
//! publisher's bytes, before local decoding. Accept the strongest supported
//! SHA-2 algorithm in an SRI set, including multiple hashes for that strength.
use base64::{engine::general_purpose as b64, Engine};
use sha2::{Digest, Sha256, Sha384, Sha512};
use std::io;
enum Hash {
    H256(Sha256),
    H384(Sha384),
    H512(Sha512),
}
pub struct Verification {
    hash: Option<Hash>,
    expected: Vec<Vec<u8>>,
}
fn bad() -> io::Error {
    io::Error::other("The publisher's file check failed.")
}
impl Verification {
    pub fn new(tag: Option<&(String, String)>) -> io::Result<Self> {
        let empty = Self {
            hash: None,
            expected: vec![],
        };
        let Some((kind, value)) = tag else {
            return Ok(empty);
        };
        let mut candidates = vec![];
        let mut strength = 0;
        match kind.to_ascii_lowercase().as_str() {
            "sri" => {
                for token in value.split_ascii_whitespace().take(32) {
                    let Some((alg, key)) = token.split_once('-') else {
                        continue;
                    };
                    let rank = match alg {
                        "sha256" => 32,
                        "sha384" => 48,
                        "sha512" => 64,
                        _ => continue,
                    };
                    if rank > strength {
                        strength = rank;
                        candidates.clear()
                    }
                    if rank == strength {
                        candidates.push(key.split('?').next().unwrap_or_default())
                    }
                }
            }
            "sha256" | "sha-256" => {
                strength = 32;
                candidates.push(value.as_str())
            }
            _ => {
                return Err(io::Error::other(
                    "Unsupported file signature. Try another source.",
                ))
            }
        }
        let hash = match strength {
            32 => Hash::H256(Sha256::new()),
            48 => Hash::H384(Sha384::new()),
            64 => Hash::H512(Sha512::new()),
            _ => return Err(bad()),
        };
        let expected = candidates
            .into_iter()
            .filter_map(|s| {
                if s.len() == strength * 2 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return (0..strength)
                        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok())
                        .collect::<Option<Vec<_>>>();
                }
                let s = s.trim_end_matches('=');
                b64::STANDARD_NO_PAD
                    .decode(s)
                    .or_else(|_| b64::URL_SAFE_NO_PAD.decode(s))
                    .ok()
                    .filter(|b| b.len() == strength)
            })
            .collect::<Vec<_>>();
        if expected.is_empty() {
            return Err(bad());
        }
        Ok(Self {
            hash: Some(hash),
            expected,
        })
    }
    pub fn update(&mut self, bytes: &[u8]) {
        match &mut self.hash {
            Some(Hash::H256(h)) => h.update(bytes),
            Some(Hash::H384(h)) => h.update(bytes),
            Some(Hash::H512(h)) => h.update(bytes),
            None => (),
        }
    }
    pub fn finish(&mut self) -> io::Result<()> {
        let bytes = match self.hash.take() {
            Some(Hash::H256(h)) => h.finalize().to_vec(),
            Some(Hash::H384(h)) => h.finalize().to_vec(),
            Some(Hash::H512(h)) => h.finalize().to_vec(),
            None => return Ok(()),
        };
        if self.expected.contains(&bytes) {
            Ok(())
        } else {
            Err(bad())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sri_prefers_strongest_and_accepts_equivalent_choices() {
        let good = b64::STANDARD.encode(Sha384::digest(b"episode"));
        let weaker = b64::STANDARD.encode(Sha256::digest(b"episode"));
        let wrong = b64::STANDARD.encode(Sha384::digest(b"other"));
        let matches = |s: String| -> io::Result<()> {
            let mut v = Verification::new(Some(&("sri".into(), s)))?;
            v.update(b"epi");
            v.update(b"sode");
            v.finish()
        };
        assert!(matches(format!("sha256-{weaker} sha384-{wrong}")).is_err());
        matches(format!("sha384-{wrong} sha384-{good}")).unwrap();
        assert!(matches("unknown-invalid".into()).is_err());
    }
}
