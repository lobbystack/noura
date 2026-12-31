use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use caldav::{
    CalDavClient, CalDavCredentials, CalDavError, CalendarChanges, DeleteOutcome, PutOutcome,
    check_redirect, is_icloud_https, nearest_palette_color, normalize_server_url, parse_calendars,
};
use ics_import::{ImportOptions, import_ics};
use jiff::tz::TimeZone;
use tokio::net::TcpListener;
use url::Url;

#[derive(Clone, Default)]
struct MockServer {
    state: Arc<Mutex<MockState>>,
}

#[derive(Default)]
struct MockState {
    events: BTreeMap<String, (String, String)>, // href -> (etag, ics)
    rev: u64,
    last_auth_on_external: Option<String>,
}

async fn handle_mock(
    State(server): State<MockServer>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let path = uri.path();
    let authorized = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        == Some("Basic dXNlcjpzZWNyZXQ=");
    if path == "/redirect-external" {
        let mut guard = server.state.lock().unwrap();
        guard.last_auth_on_external = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        return (StatusCode::OK, "ok").into_response();
    }
    if path == "/.well-known/caldav" {
        return (StatusCode::FOUND, [(header::LOCATION, "/dav/")], "").into_response();
    }
    if !authorized {
        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
    }

    match (method.as_str(), path) {
        ("PROPFIND", "/dav/") => (
            StatusCode::MULTI_STATUS,
            [(header::CONTENT_TYPE, "application/xml")],
            r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:">
  <d:response>
    <d:href>/dav/</d:href>
    <d:propstat>
      <d:prop>
        <d:current-user-principal><d:href>/principals/user/</d:href></d:current-user-principal>
      </d:prop>
      <d:status>HTTP/1.1 200 OK</d:status>
    </d:propstat>
  </d:response>
</d:multistatus>"#,
        )
            .into_response(),
        ("PROPFIND", "/principals/user/") => (
            StatusCode::MULTI_STATUS,
            [(header::CONTENT_TYPE, "application/xml")],
            r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
  <d:response>
    <d:href>/principals/user/</d:href>
    <d:propstat>
      <d:prop>
        <c:calendar-home-set><d:href>/calendars/user/</d:href></c:calendar-home-set>
      </d:prop>
      <d:status>HTTP/1.1 200 OK</d:status>
    </d:propstat>
  </d:response>
</d:multistatus>"#,
        )
            .into_response(),
        ("PROPFIND", "/calendars/user/") => (
            StatusCode::MULTI_STATUS,
            [(header::CONTENT_TYPE, "application/xml")],
            r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:ic="http://apple.com/ns/ical/">
  <d:response>
    <d:href>/calendars/user/work/</d:href>
    <d:propstat>
      <d:prop>
        <d:resourcetype><d:collection/><c:calendar/></d:resourcetype>
        <d:displayname>Work</d:displayname>
        <ic:calendar-color>#3b82f6ff</ic:calendar-color>
        <cs:getctag>ctag-1</cs:getctag>
        <d:sync-token>tok-1</d:sync-token>
        <c:supported-calendar-component-set><c:comp name="VEVENT"/></c:supported-calendar-component-set>
      </d:prop>
      <d:status>HTTP/1.1 200 OK</d:status>
    </d:propstat>
  </d:response>
  <d:response>
    <d:href>/calendars/user/tasks/</d:href>
    <d:propstat>
      <d:prop>
        <d:resourcetype><d:collection/><c:calendar/></d:resourcetype>
        <d:displayname>Reminders</d:displayname>
        <c:supported-calendar-component-set><c:comp name="VTODO"/></c:supported-calendar-component-set>
      </d:prop>
      <d:status>HTTP/1.1 200 OK</d:status>
    </d:propstat>
  </d:response>
</d:multistatus>"#,
        )
            .into_response(),
        ("REPORT", p) if p == "/calendars/user/work/" || p == "/calendars/user/tasks/" => {
            let text = String::from_utf8_lossy(&body);
            let guard = server.state.lock().unwrap();
            if text.contains("calendar-multiget") {
                let mut responses = String::new();
                for (href, (etag, ics)) in &guard.events {
                    if text.contains(href) {
                        responses.push_str(&format!(
                            "<d:response><d:href>{href}</d:href><d:propstat><d:prop>\
                             <d:getetag>{etag}</d:getetag>\
                             <c:calendar-data>{ics}</c:calendar-data>\
                             </d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"
                        ));
                    }
                }
                let xml = format!(
                    r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">{responses}</d:multistatus>"#
                );
                return (
                    StatusCode::MULTI_STATUS,
                    [(header::CONTENT_TYPE, "application/xml")],
                    xml,
                )
                    .into_response();
            }
            if text.contains("tok-expired") {
                return (
                    StatusCode::FORBIDDEN,
                    [(header::CONTENT_TYPE, "application/xml")],
                    r#"<d:error xmlns:d="DAV:"><d:valid-sync-token/></d:error>"#,
                )
                    .into_response();
            }
            let wants_vtodo = text.contains(r#"name="VTODO""#);
            let mut responses = String::new();
            for (href, (etag, ics)) in &guard.events {
                if !href.starts_with(p) {
                    continue;
                }
                if wants_vtodo && !ics.contains("BEGIN:VTODO") {
                    continue;
                }
                if !wants_vtodo && text.contains(r#"name="VEVENT""#) && !ics.contains("BEGIN:VEVENT")
                {
                    continue;
                }
                responses.push_str(&format!(
                    "<d:response><d:href>{href}</d:href><d:propstat><d:prop>\
                     <d:getetag>{etag}</d:getetag>\
                     </d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"
                ));
            }
            let xml = format!(
                r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:">{responses}<d:sync-token>tok-{}</d:sync-token></d:multistatus>"#,
                guard.rev + 1
            );
            (
                StatusCode::MULTI_STATUS,
                [(header::CONTENT_TYPE, "application/xml")],
                xml,
            )
                .into_response()
        }
        ("PUT", p)
            if p.starts_with("/calendars/user/work/")
                || p.starts_with("/calendars/user/tasks/") =>
        {
            let mut guard = server.state.lock().unwrap();
            let existing = guard.events.get(p).map(|(etag, _)| etag.clone());
            if headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some("*")
                && existing.is_some()
            {
                return StatusCode::PRECONDITION_FAILED.into_response();
            }
            if let Some(if_match) = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok())
                && existing.as_deref() != Some(if_match)
            {
                return StatusCode::PRECONDITION_FAILED.into_response();
            }
            guard.rev += 1;
            let new_etag = format!("\"etag-{}\"", guard.rev);
            let ics = String::from_utf8_lossy(&body).into_owned();
            guard.events.insert(p.to_owned(), (new_etag.clone(), ics));
            let status = if existing.is_some() {
                StatusCode::NO_CONTENT
            } else {
                StatusCode::CREATED
            };
            (status, [(header::ETAG, new_etag)], "").into_response()
        }
        ("DELETE", p)
            if p.starts_with("/calendars/user/work/")
                || p.starts_with("/calendars/user/tasks/") =>
        {
            let mut guard = server.state.lock().unwrap();
            let existing = guard.events.get(p).map(|(etag, _)| etag.clone());
            if existing.is_none() {
                return StatusCode::NOT_FOUND.into_response();
            }
            if let Some(if_match) = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok())
                && existing.as_deref() != Some(if_match)
            {
                return StatusCode::PRECONDITION_FAILED.into_response();
            }
            guard.events.remove(p);
            StatusCode::NO_CONTENT.into_response()
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn start_mock() -> (String, MockServer) {
    let server = MockServer::default();
    let app = Router::new()
        .fallback(handle_mock)
        .with_state(server.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), server)
}

#[tokio::test]
async fn discovers_vevent_calendars_and_roundtrips_put_report_conflict_delete() {
    let (base, _mock) = start_mock().await;
    let client = CalDavClient::new(CalDavCredentials::new("user", "secret")).unwrap();

    let discovery = client.discover(&base).await.unwrap();
    assert_eq!(discovery.calendars.len(), 2);
    let work = discovery
        .calendars
        .iter()
        .find(|cal| cal.display_name == "Work")
        .unwrap();
    assert!(work.supports_events);
    assert!(!work.supports_tasks);
    assert_eq!(work.color, nearest_palette_color("#3b82f6ff"));

    let reminders = discovery
        .calendars
        .iter()
        .find(|cal| cal.display_name == "Reminders")
        .unwrap();
    assert!(!reminders.supports_events);
    assert!(reminders.supports_tasks);

    let event_url = Url::parse(&format!("{base}/calendars/user/work/ev1.ics")).unwrap();
    let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:ev1\r\nSUMMARY:Weekly\r\nDTSTART;TZID=America/New_York:20261123T100000\r\nRRULE:FREQ=WEEKLY;BYDAY=MO\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    // Create succeeds and duplicate If-None-Match fails with Conflict.
    let PutOutcome::Saved { etag } = client.put_event(&event_url, ics, None).await.unwrap() else {
        panic!("expected Saved");
    };
    let etag = etag.expect("etag returned");
    assert_eq!(
        client.put_event(&event_url, ics, None).await.unwrap(),
        PutOutcome::Conflict
    );

    // Stale ETag returns Conflict instead of overwriting.
    assert_eq!(
        client
            .put_event(&event_url, ics, Some("\"stale\""))
            .await
            .unwrap(),
        PutOutcome::Conflict
    );

    // Expired sync token falls back to full calendar-query.
    let CalendarChanges::Full { all, .. } = client
        .list_changed(work, Some("tok-expired"), None)
        .await
        .unwrap()
    else {
        panic!("expected Full fallback");
    };
    assert_eq!(all.len(), 1);

    // Multiget fetches and parses the recurring VEVENT cleanly.
    let fetched = client
        .fetch_events(&work.url, &[all[0].href.clone()])
        .await
        .unwrap();
    assert_eq!(fetched.len(), 1);
    let parsed = import_ics(
        &fetched[0].ics,
        &ImportOptions::with_time_zone(TimeZone::UTC),
    )
    .unwrap();
    assert_eq!(parsed.events.len(), 1);
    assert_eq!(
        parsed.events[0].repeat.as_deref(),
        Some("FREQ=WEEKLY;BYDAY=MO")
    );

    // Delete with stale ETag reports Conflict; matching ETag deletes.
    assert_eq!(
        client
            .delete_event(&event_url, Some("\"stale\""))
            .await
            .unwrap(),
        DeleteOutcome::Conflict
    );
    assert_eq!(
        client.delete_event(&event_url, Some(&etag)).await.unwrap(),
        DeleteOutcome::Deleted
    );

    // VTODO push, pull, ETag 412 conflict, and delete on the Tasks collection.
    let task_url = Url::parse(&format!("{base}/calendars/user/tasks/todo1.ics")).unwrap();
    let todo_ics = ics_import::export_task_ics(&ics_import::ExportTask {
        uid: "todo1@noura.app",
        title: "Buy milk",
        notes: "Organic",
        status: ics_import::TaskStatus::InProgress,
        priority: "high",
        due: Some(ics_import::EventTime::AllDay(jiff::civil::Date::constant(
            2026, 12, 5,
        ))),
        time_zone: None,
        repeat: Some("FREQ=WEEKLY;BYDAY=SA"),
        repeat_except: &[],
        reminder: None,
        completed_at: None,
        dtstamp: jiff::Timestamp::from_second(1_795_000_000).unwrap(),
    });
    let PutOutcome::Saved { etag: todo_etag } =
        client.put_event(&task_url, &todo_ics, None).await.unwrap()
    else {
        panic!("expected Saved for VTODO");
    };
    let todo_etag = todo_etag.expect("todo etag");
    assert_eq!(
        client
            .put_event(&task_url, &todo_ics, Some("\"stale\""))
            .await
            .unwrap(),
        PutOutcome::Conflict
    );
    let CalendarChanges::Full { all: task_all, .. } =
        client.list_changed(reminders, None, None).await.unwrap()
    else {
        panic!("expected Full VTODO listing");
    };
    assert_eq!(task_all.len(), 1);
    let fetched_tasks = client
        .fetch_events(&reminders.url, &[task_all[0].href.clone()])
        .await
        .unwrap();
    let parsed_todos = ics_import::import_vtodos_ics(
        &fetched_tasks[0].ics,
        &ImportOptions::with_time_zone(TimeZone::UTC),
    )
    .unwrap();
    assert_eq!(parsed_todos.len(), 1);
    assert_eq!(parsed_todos[0].title, "Buy milk");
    assert_eq!(parsed_todos[0].status, ics_import::TaskStatus::InProgress);
    assert_eq!(parsed_todos[0].priority, ics_import::TaskPriority::High);
    assert_eq!(
        client
            .delete_event(&task_url, Some(&todo_etag))
            .await
            .unwrap(),
        DeleteOutcome::Deleted
    );
}

#[test]
fn url_policy_blocks_remote_http_downgrades_and_cross_origin_auth() {
    assert_eq!(
        normalize_server_url("http://caldav.example.com"),
        Err(CalDavError::InsecureUrl)
    );
    assert!(normalize_server_url("http://127.0.0.1:5232").is_ok());
    assert!(normalize_server_url("http://192.168.1.20/dav").is_ok());
    assert_eq!(
        normalize_server_url("caldav.fastmail.com")
            .unwrap()
            .as_str(),
        "https://caldav.fastmail.com/"
    );
    assert!(normalize_server_url("https://user:pass@example.com").is_err());

    let https_from = Url::parse("https://caldav.icloud.com/").unwrap();
    let http_to = Url::parse("http://p123-caldav.icloud.com/").unwrap();
    assert_eq!(
        check_redirect(&https_from, &http_to),
        Err(CalDavError::InsecureRedirect)
    );

    let icloud_shard = Url::parse("https://p123-caldav.icloud.com/").unwrap();
    assert!(is_icloud_https(&icloud_shard));
    assert_eq!(check_redirect(&https_from, &icloud_shard), Ok(true));

    let evil_icloud = Url::parse("https://evil-icloud.com/").unwrap();
    assert!(!is_icloud_https(&evil_icloud));
    assert_eq!(check_redirect(&https_from, &evil_icloud), Ok(false));
}

#[tokio::test]
async fn live_cross_origin_redirect_strips_authorization_header() {
    let (_base1, server1) = start_mock().await;
    let (base2, server2) = start_mock().await;
    let redirect_target = format!("{base2}/redirect-external");
    let redirect_app = Router::new().fallback(move || {
        let loc = redirect_target.clone();
        async move { (StatusCode::FOUND, [(header::LOCATION, loc)], "") }
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, redirect_app).await;
    });
    let origin = format!("http://{addr}");
    let client = CalDavClient::new(CalDavCredentials::new("user", "secret")).unwrap();
    // Calling discover hits `origin/.well-known/caldav`, which redirects across
    // ports (different origin) to `server2/redirect-external`.
    let _ = client.discover(&origin).await;
    assert_eq!(server1.state.lock().unwrap().last_auth_on_external, None);
    assert_eq!(server2.state.lock().unwrap().last_auth_on_external, None);
}

#[test]
fn xml_parser_refuses_dtd_and_xxe() {
    let base = Url::parse("https://caldav.example.com/").unwrap();
    let xxe = r#"<!DOCTYPE foo [<!ENTITY xxe SYSTEM "file:///etc/passwd">]>
<d:multistatus xmlns:d="DAV:"><d:response><d:href>&xxe;</d:href></d:response></d:multistatus>"#;
    assert_eq!(
        parse_calendars(xxe, &base),
        Err(CalDavError::MalformedResponse)
    );
}
