//! When you sent each message, as the model reads it: a line before the
//! message's text, in your time zone. It comes from the message's own
//! `created`, never from the clock, so a message reads the same in every
//! later request and the provider's cache of the chat so far still counts.
//! The chat's files keep each message as you wrote it.

use jiff::{Timestamp, tz::TimeZone};
use local_core::{ChatMessage, ChatMessageKind};

/// Put when you sent it before the text of each of your messages.
pub(super) fn stamp(messages: &mut [ChatMessage], zone: &TimeZone) {
    for message in messages {
        // An empty message stays out of requests, so it stays empty.
        if message.kind != ChatMessageKind::User || message.content.is_empty() {
            continue;
        }
        if let Some(line) = line(&message.created, zone) {
            message.content.insert_str(0, &line);
        }
    }
}

/// The line for a message created at `created`, or none when that isn't a
/// time. A zone without a name, as some computers report theirs, shows
/// its offset alone.
fn line(created: &str, zone: &TimeZone) -> Option<String> {
    let sent = created
        .parse::<Timestamp>()
        .ok()?
        .to_zoned(zone.clone())
        .strftime("%A %Y-%m-%d %H:%M %:z")
        .to_string();
    let name = zone
        .iana_name()
        .map(|name| format!(" {name}"))
        .unwrap_or_default();
    Some(format!("[Sent {sent}{name}]\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toronto() -> TimeZone {
        TimeZone::get("America/Toronto").unwrap()
    }

    #[test]
    fn a_message_says_when_it_was_sent_where_you_are() {
        assert_eq!(
            line("2026-12-22T19:05:41.123456Z", &toronto()).as_deref(),
            Some("[Sent Tuesday 2026-12-22 14:05 -05:00 America/Toronto]\n")
        );
        // The day is yours, not UTC's, and summer time has its own offset.
        assert_eq!(
            line("2026-07-02T02:30:00Z", &toronto()).as_deref(),
            Some("[Sent Wednesday 2026-07-01 22:30 -04:00 America/Toronto]\n")
        );
    }

    #[test]
    fn a_zone_without_a_name_shows_its_offset() {
        let zone = TimeZone::fixed(jiff::tz::offset(9));
        assert_eq!(
            line("2026-12-22T19:05:00Z", &zone).as_deref(),
            Some("[Sent Wednesday 2026-12-23 04:05 +09:00]\n")
        );
    }

    #[test]
    fn a_time_that_doesnt_parse_adds_nothing() {
        assert_eq!(line("", &toronto()), None);
        assert_eq!(line("yesterday", &toronto()), None);
    }
}
