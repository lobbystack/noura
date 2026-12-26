//! The plugin files a build of Noura names: for each plugin Noura makes
//! and doesn't carry inside the app, the size and SHA-256 of its release
//! archive. The list is fixed when Noura is built, so it comes with the
//! signed app, and Noura takes no archive that differs from it, wherever
//! the bytes came from.

use sha2::{Digest, Sha256};

use crate::{ARCHIVE_SUFFIX, InstallError, InstallErrorCode, MAX_ARCHIVE_BYTES, valid_plugin_id};

/// The one archive of a plugin that this build of Noura takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedArchive {
    pub id: String,
    pub size: u64,
    /// In lowercase hexadecimal.
    pub sha256: String,
}

impl PinnedArchive {
    /// The archive `bytes` of the plugin `id`.
    pub fn of(id: &str, bytes: &[u8]) -> Self {
        Self {
            id: id.to_owned(),
            size: bytes.len() as u64,
            sha256: sha256(bytes),
        }
    }

    /// Read a list as `scripts/build-shipped-plugins.sh` writes it: one
    /// `<id> <size> <sha256>` per line, or between commas. The error says
    /// what's wrong with it.
    pub fn parse_list(text: &str) -> Result<Vec<Self>, String> {
        let mut found: Vec<Self> = Vec::new();
        for entry in text.split(['\n', ',']).map(str::trim) {
            if entry.is_empty() {
                continue;
            }
            let parts: Vec<&str> = entry.split_whitespace().collect();
            let [id, size, sha256] = parts.as_slice() else {
                return Err(format!("`{entry}` isn't `<id> <size> <sha256>`"));
            };
            let size = size
                .parse()
                .ok()
                .filter(|size| (1..=MAX_ARCHIVE_BYTES as u64).contains(size))
                .ok_or_else(|| format!("{id}'s size {size} is out of range"))?;
            let hash_valid = sha256.len() == 64
                && sha256
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
            if !valid_plugin_id(id) || !hash_valid || found.iter().any(|known| known.id == *id) {
                return Err(format!(
                    "`{entry}` names no plugin archive, or one named before"
                ));
            }
            found.push(Self {
                id: (*id).to_owned(),
                size,
                sha256: (*sha256).to_owned(),
            });
        }
        Ok(found)
    }

    /// The archive's name among a release's files, the same in every
    /// release.
    pub fn file_name(id: &str) -> String {
        format!("{id}{ARCHIVE_SUFFIX}")
    }

    /// Refuse `bytes` unless they are this archive's.
    pub fn check(&self, bytes: &[u8]) -> Result<(), InstallError> {
        if bytes.len() as u64 == self.size && sha256(bytes) == self.sha256 {
            return Ok(());
        }
        Err(InstallError::new(
            InstallErrorCode::DownloadCorrupt,
            "The file isn't the one this version of Noura expects.",
        ))
    }
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_reads_from_lines_or_commas() {
        let chat = PinnedArchive::of("chat", b"chat");
        let orbs = PinnedArchive::of("orbs", b"orbs!");
        let line = |file: &PinnedArchive| format!("{} {} {}", file.id, file.size, file.sha256);
        let expected = Ok(vec![chat.clone(), orbs.clone()]);
        let lines = format!("{}\n{}\n", line(&chat), line(&orbs));
        assert_eq!(PinnedArchive::parse_list(&lines), expected);
        assert_eq!(
            PinnedArchive::parse_list(&lines.replace('\n', ",")),
            expected
        );
        assert_eq!(PinnedArchive::parse_list(""), Ok(Vec::new()));
    }

    #[test]
    fn a_list_with_anything_odd_is_refused() {
        let hash = "a".repeat(64);
        for bad in [
            "chat".to_owned(),
            format!("chat 0 {hash}"),
            format!("chat {} {hash}", MAX_ARCHIVE_BYTES + 1),
            format!("chat 5 {}", &hash[1..]),
            format!("chat 5 {}", hash.to_uppercase()),
            format!("../chat 5 {hash}"),
            format!("chat 5 {hash},chat 5 {hash}"),
        ] {
            assert!(PinnedArchive::parse_list(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_the_same_bytes_pass() {
        let file = PinnedArchive::of("chat", b"chat");
        assert!(file.check(b"chat").is_ok());
        for other in [b"chaT".as_slice(), b"cha", b"chats", b""] {
            let error = file.check(other).unwrap_err();
            assert_eq!(error.code, InstallErrorCode::DownloadCorrupt);
        }
    }
}
