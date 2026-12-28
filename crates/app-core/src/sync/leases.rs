//! Run leases over the sync server (sync-v2.md §34): the routes on
//! [`SyncClient`], and [`ServerLeases`], the way an Orb's runs reach them
//! from the threads they run on.

use std::sync::Arc;
use std::time::Duration;

use sync_protocol::codec::{Decode, Encode, Nested};
use sync_protocol::records::{
    LeaseBody, LeaseRequest, LeaseRequestBody, LeaseResponse, RunLease, Signed,
};
use sync_protocol::types::Id;

use super::{SyncClient, SyncError};
use crate::ai::{LeaseError, LeaseTransport};

/// How long a lease's request waits for the server before it counts the
/// server as out of reach. A holder renews every 15 seconds.
const WAIT: Duration = Duration::from_secs(10);

fn lease_path(workspace: &Id, lease: &Id) -> String {
    format!(
        "/v2/workspaces/{}/leases/{}",
        workspace.to_base64url(),
        lease.to_base64url()
    )
}

impl SyncClient {
    /// `PUT /v2/workspaces/{w}/leases/{lease}`.
    pub async fn put_lease(&mut self, record: &Signed<RunLease>) -> Result<(), SyncError> {
        let path = lease_path(&record.body.workspace, &record.body.lease);
        let body = LeaseBody {
            record: Nested(record.clone()),
        }
        .to_bytes();
        self.call_empty(reqwest::Method::PUT, &path, Some(body))
            .await
    }

    /// `GET /v2/workspaces/{w}/leases/{lease}`.
    pub async fn lease(&mut self, workspace: Id, lease: Id) -> Result<LeaseResponse, SyncError> {
        self.call(reqwest::Method::GET, &lease_path(&workspace, &lease), None)
            .await
    }

    /// `POST /v2/workspaces/{w}/leases/{lease}/request`.
    pub async fn request_lease_move(
        &mut self,
        request: &Signed<LeaseRequest>,
    ) -> Result<(), SyncError> {
        let path = format!(
            "{}/request",
            lease_path(&request.body.workspace, &request.body.lease)
        );
        let body = LeaseRequestBody {
            request: Nested(request.clone()),
        }
        .to_bytes();
        self.call_empty(reqwest::Method::POST, &path, Some(body))
            .await
    }
}

/// A lease write's failure, as a run sees it.
fn lease_error(error: SyncError) -> LeaseError {
    match error {
        SyncError::Refused { code, detail, .. } if code == "lease_conflict" => {
            LeaseError::Conflict(
                detail
                    .and_then(|bytes| Signed::<RunLease>::from_bytes(&bytes).ok())
                    .map(Box::new),
            )
        }
        SyncError::Refused { status, .. } if status >= 500 || status == 429 => {
            LeaseError::Unreachable
        }
        SyncError::Refused { code, .. } => LeaseError::Refused(code),
        _ => LeaseError::Unreachable,
    }
}

/// The run leases of one device in one sync workspace, over its session.
/// Each write runs on a runtime of its own, so the threads an Orb's run
/// works on can wait for it.
pub struct ServerLeases {
    base: String,
    token: String,
    client: tokio::sync::Mutex<Option<SyncClient>>,
    runtime: Option<tokio::runtime::Runtime>,
}

impl ServerLeases {
    /// Leases on the server at `base`, under the session `token`.
    pub fn new(base: &str, token: &str) -> Result<Arc<Self>, SyncError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("run-lease-writes")
            .enable_all()
            .build()
            .map_err(|error| crate::sync::local_failure("Run leases can't start.", error))?;
        Ok(Arc::new(Self {
            base: base.to_owned(),
            token: token.to_owned(),
            client: tokio::sync::Mutex::new(None),
            runtime: Some(runtime),
        }))
    }

    /// Whether these leases use the server at `base` under `token`.
    pub fn serves(&self, base: &str, token: &str) -> bool {
        self.base == base && self.token == token
    }
}

impl Drop for ServerLeases {
    /// A runtime can't wait for its tasks inside another runtime, so it
    /// lets them go.
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

impl ServerLeases {
    /// What the server says to `ask`.
    fn ask<T>(
        &self,
        ask: impl AsyncFnOnce(&mut SyncClient) -> Result<T, SyncError>,
    ) -> Result<T, LeaseError> {
        let Some(runtime) = self.runtime.as_ref() else {
            return Err(LeaseError::Unreachable);
        };
        runtime.block_on(async {
            let answer = async {
                let mut client = self.client.lock().await;
                if client.is_none() {
                    *client = Some(SyncClient::connect(&self.base, &self.token).await?);
                }
                ask(client.as_mut().expect("connected above")).await
            };
            match tokio::time::timeout(WAIT, answer).await {
                Ok(result) => result.map_err(lease_error),
                Err(_) => Err(LeaseError::Unreachable),
            }
        })
    }
}

impl LeaseTransport for ServerLeases {
    fn put(&self, record: &Signed<RunLease>) -> Result<(), LeaseError> {
        self.ask(async |client| client.put_lease(record).await)
    }

    fn get(&self, workspace: Id, lease: Id) -> Result<Option<Signed<RunLease>>, LeaseError> {
        match self.ask(async |client| client.lease(workspace, lease).await) {
            Ok(held) => Ok(Some(held.record.0)),
            Err(LeaseError::Refused(code)) if code == "not_found" => Ok(None),
            Err(error) => Err(error),
        }
    }
}
