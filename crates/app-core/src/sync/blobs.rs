//! Blob transfers (sync-v2.md §21) on [`SyncClient`]: a tus upload in
//! 1 MiB segments that resumes from the server's offset after a dropped
//! connection, and a download in ranges of at most 1 MiB whose segment
//! hashes the client checks against `ciphertext_digest` before it decrypts.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sync_protocol::blob::{SEGMENT_LEN, decrypt_blob_to, digest_of_segment_hashes};
use sync_protocol::codec::{Encode, List, Nested};
use sync_protocol::records::{
    BlobEnvelope, BlobEnvelopesBody, BlobRef, BrowserStateBody, RunBlobInfoBody, Signed,
};
use sync_protocol::types::{Digest, Id};

use super::{SyncClient, SyncError, network};

/// How many times a transfer starts again after a dropped connection.
const RETRIES: u32 = 5;

pub(super) const SEGMENT: u64 = SEGMENT_LEN as u64;

/// The piece a slow connection downloads at a time, so a turn ends soon.
const SMALL_PIECE: u64 = SEGMENT / 4;
/// A piece that took longer makes the next ones small.
const SLOW_PIECE: Duration = Duration::from_millis(500);

/// A blob on its way down, which goes on where it stopped.
pub(super) struct Download {
    blob_ref: BlobRef,
    ciphertext: PathBuf,
    plaintext: PathBuf,
    received: u64,
    /// The hashes of the segments that are here whole, and the hash of the
    /// one under way.
    hashes: Vec<Digest>,
    segment: blake3::Hasher,
    slow: bool,
}

impl Download {
    /// `blob_ref`'s download into `dir`, not started yet.
    pub(super) fn new(blob_ref: BlobRef, dir: &Path) -> Self {
        let name = sync_protocol::types::to_hex(&blob_ref.blob.0);
        Self {
            blob_ref,
            ciphertext: dir.join(format!("{name}.cipher")),
            plaintext: dir.join(format!("{name}.plain")),
            received: 0,
            hashes: Vec::new(),
            segment: blake3::Hasher::new(),
            slow: false,
        }
    }

    pub(super) fn blob(&self) -> Id {
        self.blob_ref.blob
    }

    /// The file that holds what came down so far.
    pub(super) fn file(&self) -> &Path {
        &self.ciphertext
    }
}

fn disk(error: std::io::Error) -> SyncError {
    super::local_failure("Noura can't keep a file it downloaded.", error)
}

/// Checks a blob that's all here and decrypts it.
fn finish(download: &Download, revision: Option<&Digest>) -> Result<(), SyncError> {
    if digest_of_segment_hashes(&download.hashes) != download.blob_ref.ciphertext_digest {
        return Err(corrupt("doesn't match its digest"));
    }
    let file = std::fs::File::open(&download.ciphertext).map_err(disk)?;
    let mut out = std::io::BufWriter::with_capacity(
        1 << 16,
        std::fs::File::create(&download.plaintext).map_err(disk)?,
    );
    let file_hash = decrypt_blob_to(
        std::io::BufReader::with_capacity(1 << 16, file),
        &download.blob_ref,
        &mut out,
    )
    .map_err(|e| corrupt(&e.to_string()))?;
    if revision.is_some_and(|revision| file_hash != *revision) {
        return Err(corrupt(
            &sync_protocol::blob::BlobError::Revision.to_string(),
        ));
    }
    out.flush().map_err(disk)
}

fn corrupt(what: &str) -> SyncError {
    super::local_failure("A file the server sent didn't check out.", what)
}

fn parse_upload_offset(response: &reqwest::Response) -> Option<u64> {
    response
        .headers()
        .get("Upload-Offset")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| sync_protocol::types::from_decimal(v).ok())
}

/// The `Retry-After` of a response, when it's short enough to sit out.
fn retry_after(response: &reqwest::Response) -> Option<std::time::Duration> {
    response
        .headers()
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .parse()
        .ok()
        .filter(|seconds| *seconds <= super::LONGEST_RATE_WAIT)
        .map(std::time::Duration::from_secs)
}

impl SyncClient {
    fn blob_path(workspace: &Id, blob: &Id) -> String {
        format!(
            "/v2/workspaces/{}/blobs/{}",
            workspace.to_base64url(),
            blob.to_base64url()
        )
    }

    /// Sends a tus request and returns its response, or the §26 refusal,
    /// after it waits out a rate limit as [`SyncClient::send`] does.
    async fn tus(
        &mut self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, SyncError> {
        let request = request
            .bearer_auth(&self.token)
            .header("Tus-Resumable", "1.0.0");
        let mut retries = 0;
        loop {
            let attempt = request
                .try_clone()
                .ok_or_else(|| SyncError::Invalid("a tus request has a stream body".into()))?;
            let sent = attempt
                .try_clone()
                .and_then(|request| request.build().ok())
                .and_then(|request| request.body()?.as_bytes().map(<[u8]>::len))
                .unwrap_or(0);
            let mut response = self.answer(attempt, sent, 0).await?;
            if response.status().is_success() {
                return Ok(response);
            }
            // A `HEAD` has no body, so the wait comes from the header.
            if retries < super::RATE_RETRIES
                && response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
                && let Some(wait) = retry_after(&response)
            {
                retries += 1;
                tokio::time::sleep(wait).await;
                continue;
            }
            let status = response.status().as_u16();
            let bytes = self.body(&mut response).await?;
            // A `HEAD` has no body here either.
            if bytes.is_empty() && status == reqwest::StatusCode::NOT_FOUND.as_u16() {
                return Err(SyncError::Refused {
                    code: "not_found".into(),
                    status,
                    detail: None,
                });
            }
            let error =
                <sync_protocol::messages::ErrorBody as sync_protocol::codec::Decode>::from_bytes(
                    &bytes,
                )
                .map_err(network)?;
            return Err(SyncError::Refused {
                code: error.code.0,
                status,
                detail: error.detail.map(|d| d.0),
            });
        }
    }

    /// The server's `Upload-Offset` for the upload of `blob`.
    pub(crate) async fn blob_offset(
        &mut self,
        workspace: &Id,
        blob: &Id,
    ) -> Result<u64, SyncError> {
        let url = format!("{}{}", self.base, Self::blob_path(workspace, blob));
        let response = Box::pin(self.tus(self.http.head(url))).await?;
        parse_upload_offset(&response)
            .ok_or_else(|| SyncError::Network("HEAD returned no Upload-Offset".into()))
    }

    /// Creates or reopens the tus upload of `blob_ref` and returns the
    /// server's current `Upload-Offset`.
    async fn create_blob_upload(
        &mut self,
        workspace: Id,
        domain: Id,
        blob_ref: &super::workspace::state::BlobMeta,
    ) -> Result<u64, SyncError> {
        let metadata = format!(
            "blob {},digest {},domain {}",
            STANDARD.encode(blob_ref.blob.0),
            STANDARD.encode(blob_ref.ciphertext_digest.0),
            STANDARD.encode(domain.0)
        );
        let url = format!(
            "{}/v2/workspaces/{}/blobs",
            self.base,
            workspace.to_base64url()
        );
        let request = self
            .http
            .post(url)
            .header("Upload-Length", blob_ref.ciphertext_length)
            .header("Upload-Metadata", metadata);
        let response = Box::pin(self.tus(request)).await?;
        match parse_upload_offset(&response) {
            Some(offset) => Ok(offset),
            None => self.blob_offset(&workspace, &blob_ref.blob).await,
        }
    }

    /// Uploads the ciphertext in `file` as the blob `blob_ref` names, for
    /// `domain`. A retried creation gets the original upload, so a device
    /// that crashed midway resumes from the server's offset; a dropped
    /// connection resumes the same way, up to five times.
    pub async fn upload_blob(
        &mut self,
        workspace: Id,
        domain: Id,
        blob_ref: &super::workspace::state::BlobMeta,
        file: &Path,
    ) -> Result<(), SyncError> {
        self.upload_blob_until(workspace, domain, blob_ref, file, None)
            .await
            .map(|_| ())
    }

    /// [`Self::upload_blob`], which stops between two segments once `until`
    /// passed, after at least one. The next call resumes from the server's
    /// offset. Returns whether the upload completed.
    pub async fn upload_blob_until(
        &mut self,
        workspace: Id,
        domain: Id,
        blob_ref: &super::workspace::state::BlobMeta,
        file: &Path,
        until: Option<std::time::Instant>,
    ) -> Result<bool, SyncError> {
        self.upload_blob_progress(
            workspace,
            domain,
            blob_ref,
            file,
            None,
            until,
            None,
            |_, _| {},
        )
        .await
        .map(|(complete, _)| complete)
    }

    /// [`Self::upload_blob_until`], using `Upload-Offset` from `POST` and
    /// `PATCH` responses directly (falling back to `HEAD` only on conflict,
    /// retry, or a missing header), skipping `POST` when `known_offset`
    /// resumes an in-session upload (falling back to `POST` on `not_found`),
    /// stopping between segments when `interrupt` is raised, and reporting
    /// `(offset, 0)` on initial/resumed offsets and `(new_offset, sent)`
    /// after each uploaded segment. Returns `(complete, latest_offset)`.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn upload_blob_progress(
        &mut self,
        workspace: Id,
        domain: Id,
        blob_ref: &super::workspace::state::BlobMeta,
        file: &Path,
        known_offset: Option<u64>,
        until: Option<std::time::Instant>,
        interrupt: Option<&AtomicBool>,
        mut on_progress: impl FnMut(u64, u64),
    ) -> Result<(bool, u64), SyncError> {
        let (mut offset, mut created) = match known_offset {
            Some(offset) => (offset, false),
            None => (
                self.create_blob_upload(workspace, domain, blob_ref).await?,
                true,
            ),
        };
        on_progress(offset, 0);
        let mut source = std::fs::File::open(file)
            .map_err(|e| super::local_failure("Noura can't read a file it was uploading.", e))?;
        let mut failures = 0;
        let mut sent = false;
        let mut need_head = false;
        loop {
            if need_head {
                offset = self.blob_offset(&workspace, &blob_ref.blob).await?;
                on_progress(offset, 0);
                need_head = false;
            }
            if offset >= blob_ref.ciphertext_length {
                return Ok((true, offset));
            }
            if sent
                && (until.is_some_and(|until| std::time::Instant::now() >= until)
                    || interrupt.is_some_and(|flag| flag.load(Ordering::Relaxed)))
            {
                return Ok((false, offset));
            }
            let len = SEGMENT.min(blob_ref.ciphertext_length - offset);
            let mut segment = vec![0; len as usize];
            source
                .seek(SeekFrom::Start(offset))
                .and_then(|_| source.read_exact(&mut segment))
                .map_err(|e| {
                    super::local_failure("Noura can't read a file it was uploading.", e)
                })?;
            let url = format!(
                "{}{}",
                self.base,
                Self::blob_path(&workspace, &blob_ref.blob)
            );
            let request = self
                .http
                .patch(url)
                .header("Upload-Offset", offset)
                .header("Content-Type", "application/offset+octet-stream")
                .body(segment);
            match Box::pin(self.tus(request)).await {
                Ok(response) => {
                    sent = true;
                    created = true;
                    offset = match parse_upload_offset(&response) {
                        Some(next) => next,
                        None => self.blob_offset(&workspace, &blob_ref.blob).await?,
                    };
                    on_progress(offset, len);
                }
                // An in-session resumed upload expired or disappeared; recreate it.
                Err(SyncError::Refused { code, .. }) if code == "not_found" && !created => {
                    offset = self.create_blob_upload(workspace, domain, blob_ref).await?;
                    created = true;
                    on_progress(offset, 0);
                }
                // Another attempt moved the offset; read it again.
                Err(SyncError::Refused { code, .. }) if code == "blob_offset_conflict" => {
                    need_head = true;
                }
                Err(SyncError::Network(message)) => {
                    failures += 1;
                    if failures > RETRIES {
                        return Err(SyncError::Network(message));
                    }
                    need_head = true;
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// Downloads the blob `blob_ref` names in ranges of at most 1 MiB into
    /// a temporary file in `dir`, hashing each segment as it arrives, and
    /// checks the hashes against `ciphertext_digest` before it decrypts.
    /// It then decrypts one chunk at a time into a second temporary file,
    /// and returns that file's path once `plaintext_length` equals the
    /// file's length and, when given, its hash equals `revision`. Memory
    /// stays at about one segment whatever the blob's size. On any failure
    /// both files are removed.
    pub async fn download_blob(
        &mut self,
        workspace: Id,
        blob_ref: &BlobRef,
        revision: Option<&Digest>,
        dir: &Path,
    ) -> Result<PathBuf, SyncError> {
        self.download_blob_progress(workspace, blob_ref, revision, dir, |_, _| {})
            .await
    }

    /// [`Self::download_blob`], reporting `(new_offset, chunk_len)` as
    /// bytes arrive.
    pub(super) async fn download_blob_progress(
        &mut self,
        workspace: Id,
        blob_ref: &BlobRef,
        revision: Option<&Digest>,
        dir: &Path,
        on_received: impl FnMut(u64, u64),
    ) -> Result<PathBuf, SyncError> {
        let mut download = Download::new(blob_ref.clone(), dir);
        let result = self
            .download_until_progress(workspace, &mut download, revision, None, None, on_received)
            .await;
        if result.is_err() {
            let _ = std::fs::remove_file(&download.ciphertext);
        }
        result?.ok_or_else(|| corrupt("stopped before its end"))
    }

    /// Goes on with `download`, and stops between two pieces once `until`
    /// passed or `interrupt` is raised, after at least one. Returns the
    /// decrypted file once every check of [`Self::download_blob`] passed.
    /// A dropped connection leaves what came down for the next call; any
    /// other failure removes it.
    pub(super) async fn download_until_progress(
        &mut self,
        workspace: Id,
        download: &mut Download,
        revision: Option<&Digest>,
        until: Option<Instant>,
        interrupt: Option<&AtomicBool>,
        on_received: impl FnMut(u64, u64),
    ) -> Result<Option<PathBuf>, SyncError> {
        let result = match self
            .download_pieces(workspace, download, until, interrupt, on_received)
            .await
        {
            Ok(true) => finish(download, revision),
            Ok(false) => return Ok(None),
            Err(error) => Err(error),
        };
        if !matches!(result, Err(SyncError::Network(_))) {
            let _ = std::fs::remove_file(&download.ciphertext);
        }
        if result.is_err() {
            let _ = std::fs::remove_file(&download.plaintext);
        }
        result.map(|()| Some(download.plaintext.clone()))
    }

    /// Downloads pieces of `download` until it's all here, `until` passed,
    /// or `interrupt` is raised. Returns whether it's all here.
    async fn download_pieces(
        &mut self,
        workspace: Id,
        download: &mut Download,
        until: Option<Instant>,
        interrupt: Option<&AtomicBool>,
        mut on_received: impl FnMut(u64, u64),
    ) -> Result<bool, SyncError> {
        if let Some(parent) = download.ciphertext.parent() {
            std::fs::create_dir_all(parent).map_err(disk)?;
        }
        let length = download.blob_ref.ciphertext_length;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&download.ciphertext)
            .map_err(disk)?;
        // Something else may have cleared the folder.
        if file.metadata().map_err(disk)?.len() < download.received {
            download.received = 0;
            download.hashes.clear();
            download.segment.reset();
        }
        let url = format!(
            "{}{}",
            self.base,
            Self::blob_path(&workspace, &download.blob_ref.blob)
        );
        let mut failures = 0;
        let mut sent = false;
        while download.received < length {
            if sent
                && (until.is_some_and(|until| Instant::now() >= until)
                    || interrupt.is_some_and(|flag| flag.load(Ordering::Relaxed)))
            {
                return Ok(false);
            }
            sent = true;
            let start = download.received;
            let piece = if until.is_some() && download.slow {
                SMALL_PIECE
            } else {
                SEGMENT
            };
            // A piece never crosses into the next segment, whose hash is
            // its own.
            let end = (start + piece)
                .min((start / SEGMENT + 1) * SEGMENT)
                .min(length)
                - 1;
            let want = end + 1 - start;
            file.set_len(start).map_err(disk)?;
            file.seek(SeekFrom::Start(start)).map_err(disk)?;
            let asked = Instant::now();
            let request = self
                .http
                .get(&url)
                .header("Range", format!("bytes={start}-{end}"));
            let mut hasher = download.segment.clone();
            // The piece streams to disk as it arrives and is hashed on the
            // way, so it never sits whole in memory.
            let streamed = async {
                let mut response = self.tus(request).await?;
                let mut got = 0u64;
                while let Some(chunk) = super::next_piece(&mut response).await? {
                    let chunk_len = chunk.len() as u64;
                    got += chunk_len;
                    if got > want {
                        return Err(corrupt("came back in the wrong length"));
                    }
                    hasher.update(&chunk);
                    file.write_all(&chunk).map_err(disk)?;
                    on_received(start + got, chunk_len);
                }
                if got == want {
                    Ok(())
                } else {
                    Err(corrupt("came back in the wrong length"))
                }
            }
            .await;
            match streamed {
                Ok(()) => {
                    download.received += want;
                    download.segment = hasher;
                    download.slow = asked.elapsed() > SLOW_PIECE;
                    if download.received.is_multiple_of(SEGMENT) || download.received == length {
                        let hash = download.segment.finalize();
                        download.hashes.push(Digest(*hash.as_bytes()));
                        download.segment.reset();
                    }
                }
                // The piece starts again where it began.
                Err(SyncError::Network(message)) => {
                    failures += 1;
                    if failures > RETRIES {
                        return Err(SyncError::Network(message));
                    }
                }
                Err(error) => return Err(error),
            }
        }
        Ok(true)
    }

    fn run_blob_path(workspace: &Id, lease: &Id, blob: &Id) -> String {
        format!(
            "/v2/workspaces/{}/leases/{}/blobs/{}",
            workspace.to_base64url(),
            lease.to_base64url(),
            blob.to_base64url()
        )
    }

    /// The server's `Upload-Offset` for a run blob's upload.
    pub(crate) async fn run_blob_offset(
        &mut self,
        workspace: &Id,
        lease: &Id,
        blob: &Id,
    ) -> Result<u64, SyncError> {
        let url = format!(
            "{}{}",
            self.base,
            Self::run_blob_path(workspace, lease, blob)
        );
        let response = Box::pin(self.tus(self.http.head(url))).await?;
        parse_upload_offset(&response)
            .ok_or_else(|| SyncError::Network("HEAD returned no Upload-Offset".into()))
    }

    /// Uploads the ciphertext in `file` as a run blob of `lease`, with the
    /// signed envelopes that carry its key to the recipients.
    pub async fn upload_run_blob(
        &mut self,
        workspace: Id,
        lease: Id,
        blob_ref: &BlobRef,
        envelopes: &[Signed<BlobEnvelope>],
        ciphertext: &[u8],
    ) -> Result<(), SyncError> {
        let metadata = format!(
            "blob {},digest {}",
            STANDARD.encode(blob_ref.blob.0),
            STANDARD.encode(blob_ref.ciphertext_digest.0)
        );
        let url = format!(
            "{}/v2/workspaces/{}/leases/{}/blobs",
            self.base,
            workspace.to_base64url(),
            lease.to_base64url()
        );
        let body = BlobEnvelopesBody {
            envelopes: List(envelopes.iter().cloned().map(Nested).collect()),
        }
        .to_bytes();
        let request = self
            .http
            .post(url)
            .header("Upload-Length", blob_ref.ciphertext_length)
            .header("Upload-Metadata", metadata)
            .header("Content-Type", "application/octet-stream")
            .body(body);
        let response = Box::pin(self.tus(request)).await?;
        if ciphertext.len() as u64 != blob_ref.ciphertext_length {
            return Err(corrupt("ciphertext length differs from its reference"));
        }
        let mut offset = match parse_upload_offset(&response) {
            Some(offset) => offset,
            None => {
                self.run_blob_offset(&workspace, &lease, &blob_ref.blob)
                    .await?
            }
        };
        let mut failures = 0;
        let mut need_head = false;
        loop {
            if need_head {
                offset = self
                    .run_blob_offset(&workspace, &lease, &blob_ref.blob)
                    .await?;
                need_head = false;
            }
            if offset >= blob_ref.ciphertext_length {
                return Ok(());
            }
            let len = SEGMENT.min(blob_ref.ciphertext_length - offset);
            let start = usize::try_from(offset).map_err(|_| corrupt("offset too large"))?;
            let end = usize::try_from(offset + len).map_err(|_| corrupt("offset too large"))?;
            let segment = ciphertext[start..end].to_vec();
            let url = format!(
                "{}{}",
                self.base,
                Self::run_blob_path(&workspace, &lease, &blob_ref.blob)
            );
            let request = self
                .http
                .patch(url)
                .header("Upload-Offset", offset)
                .header("Content-Type", "application/offset+octet-stream")
                .body(segment);
            match Box::pin(self.tus(request)).await {
                Ok(response) => {
                    offset = match parse_upload_offset(&response) {
                        Some(next) => next,
                        None => {
                            self.run_blob_offset(&workspace, &lease, &blob_ref.blob)
                                .await?
                        }
                    };
                }
                Err(SyncError::Refused { code, .. }) if code == "blob_offset_conflict" => {
                    need_head = true;
                }
                Err(SyncError::Network(message)) => {
                    failures += 1;
                    if failures > RETRIES {
                        return Err(SyncError::Network(message));
                    }
                    need_head = true;
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// Reads the envelopes stored with a run blob.
    pub async fn run_blob_envelopes(
        &mut self,
        workspace: Id,
        lease: Id,
        blob: Id,
    ) -> Result<RunBlobInfoBody, SyncError> {
        let path = format!(
            "{}/envelopes",
            Self::run_blob_path(&workspace, &lease, &blob)
        );
        self.call(reqwest::Method::GET, &path, None).await
    }

    /// Downloads a run blob's ciphertext into `dir`, checking every segment
    /// hash against `ciphertext_digest` and returning the ciphertext file's
    /// path.
    pub async fn download_run_blob_ciphertext(
        &mut self,
        workspace: Id,
        lease: Id,
        blob: Id,
        ciphertext_length: u64,
        ciphertext_digest: &Digest,
        dir: &Path,
    ) -> Result<PathBuf, SyncError> {
        let name = sync_protocol::types::to_hex(&blob.0);
        let ciphertext = dir.join(format!("{name}.run.raw"));
        let disk =
            |e: std::io::Error| super::local_failure("Noura can't keep a file it downloaded.", e);
        if let Some(parent) = ciphertext.parent() {
            std::fs::create_dir_all(parent).map_err(disk)?;
        }
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&ciphertext)
            .map_err(disk)?;
        let mut received = 0u64;
        let mut hashes = Vec::new();
        let mut failures = 0;
        while received < ciphertext_length {
            let start = received;
            let end = (start + SEGMENT).min(ciphertext_length) - 1;
            let url = format!(
                "{}{}",
                self.base,
                Self::run_blob_path(&workspace, &lease, &blob)
            );
            let request = self
                .http
                .get(url)
                .header("Range", format!("bytes={start}-{end}"));
            let want = end + 1 - start;
            let segment = match self.tus(request).await {
                Ok(mut response) => {
                    let mut hasher = blake3::Hasher::new();
                    let mut got = 0u64;
                    let streamed = async {
                        while let Some(chunk) = super::next_piece(&mut response).await? {
                            got += chunk.len() as u64;
                            if got > want {
                                return Err(corrupt("came back in the wrong length"));
                            }
                            hasher.update(&chunk);
                            file.write_all(&chunk).map_err(disk)?;
                        }
                        Ok(())
                    }
                    .await;
                    streamed.map(|()| (got, Digest(*hasher.finalize().as_bytes())))
                }
                Err(error) => Err(error),
            };
            match segment {
                Ok((got, segment_hash)) => {
                    if got != want {
                        return Err(corrupt("came back in the wrong length"));
                    }
                    hashes.push(segment_hash);
                    received += got;
                }
                Err(SyncError::Network(message)) => {
                    file.set_len(start).map_err(disk)?;
                    file.seek(SeekFrom::Start(start)).map_err(disk)?;
                    failures += 1;
                    if failures > RETRIES {
                        return Err(SyncError::Network(message));
                    }
                }
                Err(error) => return Err(error),
            }
        }
        if digest_of_segment_hashes(&hashes) != *ciphertext_digest {
            return Err(corrupt("doesn't match its digest"));
        }
        Ok(ciphertext)
    }

    /// Downloads and decrypts a run blob into `dir`, returning the
    /// plaintext file's path once its digest, length and optional revision
    /// check out.
    pub async fn download_run_blob(
        &mut self,
        workspace: Id,
        lease: Id,
        blob_ref: &BlobRef,
        revision: Option<&Digest>,
        dir: &Path,
    ) -> Result<PathBuf, SyncError> {
        let name = sync_protocol::types::to_hex(&blob_ref.blob.0);
        let ciphertext = dir.join(format!("{name}.run.cipher"));
        let plaintext = dir.join(format!("{name}.run.plain"));
        let result = self
            .download_run_into(
                workspace,
                lease,
                blob_ref,
                revision,
                &ciphertext,
                &plaintext,
            )
            .await;
        let _ = std::fs::remove_file(&ciphertext);
        if result.is_err() {
            let _ = std::fs::remove_file(&plaintext);
        }
        result.map(|()| plaintext)
    }

    async fn download_run_into(
        &mut self,
        workspace: Id,
        lease: Id,
        blob_ref: &BlobRef,
        revision: Option<&Digest>,
        ciphertext: &Path,
        plaintext: &Path,
    ) -> Result<(), SyncError> {
        let disk =
            |e: std::io::Error| super::local_failure("Noura can't keep a file it downloaded.", e);
        if let Some(parent) = ciphertext.parent() {
            std::fs::create_dir_all(parent).map_err(disk)?;
        }
        let length = blob_ref.ciphertext_length;
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(ciphertext)
            .map_err(disk)?;
        let mut received = 0u64;
        let mut hashes = Vec::new();
        let mut failures = 0;
        while received < length {
            let start = received;
            let end = (start + SEGMENT).min(length) - 1;
            let url = format!(
                "{}{}",
                self.base,
                Self::run_blob_path(&workspace, &lease, &blob_ref.blob)
            );
            let request = self
                .http
                .get(url)
                .header("Range", format!("bytes={start}-{end}"));
            let want = end + 1 - start;
            let segment = match self.tus(request).await {
                Ok(mut response) => {
                    let mut hasher = blake3::Hasher::new();
                    let mut got = 0u64;
                    let streamed = async {
                        while let Some(chunk) = super::next_piece(&mut response).await? {
                            got += chunk.len() as u64;
                            if got > want {
                                return Err(corrupt("came back in the wrong length"));
                            }
                            hasher.update(&chunk);
                            file.write_all(&chunk).map_err(disk)?;
                        }
                        Ok(())
                    }
                    .await;
                    streamed.map(|()| (got, Digest(*hasher.finalize().as_bytes())))
                }
                Err(error) => Err(error),
            };
            match segment {
                Ok((got, segment_hash)) => {
                    if got != want {
                        return Err(corrupt("came back in the wrong length"));
                    }
                    hashes.push(segment_hash);
                    received += got;
                }
                Err(SyncError::Network(message)) => {
                    file.set_len(start).map_err(disk)?;
                    file.seek(SeekFrom::Start(start)).map_err(disk)?;
                    failures += 1;
                    if failures > RETRIES {
                        return Err(SyncError::Network(message));
                    }
                }
                Err(error) => return Err(error),
            }
        }
        if digest_of_segment_hashes(&hashes) != blob_ref.ciphertext_digest {
            return Err(corrupt("doesn't match its digest"));
        }
        file.seek(SeekFrom::Start(0)).map_err(disk)?;
        let mut out = std::io::BufWriter::with_capacity(
            1 << 16,
            std::fs::File::create(plaintext).map_err(disk)?,
        );
        let file_hash = decrypt_blob_to(
            std::io::BufReader::with_capacity(1 << 16, file),
            blob_ref,
            &mut out,
        )
        .map_err(|e| corrupt(&e.to_string()))?;
        if revision.is_some_and(|revision| file_hash != *revision) {
            return Err(corrupt(
                &sync_protocol::blob::BlobError::Revision.to_string(),
            ));
        }
        out.flush().map_err(disk)?;
        Ok(())
    }

    /// `PUT /v2/workspaces/{w}/orbs/{orb_key}/browser-state`.
    pub async fn put_browser_state(
        &mut self,
        workspace: Id,
        orb_key: Id,
        body: BrowserStateBody,
    ) -> Result<(), SyncError> {
        let path = format!(
            "/v2/workspaces/{}/orbs/{}/browser-state",
            workspace.to_base64url(),
            orb_key.to_base64url()
        );
        self.call_empty(reqwest::Method::PUT, &path, Some(body.to_bytes()))
            .await
    }

    /// `GET /v2/workspaces/{w}/orbs/{orb_key}/browser-state`.
    pub async fn browser_state(
        &mut self,
        workspace: Id,
        orb_key: Id,
    ) -> Result<BrowserStateBody, SyncError> {
        let path = format!(
            "/v2/workspaces/{}/orbs/{}/browser-state",
            workspace.to_base64url(),
            orb_key.to_base64url()
        );
        self.call(reqwest::Method::GET, &path, None).await
    }
}
