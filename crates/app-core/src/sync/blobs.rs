//! Blob transfers (sync-v2.md §21) on [`SyncClient`]: a tus upload in
//! 1 MiB segments that resumes from the server's offset after a dropped
//! connection, and a download in ranges of at most 1 MiB whose segment
//! hashes the client checks against `ciphertext_digest` before it decrypts.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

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

const SEGMENT: u64 = SEGMENT_LEN as u64;

fn corrupt(what: &str) -> SyncError {
    super::local_failure("A file the server sent didn't check out.", what)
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
        let response = self.tus(self.http.head(url)).await?;
        response
            .headers()
            .get("Upload-Offset")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| sync_protocol::types::from_decimal(v).ok())
            .ok_or_else(|| SyncError::Network("HEAD returned no Upload-Offset".into()))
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
        self.tus(request).await?;
        let mut source = std::fs::File::open(file)
            .map_err(|e| super::local_failure("Noura can't read a file it was uploading.", e))?;
        let mut failures = 0;
        loop {
            let offset = self.blob_offset(&workspace, &blob_ref.blob).await?;
            if offset >= blob_ref.ciphertext_length {
                return Ok(());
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
            match self.tus(request).await {
                Ok(_) => {}
                // Another attempt moved the offset; read it again.
                Err(SyncError::Refused { code, .. }) if code == "blob_offset_conflict" => {}
                Err(SyncError::Network(message)) => {
                    failures += 1;
                    if failures > RETRIES {
                        return Err(SyncError::Network(message));
                    }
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
        let name = sync_protocol::types::to_hex(&blob_ref.blob.0);
        let ciphertext = dir.join(format!("{name}.cipher"));
        let plaintext = dir.join(format!("{name}.plain"));
        let result = self
            .download_into(workspace, blob_ref, revision, &ciphertext, &plaintext)
            .await;
        let _ = std::fs::remove_file(&ciphertext);
        if result.is_err() {
            let _ = std::fs::remove_file(&plaintext);
        }
        result.map(|()| plaintext)
    }

    async fn download_into(
        &mut self,
        workspace: Id,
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
                Self::blob_path(&workspace, &blob_ref.blob)
            );
            let request = self
                .http
                .get(url)
                .header("Range", format!("bytes={start}-{end}"));
            let want = end + 1 - start;
            // The segment streams to disk as it arrives and is hashed on
            // the way, so it never sits whole in memory.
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
                    // Start the segment again where it began.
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
        let response = self.tus(self.http.head(url)).await?;
        response
            .headers()
            .get("Upload-Offset")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| sync_protocol::types::from_decimal(v).ok())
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
        self.tus(request).await?;
        if ciphertext.len() as u64 != blob_ref.ciphertext_length {
            return Err(corrupt("ciphertext length differs from its reference"));
        }
        let mut failures = 0;
        loop {
            let offset = self
                .run_blob_offset(&workspace, &lease, &blob_ref.blob)
                .await?;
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
            match self.tus(request).await {
                Ok(_) => {}
                Err(SyncError::Refused { code, .. }) if code == "blob_offset_conflict" => {}
                Err(SyncError::Network(message)) => {
                    failures += 1;
                    if failures > RETRIES {
                        return Err(SyncError::Network(message));
                    }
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
