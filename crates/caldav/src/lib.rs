//! UI-free CalDAV discovery, delta pull, conditional push/delete, and
//! device-local state persistence for Noura's calendar sync (Lane 3 kernel
//! engine).
//!
//! Credentials live solely in the operating system credential store under
//! `ServiceKind::CalDav`; this crate never logs or writes passwords to disk.

mod client;
mod color;
mod hash;
mod state;
mod url_policy;
mod xml;

use thiserror::Error;

pub use crate::client::{
    CalDavClient, CalDavCredentials, CalendarChanges, DeleteOutcome, DiscoveryResult, PutOutcome,
};
pub use crate::color::nearest_palette_color;
pub use crate::hash::{EventSnapshot, TaskSnapshot, event_semantic_hash, task_semantic_hash};
pub use crate::state::{
    CalDavAccount, CalDavState, StateFile, SyncedCalendarState, SyncedEventState,
};
pub use crate::url_policy::{
    check_redirect, is_icloud_https, is_local_or_lan_host, is_same_origin, normalize_server_url,
    resolve_href,
};
pub use crate::xml::{
    MAX_ICS_OBJECT_BYTES, MAX_XML_BYTES, RemoteCalendar, RemoteEventData, RemoteItemMeta,
    SyncCollectionResponse, parse_calendar_home_href, parse_calendars, parse_multiget_response,
    parse_principal_href, parse_sync_response, report_calendar_query_etags_for,
};

/// Structured errors returned by CalDAV operations without exposing secrets or
/// raw server internals.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CalDavError {
    #[error("{0}")]
    InvalidUrl(String),
    #[error("Use https:// for remote CalDAV servers; http:// is allowed only on local networks.")]
    InsecureUrl,
    #[error("The CalDAV server redirected from HTTPS to HTTP, so Noura stopped the request.")]
    InsecureRedirect,
    #[error("The CalDAV server redirected too many times. Check the server address.")]
    TooManyRedirects,
    #[error("The server rejected the username or password. Check your credentials and try again.")]
    Unauthorized,
    #[error("Noura couldn't find any calendars at that address. Check the server URL.")]
    DiscoveryFailed,
    #[error("Noura couldn't reach the CalDAV server. Check your connection and try again.")]
    Network,
    #[error("The CalDAV server returned an unexpected response.")]
    MalformedResponse,
    #[error("The CalDAV server sent a response that was too large to read safely.")]
    ResponseTooLarge,
    #[error("The CalDAV server returned HTTP {0}. Try syncing again later.")]
    HttpStatus(u16),
    #[error("Noura couldn't save CalDAV sync state on this device.")]
    StateIo,
}
