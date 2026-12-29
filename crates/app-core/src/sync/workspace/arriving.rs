//! Large attachments on their way down (docs/workspace-format/sync-v2.md
//! §21): a page that brings a new one applies without its bytes, so the
//! words behind it don't wait. The object keeps its live state and no
//! file; each round downloads for a short turn, and the file appears whole
//! once every check passed. A restart starts the download again.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use sync_protocol::records::BlobRef;
use sync_protocol::types::{Digest, Id};

use super::WorkspaceSync;
use super::settle::{Bodies, Body};
use super::state::KeptBlob;
use crate::sync::blobs::{Download, SEGMENT};
use crate::sync::{SyncError, SyncService};

/// How long a blob the server refused waits before it's asked for again.
const REFUSED_AGAIN: Duration = Duration::from_secs(300);

#[derive(Default)]
pub(super) struct Arriving {
    /// The download under way.
    download: Option<Download>,
    /// What came down whole, until its object's file is written.
    bodies: Bodies,
    /// The blobs that failed, and when to ask for them again.
    refused: BTreeMap<Id, Instant>,
    /// Whether the last round left a download under way.
    left: bool,
}

impl Arriving {
    /// The files in `downloads/` that stay between rounds.
    pub(super) fn files(&self) -> impl Iterator<Item = &std::path::Path> {
        let bodies = self.bodies.values().filter_map(|body| match body {
            Body::File(path) => Some(path.as_path()),
            Body::Bytes(_) => None,
        });
        bodies.chain(self.download.iter().map(Download::file))
    }
}

/// A version that waits for its bytes.
struct Awaited {
    path: String,
    revision: Digest,
    blob: BlobRef,
}

impl WorkspaceSync {
    /// Whether the last round left an attachment on its way up or down, so
    /// the next one goes on with it at once.
    pub fn files_on_their_way(&self) -> bool {
        self.uploading() || self.arriving.left
    }

    /// Whether the page that brings the file `blob` of `rid` applies
    /// without it. Only a file new to this device may come later: nothing
    /// here depends on its bytes.
    pub(super) fn may_arrive_later(&self, rid: &Id, blob: &BlobRef) -> bool {
        self.upload_turn.is_some()
            && !self.matching
            && !self.state.bootstrap
            && self.state.restore.journal.is_none()
            && blob.ciphertext_length > SEGMENT
            && self
                .state
                .objects
                .get(rid)
                .is_none_or(|object| object.local.is_none() && object.base.is_none())
            && KeptBlob::wrap(blob, &self.blob_wrap).is_some()
    }

    /// The versions of `rid` whose bytes this device lacks, when it holds
    /// no file of it yet.
    fn awaited(&self, rid: &Id, contents: &Bodies) -> Vec<Awaited> {
        let Some(object) = self.state.objects.get(rid) else {
            return Vec::new();
        };
        if self.upload_turn.is_none() || object.local.is_some() || object.base.is_some() {
            return Vec::new();
        }
        self.live_states(rid)
            .iter()
            .filter_map(|key| object.states.get(key)?.content.as_ref())
            .filter(|content| {
                !content.delete
                    && content.kept.is_none()
                    && content.text.is_none()
                    && !contents.contains_key(&content.revision)
                    && !self.arriving.bodies.contains_key(&content.revision)
            })
            .filter_map(|content| {
                let blob = content.blob.as_ref()?.open(&self.blob_wrap)?;
                (blob.ciphertext_length > SEGMENT).then(|| Awaited {
                    path: content.path.clone(),
                    revision: content.revision,
                    blob,
                })
            })
            .collect()
    }

    /// Whether `rid`'s file waits for bytes that `contents` lacks.
    pub(super) fn awaits_bytes(&self, rid: &Id, contents: &Bodies) -> bool {
        !self.awaited(rid, contents).is_empty()
    }

    /// Where the files on their way go, with their revisions: one that's
    /// there already, as after a restart that lost the journal's note of
    /// it, isn't a new file.
    pub(super) fn arriving_paths(&self) -> BTreeMap<String, Digest> {
        self.arriving_objects()
            .iter()
            .flat_map(|rid| self.awaited(rid, &Bodies::new()))
            .map(|awaited| (awaited.path, awaited.revision))
            .collect()
    }

    fn arriving_objects(&self) -> Vec<Id> {
        if self.upload_turn.is_none() {
            return Vec::new();
        }
        self.state
            .objects
            .iter()
            .filter(|(_, object)| object.local.is_none() && object.base.is_none())
            .map(|(rid, _)| *rid)
            .filter(|rid| self.awaits_bytes(rid, &Bodies::new()))
            .collect()
    }

    /// Downloads for one turn, and writes each file whose bytes are all
    /// here. The first failure comes back once the others had their turn.
    pub(super) async fn receive_files(
        &mut self,
        service: &mut SyncService,
    ) -> Result<(), SyncError> {
        self.arriving.left = false;
        let Some(turn) = self.upload_turn else {
            return Ok(());
        };
        let until = Instant::now() + turn;
        let downloads = self.journal.downloads()?;
        let mut failed = None;
        let objects = self.arriving_objects();
        let mut remaining_files = 0usize;
        let mut remaining_bytes = 0u64;
        for rid in &objects {
            for awaited in self.awaited(rid, &Bodies::new()) {
                let blob = awaited.blob.blob;
                let refused = self.arriving.refused.get(&blob);
                if refused.is_some_and(|again| Instant::now() < *again) {
                    continue;
                }
                remaining_files += 1;
                remaining_bytes = remaining_bytes.saturating_add(
                    self.progress
                        .remaining_download_blob_bytes(blob, awaited.blob.ciphertext_length),
                );
            }
        }
        if remaining_files > 0 {
            self.progress
                .sync_arriving_downloads(remaining_files, remaining_bytes);
        }
        for rid in objects {
            for awaited in self.awaited(&rid, &Bodies::new()) {
                let blob = awaited.blob.blob;
                let refused = self.arriving.refused.get(&blob);
                if refused.is_some_and(|again| Instant::now() < *again) {
                    continue;
                }
                if self.arriving.left {
                    return failed.map_or(Ok(()), Err);
                }
                let mut download = match self.arriving.download.take() {
                    Some(download) if download.blob() == blob => download,
                    _ => {
                        self.clear_downloads();
                        Download::new(awaited.blob, &downloads)
                    }
                };
                let workspace = self.state.workspace;
                let interrupt = self.transfer_interrupt.clone();
                let progress = &mut self.progress;
                let result = service
                    .client()
                    .download_until_progress(
                        workspace,
                        &mut download,
                        Some(&awaited.revision),
                        Some(until),
                        interrupt.as_deref(),
                        |offset, chunk| progress.note_download_blob_chunk(blob, offset, chunk),
                    )
                    .await;
                match result {
                    Ok(Some(path)) => {
                        self.progress.note_download_file_done();
                        self.arriving
                            .bodies
                            .insert(awaited.revision, Body::File(path));
                        self.arriving.left = Instant::now() >= until || self.transfer_interrupted();
                    }
                    Ok(None) => {
                        self.arriving.download = Some(download);
                        self.arriving.left = true;
                    }
                    // What came down stays for the next try.
                    Err(error @ SyncError::Network(_)) => {
                        self.arriving.download = Some(download);
                        return Err(error);
                    }
                    Err(error) => {
                        self.arriving
                            .refused
                            .insert(blob, Instant::now() + REFUSED_AGAIN);
                        failed.get_or_insert(error);
                    }
                }
            }
            if self.awaits_bytes(&rid, &Bodies::new()) {
                continue;
            }
            let bodies = std::mem::take(&mut self.arriving.bodies);
            let settled = self.settle(rid, &bodies);
            self.save()?;
            self.clear_downloads();
            settled?;
        }
        self.arriving.left &= !self.arriving_objects().is_empty();
        failed.map_or(Ok(()), Err)
    }
}
