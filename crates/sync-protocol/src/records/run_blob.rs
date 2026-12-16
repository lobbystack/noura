//! Run blobs and browser state (§35): envelopes that carry a blob's fresh
//! key to each recipient card, the Orb's browser-state key, and the route
//! bodies.

use serde::{Deserialize, Serialize};

use super::Signed;
use crate::codec::{
    Bytes, Decode, DecodeError, Encode, ExactBytes, List, Nested, Reader, Text, Writer,
};
use crate::crypto::hash;
use crate::tag::Tag;
use crate::types::{Digest, Id};

/// The most recipients one run blob or browser-state blob may name.
pub const MAX_BLOB_RECIPIENTS: usize = 256;

crate::byte_enum! {
    /// What a blob key envelope belongs to.
    pub enum BlobEnvelopeKind {
        /// 1: a run blob named by its blob ID.
        RunBlob = 1,
        /// 2: an Orb's browser state named by its Orb key.
        BrowserState = 2,
    }
}

/// The signed body of a blob key envelope (§35). It wraps a fresh blob key
/// for one recipient card, with HPKE base mode and the suite of §3, and
/// signs the envelope with the wrapping device's card.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BlobEnvelope {
    /// The workspace.
    pub workspace: Id,
    /// Whether this is a run blob or browser state.
    pub kind: BlobEnvelopeKind,
    /// The blob ID for a run blob, or the Orb key for browser state.
    pub slot: Id,
    /// The recipient device.
    pub recipient: Id,
    /// `BLAKE3` of the recipient card's raw X-Wing public key.
    pub recipient_hpke_digest: Digest,
    /// The device that wrapped and signed the envelope.
    pub wrapping_device: Id,
    /// The HPKE encapsulated key, exactly 1,120 bytes.
    pub enc: ExactBytes<1120>,
    /// The sealed blob key and its tag, exactly 48 bytes.
    pub ciphertext: ExactBytes<48>,
}

impl BlobEnvelope {
    /// The HPKE `info`: the envelope prefix from the tag through
    /// `wrapping_device`.
    pub fn info(&self) -> Vec<u8> {
        let mut w = Writer::new();
        self.encode_prefix(&mut w);
        w.into_bytes()
    }

    fn encode_prefix(&self, w: &mut Writer) {
        w.tag(Tag::RunBlobEnvelope);
        w.put(&self.workspace);
        w.put(&self.kind);
        w.put(&self.slot);
        w.put(&self.recipient);
        w.put(&self.recipient_hpke_digest);
        w.put(&self.wrapping_device);
    }
}

impl Encode for BlobEnvelope {
    fn encode(&self, w: &mut Writer) {
        self.encode_prefix(w);
        w.put(&self.enc);
        w.put(&self.ciphertext);
    }
}

impl Decode for BlobEnvelope {
    const MIN_SIZE: usize =
        Tag::RunBlobEnvelope.encoded_len() + 16 * 4 + 1 + 32 + 4 + 1120 + 4 + 48;
    fn decode(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.tag(Tag::RunBlobEnvelope)?;
        Ok(Self {
            workspace: r.get()?,
            kind: r.get()?,
            slot: r.get()?,
            recipient: r.get()?,
            recipient_hpke_digest: r.get()?,
            wrapping_device: r.get()?,
            enc: r.get()?,
            ciphertext: r.get()?,
        })
    }
}

/// The Orb key of `orb_id` in `workspace`: the first 16 bytes of
/// `BLAKE3(tag(noura.run.orb.key) || workspace || str orb_id)`.
pub fn orb_key(workspace: &Id, orb_id: &str) -> Id {
    let mut w = Writer::new();
    w.tag(Tag::RunOrbKey);
    w.put(workspace);
    let orb: Text = Text(orb_id.to_owned());
    w.put(&orb);
    let digest = hash(&w.into_bytes());
    let mut id = [0u8; 16];
    id.copy_from_slice(&digest.0[..16]);
    Id(id)
}

/// The signed envelopes carried by a run blob's creation and returned by
/// its envelopes route (§35).
pub type BlobEnvelopes = List<Nested<Signed<BlobEnvelope>>, MAX_BLOB_RECIPIENTS>;

crate::wire_struct! {
    /// `POST .../leases/{lease}/blobs` and `GET .../blobs/{id}/envelopes`.
    pub struct BlobEnvelopesBody {
        /// One envelope per recipient card.
        pub envelopes: BlobEnvelopes,
    }
}

crate::wire_struct! {
    /// `GET .../leases/{lease}/blobs/{id}/envelopes`: a run blob's length,
    /// digest and envelopes.
    pub struct RunBlobInfoBody {
        /// The padded ciphertext length.
        pub length: u64,
        /// `ciphertext_digest` of the blob.
        pub digest: Digest,
        /// One envelope per recipient card.
        pub envelopes: BlobEnvelopes,
    }
}

crate::wire_struct! {
    /// `PUT` and `GET /v2/workspaces/{w}/orbs/{orb_key}/browser-state`.
    pub struct BrowserStateBody {
        /// The padded ciphertext length.
        pub length: u64,
        /// `ciphertext_digest` of the blob.
        pub digest: Digest,
        /// One envelope per recipient card.
        pub envelopes: BlobEnvelopes,
        /// The blob ciphertext of §21.
        pub data: Bytes<1_048_576>,
    }
}

/// Whether the body's `length`, `digest` and `data` agree.
pub fn browser_state_consistent(body: &BrowserStateBody) -> bool {
    body.length == body.data.0.len() as u64
        && crate::blob::is_valid_blob_ciphertext_len(body.length)
        && crate::blob::ciphertext_digest(&body.data.0) == body.digest
        && !body.envelopes.0.is_empty()
        && body.envelopes.0.len() <= MAX_BLOB_RECIPIENTS
}
