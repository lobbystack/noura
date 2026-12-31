//! Encrypted device names (§7): per-device display names sealed under a fresh
//! 32-byte key with XChaCha20-Poly1305 over a constant 256-byte Padmé bucket,
//! signed by the device's Ed25519 key, and wrapped for each active card of the
//! account with base-mode X-Wing HPKE.

use serde::{Deserialize, Serialize};

use super::{ENCAPSULATED_KEY_LEN, ENVELOPE_CIPHERTEXT_LEN};
use crate::codec::{
    Bytes, Decode, DecodeError, DecodeErrorKind, Encode, ExactBytes, Reader, Text, Writer,
};
use crate::crypto::{CryptoError, context, derive_key, keyed_hash, open, seal};
use crate::padding::{PaddingError, pad, unpad};
use crate::tag::Tag;
use crate::types::{Digest, Id, Nonce, SecretKey};

/// The most Unicode scalar values a sanitized device name keeps (§7, §27).
pub const MAX_DEVICE_NAME_CHARS: usize = 64;

/// The most UTF-8 bytes a sanitized device name keeps (§7, §27).
/// With the 33-byte payload tag, 2-byte `str` length prefix and 4-byte Padmé
/// framing, at most 231 bytes enter Padmé, so every valid device name pads to
/// the exact same 256-byte bucket (272-byte ciphertext).
pub const MAX_DEVICE_NAME_BYTES: usize = 192;

/// The most bytes a device name record's ciphertext may hold (§27).
pub const MAX_DEVICE_NAME_CIPHERTEXT: usize = 1_040;

/// The most envelopes one `PUT /v2/devices/{device}/name` or
/// `POST /v2/devices/names/envelopes` request carries (§27): up to 256 active
/// cards plus a pending card itself.
pub const MAX_DEVICE_NAME_ENVELOPES: usize = 257;

/// The most device name rows an account holds at once (§27): up to 256 active
/// cards plus 32 pending approval requests.
pub const MAX_ACCOUNT_DEVICE_NAMES: usize = 288;

/// Generic unconfigured hostnames rejected by [`sanitize_device_name`].
const GENERIC_HOSTNAMES: &[&str] = &[
    "localhost",
    "localhost.localdomain",
    "localhost6",
    "localhost6.localdomain6",
    "ip6-localhost",
    "(none)",
    "unknown",
];

fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

/// Sanitizes a raw computer or device name before sealing and after opening (§7).
///
/// 1. Strips Unicode bidi control and isolate characters.
/// 2. Replaces Unicode control characters with spaces.
/// 3. Collapses whitespace runs and trims both ends.
/// 4. Truncates to at most 64 Unicode scalar values and 192 UTF-8 bytes on a
///    valid char boundary, then trims trailing whitespace.
/// 5. Rejects generic unconfigured hostnames (ASCII case-insensitive).
/// 6. Returns `None` when empty.
pub fn sanitize_device_name(raw: &str) -> Option<String> {
    let mut cleaned = String::with_capacity(raw.len());
    for c in raw.chars() {
        if is_bidi_control(c) {
            continue;
        }
        if c.is_control() {
            cleaned.push(' ');
        } else {
            cleaned.push(c);
        }
    }
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut truncated = String::with_capacity(collapsed.len().min(MAX_DEVICE_NAME_BYTES));
    for (chars, c) in collapsed.chars().enumerate() {
        if chars >= MAX_DEVICE_NAME_CHARS || truncated.len() + c.len_utf8() > MAX_DEVICE_NAME_BYTES
        {
            break;
        }
        truncated.push(c);
    }
    let trimmed = truncated.trim_end();
    if trimmed.is_empty() {
        return None;
    }
    if GENERIC_HOSTNAMES
        .iter()
        .any(|generic| trimmed.eq_ignore_ascii_case(generic))
    {
        return None;
    }
    Some(trimmed.to_owned())
}

crate::wire_struct! {
    /// The padded plaintext of an encrypted device name record (§7).
    pub struct DeviceNamePayload: tag DeviceNamePayload {
        /// The sanitized UTF-8 display name, at most 192 UTF-8 bytes.
        pub name: Text<MAX_DEVICE_NAME_BYTES>,
    }
}

/// The signed body of an encrypted device name record (§7).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceName {
    /// The account.
    pub account: Id,
    /// The device whose name this record carries, and its signer.
    pub device: Id,
    /// 1 on first publish, then +1 on each update.
    pub revision: u64,
    /// `BLAKE3.keyed_hash(derive_key("noura.sync.v2 device name check", name_key),
    /// tag(noura.sync.device.name.check) || account || device || u64 revision)`.
    pub key_check: Digest,
    /// The random 24-byte nonce.
    pub nonce: Nonce,
    /// XChaCha20-Poly1305 ciphertext over Padmé-padded [`DeviceNamePayload`],
    /// plus its 16-byte tag.
    pub ciphertext: Bytes<MAX_DEVICE_NAME_CIPHERTEXT>,
}

/// Why a [`DeviceName`] record failed to open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DeviceNameError {
    /// The key doesn't match `key_check`.
    #[error("key doesn't match key_check")]
    KeyCheck,
    /// Authenticated decryption failed.
    #[error("{0}")]
    Decrypt(#[from] CryptoError),
    /// Malformed Padmé padding.
    #[error("{0}")]
    Padding(#[from] PaddingError),
    /// The decrypted payload doesn't decode.
    #[error("{0}")]
    Decode(#[from] DecodeError),
}

impl DeviceName {
    /// Computes `key_check` binding `name_key` to `(account, device, revision)`.
    pub fn key_check(name_key: &SecretKey, account: &Id, device: &Id, revision: u64) -> Digest {
        let key = derive_key(context::DEVICE_NAME_CHECK, name_key.expose());
        let mut w = Writer::new();
        w.tag(Tag::DeviceNameCheck);
        w.put(account);
        w.put(device);
        w.u64(revision);
        keyed_hash(&key, w.as_bytes())
    }

    /// Whether `name_key` matches this record's `key_check`.
    pub fn key_matches(&self, name_key: &SecretKey) -> bool {
        Self::key_check(name_key, &self.account, &self.device, self.revision) == self.key_check
    }

    /// The AEAD associated data: the body prefix from `tag` through `key_check`.
    pub fn aad(&self) -> Vec<u8> {
        let mut w = Writer::new();
        self.encode_prefix(&mut w);
        w.into_bytes()
    }

    fn encode_prefix(&self, w: &mut Writer) {
        w.tag(Tag::DeviceName);
        w.put(&self.account);
        w.put(&self.device);
        w.put(&self.revision);
        w.put(&self.key_check);
    }

    /// Computes `key_check`, Padmé-pads `payload`, and seals it under
    /// `derive_key("noura.sync.v2 device name key", name_key)` with `nonce`.
    pub fn seal_payload(
        &mut self,
        payload: &DeviceNamePayload,
        name_key: &SecretKey,
        nonce: Nonce,
    ) {
        self.key_check = Self::key_check(name_key, &self.account, &self.device, self.revision);
        let key = derive_key(context::DEVICE_NAME_KEY, name_key.expose());
        let padded = pad(&payload.to_bytes()).expect("a device name payload fits a u32 length");
        self.nonce = nonce;
        self.ciphertext = Bytes(seal(&key, &nonce, &self.aad(), &padded));
    }

    /// Checks `key_check`, decrypts and unpads `ciphertext`, and decodes the
    /// [`DeviceNamePayload`].
    pub fn open_payload(&self, name_key: &SecretKey) -> Result<DeviceNamePayload, DeviceNameError> {
        if !self.key_matches(name_key) {
            return Err(DeviceNameError::KeyCheck);
        }
        let key = derive_key(context::DEVICE_NAME_KEY, name_key.expose());
        let padded = open(&key, &self.nonce, &self.aad(), &self.ciphertext)?;
        Ok(DeviceNamePayload::from_bytes(unpad(&padded)?)?)
    }
}

impl Encode for DeviceName {
    fn encode(&self, w: &mut Writer) {
        self.encode_prefix(w);
        w.put(&self.nonce);
        w.put(&self.ciphertext);
    }
}

impl Decode for DeviceName {
    const MIN_SIZE: usize = Tag::DeviceName.encoded_len() + 16 + 16 + 8 + 32 + 24 + 4;
    fn decode(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.tag(Tag::DeviceName)?;
        let account = r.get()?;
        let device = r.get()?;
        let revision_offset = r.offset();
        let revision: u64 = r.get()?;
        if revision == 0 {
            return Err(r.error_at(DecodeErrorKind::OutOfRange, revision_offset));
        }
        Ok(Self {
            account,
            device,
            revision,
            key_check: r.get()?,
            nonce: r.get()?,
            ciphertext: r.get()?,
        })
    }
}

/// The signed body of a device name key envelope (§7). It wraps a
/// [`DeviceName`] record's 32-byte `name_key` for one recipient card using
/// base-mode X-Wing HPKE and signs the envelope with the wrapping device's card.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceNameEnvelope {
    /// The account.
    pub account: Id,
    /// The device whose [`DeviceName`] record this envelope opens.
    pub device: Id,
    /// Matches `DeviceName.revision`.
    pub revision: u64,
    /// The recipient card's device ID.
    pub recipient: Id,
    /// `BLAKE3` of the recipient card's raw 1,216-byte X-Wing public key.
    pub recipient_hpke_digest: Digest,
    /// The card that wrapped and signed this envelope.
    pub wrapping_device: Id,
    /// The HPKE encapsulated key, exactly 1,120 bytes.
    pub enc: ExactBytes<ENCAPSULATED_KEY_LEN>,
    /// The sealed 32-byte `name_key` and 16-byte tag, exactly 48 bytes.
    pub ciphertext: ExactBytes<ENVELOPE_CIPHERTEXT_LEN>,
}

impl DeviceNameEnvelope {
    /// The HPKE `info`: the envelope prefix from `tag` through `wrapping_device`.
    pub fn info(&self) -> Vec<u8> {
        let mut w = Writer::new();
        self.encode_prefix(&mut w);
        w.into_bytes()
    }

    fn encode_prefix(&self, w: &mut Writer) {
        w.tag(Tag::DeviceNameEnvelope);
        w.put(&self.account);
        w.put(&self.device);
        w.put(&self.revision);
        w.put(&self.recipient);
        w.put(&self.recipient_hpke_digest);
        w.put(&self.wrapping_device);
    }
}

impl Encode for DeviceNameEnvelope {
    fn encode(&self, w: &mut Writer) {
        self.encode_prefix(w);
        w.put(&self.enc);
        w.put(&self.ciphertext);
    }
}

impl Decode for DeviceNameEnvelope {
    const MIN_SIZE: usize = Tag::DeviceNameEnvelope.encoded_len()
        + 16
        + 16
        + 8
        + 16
        + 32
        + 16
        + 4
        + ENCAPSULATED_KEY_LEN
        + 4
        + ENVELOPE_CIPHERTEXT_LEN;
    fn decode(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.tag(Tag::DeviceNameEnvelope)?;
        let account = r.get()?;
        let device = r.get()?;
        let revision_offset = r.offset();
        let revision: u64 = r.get()?;
        if revision == 0 {
            return Err(r.error_at(DecodeErrorKind::OutOfRange, revision_offset));
        }
        Ok(Self {
            account,
            device,
            revision,
            recipient: r.get()?,
            recipient_hpke_digest: r.get()?,
            wrapping_device: r.get()?,
            enc: r.get()?,
            ciphertext: r.get()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::SigningKey;
    use crate::records::Signed;

    #[test]
    fn sanitize_strips_bidi_and_controls_and_collapses_whitespace() {
        let raw = "  \u{202E}Rapha\u{00EB}l\u{200F}'s\t\nMacBook\u{0000}Pro \u{2066}16\u{2069}  ";
        assert_eq!(
            sanitize_device_name(raw).as_deref(),
            Some("Rapha\u{00EB}l's MacBook Pro 16")
        );
    }

    #[test]
    fn sanitize_enforces_char_and_byte_caps_on_char_boundaries() {
        let long_ascii = "a".repeat(80);
        let sanitized = sanitize_device_name(&long_ascii).expect("non-empty");
        assert_eq!(sanitized.chars().count(), MAX_DEVICE_NAME_CHARS);
        assert_eq!(sanitized.len(), MAX_DEVICE_NAME_CHARS);

        // 50 four-byte emoji = 200 UTF-8 bytes (> 192), must cap at 48 emoji = 192 bytes.
        let emojis = "\u{1F4BB}".repeat(50);
        let sanitized = sanitize_device_name(&emojis).expect("non-empty");
        assert_eq!(sanitized.len(), MAX_DEVICE_NAME_BYTES);
        assert_eq!(sanitized.chars().count(), 48);

        // Trailing space after truncation is trimmed.
        let with_space = format!("{} x", "a".repeat(63));
        assert_eq!(
            sanitize_device_name(&with_space).as_deref(),
            Some("a".repeat(63).as_str())
        );
    }

    #[test]
    fn sanitize_rejects_generic_hostnames_and_empty() {
        for bad in [
            "",
            "   \t\n\u{200E} ",
            "localhost",
            "LOCALHOST",
            "localhost.localdomain",
            "localhost6",
            "localhost6.localdomain6",
            "ip6-localhost",
            "(none)",
            "(NONE)",
            "unknown",
            "Unknown",
        ] {
            assert_eq!(sanitize_device_name(bad), None, "should reject {bad:?}");
        }
    }

    #[test]
    fn seal_produces_constant_272_byte_ciphertext_and_binds_aad() {
        let account = Id([0x11; 16]);
        let device = Id([0x22; 16]);
        let key = SecretKey([0x33; 32]);
        let nonce = Nonce([0x44; 24]);
        let signing = SigningKey::from_seed(&SecretKey([0x55; 32]));

        let short_name = sanitize_device_name("A").unwrap();
        let max_name = sanitize_device_name(&"\u{1F4BB}".repeat(48)).unwrap();
        assert_eq!(max_name.len(), MAX_DEVICE_NAME_BYTES);

        for name in [short_name, max_name] {
            let mut record = DeviceName {
                account,
                device,
                revision: 1,
                key_check: Digest::ZERO,
                nonce: Nonce::ZERO,
                ciphertext: Bytes::default(),
            };
            let payload = DeviceNamePayload {
                name: Text::new(name.clone()).unwrap(),
            };
            record.seal_payload(&payload, &key, nonce);
            assert_eq!(record.ciphertext.len(), 272);

            let signed = Signed::sign(record.clone(), &signing);
            let encoded = signed.to_bytes();
            let decoded = Signed::<DeviceName>::from_bytes(&encoded).unwrap();
            assert_eq!(decoded, signed);
            assert!(decoded.verify(&signing.public()).is_ok());

            let opened = decoded.body.open_payload(&key).unwrap();
            assert_eq!(opened.name.as_str(), name);

            // Wrong key fails key_check.
            let wrong_key = SecretKey([0x99; 32]);
            assert_eq!(
                decoded.body.open_payload(&wrong_key),
                Err(DeviceNameError::KeyCheck)
            );

            // Swapped device, account, or revision fails key_check (and AAD even if key_check updated).
            let mut swapped_device = decoded.body.clone();
            swapped_device.device = Id([0x77; 16]);
            assert_eq!(
                swapped_device.open_payload(&key),
                Err(DeviceNameError::KeyCheck)
            );
            swapped_device.key_check = DeviceName::key_check(
                &key,
                &swapped_device.account,
                &swapped_device.device,
                swapped_device.revision,
            );
            assert_eq!(
                swapped_device.open_payload(&key),
                Err(DeviceNameError::Decrypt(CryptoError::Decrypt))
            );

            let mut swapped_account = decoded.body.clone();
            swapped_account.account = Id([0x88; 16]);
            swapped_account.key_check = DeviceName::key_check(
                &key,
                &swapped_account.account,
                &swapped_account.device,
                swapped_account.revision,
            );
            assert_eq!(
                swapped_account.open_payload(&key),
                Err(DeviceNameError::Decrypt(CryptoError::Decrypt))
            );

            let mut swapped_rev = decoded.body.clone();
            swapped_rev.revision = 2;
            swapped_rev.key_check = DeviceName::key_check(
                &key,
                &swapped_rev.account,
                &swapped_rev.device,
                swapped_rev.revision,
            );
            assert_eq!(
                swapped_rev.open_payload(&key),
                Err(DeviceNameError::Decrypt(CryptoError::Decrypt))
            );
        }
    }

    #[test]
    fn decode_rejects_zero_revision() {
        let record = DeviceName {
            account: Id([0x11; 16]),
            device: Id([0x22; 16]),
            revision: 0,
            key_check: Digest::ZERO,
            nonce: Nonce::ZERO,
            ciphertext: Bytes(vec![0; 272]),
        };
        let bytes = record.to_bytes();
        let err = DeviceName::from_bytes(&bytes).unwrap_err();
        assert_eq!(err.kind, DecodeErrorKind::OutOfRange);

        let envelope = DeviceNameEnvelope {
            account: Id([0x11; 16]),
            device: Id([0x22; 16]),
            revision: 0,
            recipient: Id([0x33; 16]),
            recipient_hpke_digest: Digest([0x44; 32]),
            wrapping_device: Id([0x22; 16]),
            enc: ExactBytes::new(vec![0; ENCAPSULATED_KEY_LEN]).unwrap(),
            ciphertext: ExactBytes::new(vec![0; ENVELOPE_CIPHERTEXT_LEN]).unwrap(),
        };
        let bytes = envelope.to_bytes();
        let err = DeviceNameEnvelope::from_bytes(&bytes).unwrap_err();
        assert_eq!(err.kind, DecodeErrorKind::OutOfRange);
    }
}
