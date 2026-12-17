//! Run blob and browser-state transfers over the sync server (§35) on a
//! runtime of their own, so the threads an Orb's run works on can wait for
//! them.

use std::sync::Arc;
use std::time::Duration;

use sync_protocol::codec::{Decode, Encode};
use sync_protocol::messages::FileTooLargeDetail;
use sync_protocol::records::{BlobEnvelope, BlobRef, BrowserStateBody, RunBlobInfoBody, Signed};
use sync_protocol::types::{Digest, Id};

use super::{SyncClient, SyncError};
use crate::ai::{RunBlobError, RunBlobTransport};

/// How long one run blob request waits for the server.
const WAIT: Duration = Duration::from_secs(120);
/// The directory name under which raw downloads wait.
const TEMP_DIR: &str = "run-blobs";

fn blob_error(error: SyncError) -> RunBlobError {
    match error {
        SyncError::Refused {
            code,
            status,
            detail,
        } if status >= 500 || status == 429 => {
            let _ = (code, detail);
            RunBlobError::Unreachable
        }
        SyncError::Refused {
            code,
            detail: Some(detail),
            ..
        } if code == "file_too_large" => {
            if let Ok(parsed) = FileTooLargeDetail::from_bytes(&detail) {
                RunBlobError::TooLarge(parsed.max_file_bytes)
            } else {
                RunBlobError::Refused(code)
            }
        }
        SyncError::Refused { code, .. } => RunBlobError::Refused(code),
        SyncError::Network(_) => RunBlobError::Unreachable,
        other => RunBlobError::Invalid(other.to_string()),
    }
}

/// Run blobs on the server at `base` under the session `token`.
pub struct ServerRunBlobs {
    base: String,
    token: String,
    client: tokio::sync::Mutex<Option<SyncClient>>,
    runtime: Option<tokio::runtime::Runtime>,
    temp: std::path::PathBuf,
}

impl ServerRunBlobs {
    /// Blobs on the server at `base` under `token`, keeping temporary
    /// downloads under `app_data`.
    pub fn new(
        base: &str,
        token: &str,
        app_data: &std::path::Path,
    ) -> Result<Arc<Self>, SyncError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("run-blob-writes")
            .enable_all()
            .build()
            .map_err(|error| crate::sync::local_failure("Run blobs can't start.", error))?;
        let temp = app_data.join(TEMP_DIR);
        let _ = std::fs::create_dir_all(&temp);
        Ok(Arc::new(Self {
            base: base.to_owned(),
            token: token.to_owned(),
            client: tokio::sync::Mutex::new(None),
            runtime: Some(runtime),
            temp,
        }))
    }

    /// Whether these transfers use the server at `base` under `token`.
    pub fn serves(&self, base: &str, token: &str) -> bool {
        self.base == base && self.token == token
    }

    fn temp_dir(&self) -> &std::path::Path {
        &self.temp
    }
}

impl Drop for ServerRunBlobs {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

impl RunBlobTransport for ServerRunBlobs {
    fn upload_run_blob(
        &self,
        workspace: Id,
        lease: Id,
        blob_ref: &BlobRef,
        envelopes: Vec<Signed<BlobEnvelope>>,
        ciphertext: &[u8],
    ) -> Result<(), RunBlobError> {
        let Some(runtime) = self.runtime.as_ref() else {
            return Err(RunBlobError::Unreachable);
        };
        runtime.block_on(async {
            let write = async {
                let mut client = self.client.lock().await;
                if client.is_none() {
                    *client = Some(SyncClient::connect(&self.base, &self.token).await?);
                }
                let client = client.as_mut().expect("connected above");
                client
                    .upload_run_blob(workspace, lease, blob_ref, &envelopes, ciphertext)
                    .await
            };
            match tokio::time::timeout(WAIT, write).await {
                Ok(result) => result.map_err(blob_error),
                Err(_) => Err(RunBlobError::Unreachable),
            }
        })
    }

    fn download_run_blob(
        &self,
        workspace: Id,
        lease: Id,
        blob: Id,
        ciphertext_length: u64,
        ciphertext_digest: Digest,
    ) -> Result<Vec<u8>, RunBlobError> {
        let Some(runtime) = self.runtime.as_ref() else {
            return Err(RunBlobError::Unreachable);
        };
        let dir = self.temp_dir().to_owned();
        runtime.block_on(async {
            let job = async {
                let mut client = self.client.lock().await;
                if client.is_none() {
                    *client = Some(SyncClient::connect(&self.base, &self.token).await?);
                }
                let client = client.as_mut().expect("connected above");
                let path = client
                    .download_run_blob_ciphertext(
                        workspace,
                        lease,
                        blob,
                        ciphertext_length,
                        &ciphertext_digest,
                        &dir,
                    )
                    .await?;
                let bytes = std::fs::read(&path)
                    .map_err(|e| crate::sync::local_failure("Noura can't read a run blob.", e));
                let _ = std::fs::remove_file(&path);
                bytes
            };
            match tokio::time::timeout(WAIT, job).await {
                Ok(result) => result.map_err(blob_error),
                Err(_) => Err(RunBlobError::Unreachable),
            }
        })
    }

    fn run_blob_info(
        &self,
        workspace: Id,
        lease: Id,
        blob: Id,
    ) -> Result<RunBlobInfoBody, RunBlobError> {
        let Some(runtime) = self.runtime.as_ref() else {
            return Err(RunBlobError::Unreachable);
        };
        runtime.block_on(async {
            let job = async {
                let mut client = self.client.lock().await;
                if client.is_none() {
                    *client = Some(SyncClient::connect(&self.base, &self.token).await?);
                }
                let client = client.as_mut().expect("connected above");
                client.run_blob_envelopes(workspace, lease, blob).await
            };
            match tokio::time::timeout(WAIT, job).await {
                Ok(result) => result.map_err(blob_error),
                Err(_) => Err(RunBlobError::Unreachable),
            }
        })
    }

    fn put_browser_state(
        &self,
        workspace: Id,
        orb_key: Id,
        body: BrowserStateBody,
    ) -> Result<(), RunBlobError> {
        let Some(runtime) = self.runtime.as_ref() else {
            return Err(RunBlobError::Unreachable);
        };
        // Encode before moving into the async block so a decode failure is
        // reported locally.
        let _ = body.to_bytes();
        runtime.block_on(async {
            let job = async {
                let mut client = self.client.lock().await;
                if client.is_none() {
                    *client = Some(SyncClient::connect(&self.base, &self.token).await?);
                }
                let client = client.as_mut().expect("connected above");
                client.put_browser_state(workspace, orb_key, body).await
            };
            match tokio::time::timeout(WAIT, job).await {
                Ok(result) => result.map_err(blob_error),
                Err(_) => Err(RunBlobError::Unreachable),
            }
        })
    }

    fn read_browser_state(
        &self,
        workspace: Id,
        orb_key: Id,
    ) -> Result<Option<BrowserStateBody>, RunBlobError> {
        let Some(runtime) = self.runtime.as_ref() else {
            return Err(RunBlobError::Unreachable);
        };
        runtime.block_on(async {
            let job = async {
                let mut client = self.client.lock().await;
                if client.is_none() {
                    *client = Some(SyncClient::connect(&self.base, &self.token).await?);
                }
                let client = client.as_mut().expect("connected above");
                match client.browser_state(workspace, orb_key).await {
                    Ok(body) => Ok(Some(body)),
                    Err(SyncError::Refused { code, .. }) if code == "not_found" => Ok(None),
                    Err(error) => Err(error),
                }
            };
            match tokio::time::timeout(WAIT, job).await {
                Ok(result) => result.map_err(blob_error),
                Err(_) => Err(RunBlobError::Unreachable),
            }
        })
    }
}
