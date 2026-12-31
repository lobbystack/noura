//! WebDAV / CalDAV XML request builders and XXE-safe response parsers.

use roxmltree::{Document, Node, ParsingOptions};
use url::Url;

use crate::CalDavError;
use crate::color::nearest_palette_color;
use crate::url_policy::resolve_href;

pub const DAV_NS: &str = "DAV:";
pub const CALDAV_NS: &str = "urn:ietf:params:xml:ns:caldav";
pub const CS_NS: &str = "http://calendarserver.org/ns/";
pub const APPLE_NS: &str = "http://apple.com/ns/ical/";

/// Maximum accepted XML response size (8 MiB).
pub const MAX_XML_BYTES: usize = 8 * 1024 * 1024;

/// Maximum accepted single `.ics` resource size (2 MiB).
pub const MAX_ICS_OBJECT_BYTES: usize = 2 * 1024 * 1024;

/// A remote calendar or task list discovered on a CalDAV server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteCalendar {
    pub url: Url,
    pub href: String,
    pub display_name: String,
    pub color: String,
    pub ctag: Option<String>,
    pub sync_token: Option<String>,
    pub supports_events: bool,
    pub supports_tasks: bool,
}

/// Metadata for one resource returned by `sync-collection` or `calendar-query`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteItemMeta {
    pub href: String,
    pub etag: Option<String>,
}

/// Result of parsing a `sync-collection` or `calendar-query` multistatus response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncCollectionResponse {
    pub changed: Vec<RemoteItemMeta>,
    pub deleted_hrefs: Vec<String>,
    pub sync_token: Option<String>,
}

/// One event payload returned by `calendar-multiget`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteEventData {
    pub href: String,
    pub etag: Option<String>,
    pub ics: String,
}

fn new_writer() -> xmlwriter::XmlWriter {
    let mut w = xmlwriter::XmlWriter::new(xmlwriter::Options {
        use_single_quote: false,
        indent: xmlwriter::Indent::None,
        attributes_indent: xmlwriter::Indent::None,
    });
    w.write_declaration();
    w
}

/// `PROPFIND` body asking for `DAV:current-user-principal`.
pub fn propfind_principal() -> String {
    let mut w = new_writer();
    w.start_element("d:propfind");
    w.write_attribute("xmlns:d", DAV_NS);
    w.start_element("d:prop");
    w.start_element("d:current-user-principal");
    w.end_document()
}

/// `PROPFIND` body asking for `caldav:calendar-home-set`.
pub fn propfind_home_set() -> String {
    let mut w = new_writer();
    w.start_element("d:propfind");
    w.write_attribute("xmlns:d", DAV_NS);
    w.write_attribute("xmlns:c", CALDAV_NS);
    w.start_element("d:prop");
    w.start_element("c:calendar-home-set");
    w.end_document()
}

/// Depth-1 `PROPFIND` body asking for calendar collection metadata.
pub fn propfind_calendars() -> String {
    let mut w = new_writer();
    w.start_element("d:propfind");
    w.write_attribute("xmlns:d", DAV_NS);
    w.write_attribute("xmlns:c", CALDAV_NS);
    w.write_attribute("xmlns:cs", CS_NS);
    w.write_attribute("xmlns:ic", APPLE_NS);
    w.start_element("d:prop");
    w.start_element("d:resourcetype");
    w.end_element();
    w.start_element("d:displayname");
    w.end_element();
    w.start_element("ic:calendar-color");
    w.end_element();
    w.start_element("cs:getctag");
    w.end_element();
    w.start_element("d:sync-token");
    w.end_element();
    w.start_element("c:supported-calendar-component-set");
    w.end_document()
}

/// `REPORT DAV:sync-collection` body for incremental delta sync.
pub fn report_sync_collection(sync_token: &str) -> String {
    let mut w = new_writer();
    w.start_element("d:sync-collection");
    w.write_attribute("xmlns:d", DAV_NS);
    w.start_element("d:sync-token");
    w.write_text(sync_token);
    w.end_element();
    w.start_element("d:sync-level");
    w.write_text("1");
    w.end_element();
    w.start_element("d:prop");
    w.start_element("d:getetag");
    w.end_document()
}

/// `REPORT caldav:calendar-query` body listing ETags for all items of
/// `component` (`"VEVENT"` or `"VTODO"`).
pub fn report_calendar_query_etags_for(component: &str) -> String {
    let mut w = new_writer();
    w.start_element("c:calendar-query");
    w.write_attribute("xmlns:d", DAV_NS);
    w.write_attribute("xmlns:c", CALDAV_NS);
    w.start_element("d:prop");
    w.start_element("d:getetag");
    w.end_element();
    w.end_element();
    w.start_element("c:filter");
    w.start_element("c:comp-filter");
    w.write_attribute("name", "VCALENDAR");
    w.start_element("c:comp-filter");
    w.write_attribute("name", component);
    w.end_document()
}

/// `REPORT caldav:calendar-multiget` body fetching `.ics` payloads for `hrefs`.
pub fn report_calendar_multiget(hrefs: &[String]) -> String {
    let mut w = new_writer();
    w.start_element("c:calendar-multiget");
    w.write_attribute("xmlns:d", DAV_NS);
    w.write_attribute("xmlns:c", CALDAV_NS);
    w.start_element("d:prop");
    w.start_element("d:getetag");
    w.end_element();
    w.start_element("c:calendar-data");
    w.end_element();
    w.end_element();
    for href in hrefs {
        w.start_element("d:href");
        w.write_text(href);
        w.end_element();
    }
    w.end_document()
}

fn parse_xml(xml: &str) -> Result<Document<'_>, CalDavError> {
    if xml.len() > MAX_XML_BYTES {
        return Err(CalDavError::MalformedResponse);
    }
    // DTDs and external entities are strictly forbidden (XXE protection).
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: 50_000,
        ..ParsingOptions::default()
    };
    Document::parse_with_options(xml, options).map_err(|_| CalDavError::MalformedResponse)
}

/// Extract `DAV:current-user-principal/DAV:href` from a `PROPFIND` response.
pub fn parse_principal_href(xml: &str, base: &Url) -> Result<Option<Url>, CalDavError> {
    let doc = parse_xml(xml)?;
    let href = doc
        .descendants()
        .find(|n| n.has_tag_name((DAV_NS, "current-user-principal")))
        .and_then(|node| child_href(node));
    href.map(|h| resolve_href(base, h)).transpose()
}

/// Extract `caldav:calendar-home-set/DAV:href` from a `PROPFIND` response.
pub fn parse_calendar_home_href(xml: &str, base: &Url) -> Result<Option<Url>, CalDavError> {
    let doc = parse_xml(xml)?;
    let href = doc
        .descendants()
        .find(|n| n.has_tag_name((CALDAV_NS, "calendar-home-set")))
        .and_then(|node| child_href(node));
    href.map(|h| resolve_href(base, h)).transpose()
}

/// Parse Depth-1 `PROPFIND` calendars response, keeping only collections that
/// represent calendars accepting `VEVENT` items.
pub fn parse_calendars(xml: &str, base: &Url) -> Result<Vec<RemoteCalendar>, CalDavError> {
    let doc = parse_xml(xml)?;
    let mut calendars = Vec::new();

    for response in doc
        .descendants()
        .filter(|n| n.has_tag_name((DAV_NS, "response")))
    {
        let Some(href_raw) = direct_child(response, DAV_NS, "href").and_then(text_trimmed) else {
            continue;
        };
        let Some(prop) = ok_prop(response) else {
            continue;
        };
        let Some(resource_type) = direct_child(prop, DAV_NS, "resourcetype") else {
            continue;
        };
        let is_calendar = resource_type
            .children()
            .any(|c| c.has_tag_name((CALDAV_NS, "calendar")));
        if !is_calendar {
            continue;
        }
        // Skip scheduling inbox/outbox collections.
        let is_schedule_box = resource_type.children().any(|c| {
            c.has_tag_name((CALDAV_NS, "schedule-inbox"))
                || c.has_tag_name((CALDAV_NS, "schedule-outbox"))
        });
        if is_schedule_box {
            continue;
        }

        let (supports_events, supports_tasks) = supported_components(prop);
        if !supports_events && !supports_tasks {
            continue;
        }

        let Ok(url) = resolve_href(base, href_raw) else {
            continue;
        };
        let display_name = direct_child(prop, DAV_NS, "displayname")
            .and_then(text_trimmed)
            .map(str::to_owned)
            .unwrap_or_else(|| fallback_calendar_name(href_raw));
        let color = direct_child(prop, APPLE_NS, "calendar-color")
            .and_then(text_trimmed)
            .map(nearest_palette_color)
            .unwrap_or("blue")
            .to_owned();
        let ctag = direct_child(prop, CS_NS, "getctag")
            .and_then(text_trimmed)
            .map(str::to_owned);
        let sync_token = direct_child(prop, DAV_NS, "sync-token")
            .and_then(text_trimmed)
            .map(str::to_owned);

        calendars.push(RemoteCalendar {
            href: url.path().to_owned(),
            url,
            display_name,
            color,
            ctag,
            sync_token,
            supports_events,
            supports_tasks,
        });
    }

    Ok(calendars)
}

/// Whether a server XML error body reports an expired `DAV:valid-sync-token`.
pub fn is_valid_sync_token_error(xml: &str) -> bool {
    parse_xml(xml).is_ok_and(|doc| {
        doc.descendants()
            .any(|n| n.has_tag_name((DAV_NS, "valid-sync-token")))
    })
}

/// Parse a `sync-collection` or `calendar-query` multistatus response.
pub fn parse_sync_response(xml: &str) -> Result<SyncCollectionResponse, CalDavError> {
    let doc = parse_xml(xml)?;
    let mut changed = Vec::new();
    let mut deleted_hrefs = Vec::new();

    for response in doc
        .descendants()
        .filter(|n| n.has_tag_name((DAV_NS, "response")))
    {
        let Some(href) = direct_child(response, DAV_NS, "href").and_then(text_trimmed) else {
            continue;
        };
        if let Some(status) = direct_child(response, DAV_NS, "status").and_then(text_trimmed)
            && is_http_404(status)
        {
            deleted_hrefs.push(href.to_owned());
            continue;
        }
        let Some(prop) = ok_prop(response) else {
            continue;
        };
        let etag = direct_child(prop, DAV_NS, "getetag")
            .and_then(text_trimmed)
            .map(str::to_owned);
        changed.push(RemoteItemMeta {
            href: href.to_owned(),
            etag,
        });
    }

    let sync_token = doc
        .root_element()
        .children()
        .find(|n| n.has_tag_name((DAV_NS, "sync-token")))
        .and_then(text_trimmed)
        .map(str::to_owned);

    Ok(SyncCollectionResponse {
        changed,
        deleted_hrefs,
        sync_token,
    })
}

/// Parse a `calendar-multiget` multistatus response into `(href, etag, ics)` entries.
pub fn parse_multiget_response(xml: &str) -> Result<Vec<RemoteEventData>, CalDavError> {
    let doc = parse_xml(xml)?;
    let mut out = Vec::new();

    for response in doc
        .descendants()
        .filter(|n| n.has_tag_name((DAV_NS, "response")))
    {
        let Some(href) = direct_child(response, DAV_NS, "href").and_then(text_trimmed) else {
            continue;
        };
        let Some(prop) = ok_prop(response) else {
            continue;
        };
        let Some(ics) = direct_child(prop, CALDAV_NS, "calendar-data")
            .and_then(|node| node.text())
            .filter(|text| !text.trim().is_empty())
        else {
            continue;
        };
        if ics.len() > MAX_ICS_OBJECT_BYTES {
            continue;
        }
        let etag = direct_child(prop, DAV_NS, "getetag")
            .and_then(text_trimmed)
            .map(str::to_owned);
        out.push(RemoteEventData {
            href: href.to_owned(),
            etag,
            ics: ics.to_owned(),
        });
    }

    Ok(out)
}

fn direct_child<'a, 'input>(
    node: Node<'a, 'input>,
    ns: &str,
    local: &str,
) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|child| child.has_tag_name((ns, local)))
}

fn child_href<'a, 'input>(node: Node<'a, 'input>) -> Option<&'a str> {
    direct_child(node, DAV_NS, "href").and_then(text_trimmed)
}

fn text_trimmed<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    node.text().map(str::trim).filter(|s| !s.is_empty())
}

fn ok_prop<'a, 'input>(response: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    response
        .children()
        .filter(|child| child.has_tag_name((DAV_NS, "propstat")))
        .find(|propstat| {
            direct_child(*propstat, DAV_NS, "status")
                .and_then(text_trimmed)
                .is_some_and(is_http_2xx)
        })
        .and_then(|propstat| direct_child(propstat, DAV_NS, "prop"))
}

fn supported_components(prop: Node<'_, '_>) -> (bool, bool) {
    let Some(set) = direct_child(prop, CALDAV_NS, "supported-calendar-component-set") else {
        // Servers that omit the property default to VEVENT events.
        return (true, false);
    };
    let comps: Vec<_> = set
        .children()
        .filter(|child| child.has_tag_name((CALDAV_NS, "comp")))
        .collect();
    if comps.is_empty() {
        return (true, false);
    }
    let has = |target: &str| {
        comps.iter().any(|comp| {
            comp.attribute("name")
                .is_some_and(|name| name.eq_ignore_ascii_case(target))
        })
    };
    (has("VEVENT"), has("VTODO"))
}

fn is_http_2xx(status: &str) -> bool {
    let mut parts = status.split_whitespace();
    let _version = parts.next();
    parts.next().is_some_and(|code| code.starts_with('2'))
}

fn is_http_404(status: &str) -> bool {
    let mut parts = status.split_whitespace();
    let _version = parts.next();
    parts.next() == Some("404")
}

fn fallback_calendar_name(href: &str) -> String {
    href.trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("Calendar")
        .to_owned()
}
