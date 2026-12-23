//! Chrome for Testing updates (ticket 25). Chrome for Testing never
//! updates itself, so a scheduled job checks its release feed every 6
//! hours and opens a pull request that moves `toolchains/source.json` to
//! the new Stable build. When Google's release notes mark the release as
//! a security fix, the same pull request raises `min_chrome`, the oldest
//! build devices keep running. When no signed manifest follows a security
//! release within 2 working days, the job opens an issue for the
//! maintainers.
//!
//! The plan this module computes is pure: feeds and dates go in, and the
//! new source file, the pull request's title and body, and any issue come
//! out, so tests run it against recorded feeds and a fake clock.

use std::collections::BTreeMap;

use jiff::{Timestamp, Zoned, tz::TimeZone};

use super::manifest::{Document, Platform, Source, Tool, compare_versions};

/// The branch the job opens its pull request from, and pushes a second
/// move to while that pull request is open.
pub const BRANCH: &str = "toolchain-chrome-update";

/// How many working days a security release waits for a signed manifest.
pub const WORKING_DAYS: u32 = 2;

/// The Stable channel of Chrome for Testing, from
/// `last-known-good-versions-with-downloads.json`: its version and each
/// platform's Chrome download address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stable {
    pub version: String,
    /// Chrome's download address by Chrome for Testing platform name.
    pub downloads: BTreeMap<String, String>,
}

/// Reads the Stable channel of Chrome for Testing's feed.
pub fn parse_cft(json: &str) -> Result<Stable, String> {
    let value: serde_json::Value = serde_json::from_str(json)
        .map_err(|error| format!("the Chrome for Testing feed doesn't parse: {error}"))?;
    let stable = &value["channels"]["Stable"];
    let version = stable["version"]
        .as_str()
        .filter(|version| is_version(version))
        .ok_or("the Chrome for Testing feed names no Stable version")?
        .to_owned();
    let mut downloads = BTreeMap::new();
    for entry in stable["downloads"]["chrome"]
        .as_array()
        .ok_or("the Chrome for Testing feed lists no Chrome downloads")?
    {
        let (Some(platform), Some(url)) = (entry["platform"].as_str(), entry["url"].as_str())
        else {
            continue;
        };
        downloads.insert(platform.to_owned(), url.to_owned());
    }
    Ok(Stable { version, downloads })
}

/// A desktop Stable release from Chrome Releases' Atom feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// The version Google announced, such as `159.0.8154.58`, or the
    /// first one in a range like `159.0.8154.58/.59`.
    pub version: String,
    pub published: Timestamp,
    /// Google's notes mark it as a security fix.
    pub security: bool,
}

/// Reads Chrome Releases' Atom feed and returns its desktop Stable
/// channel updates, newest first. Early Stable, Beta, Dev, Extended
/// Stable, Android, iOS and ChromeOS entries are left out.
pub fn parse_releases(xml: &str) -> Result<Vec<Release>, String> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| format!("the release feed doesn't parse: {error}"))?;
    let mut releases = Vec::new();
    for entry in document
        .root_element()
        .children()
        .filter(|node| node.has_tag_name("entry"))
    {
        let text = |tag: &str| {
            entry
                .children()
                .find(|node| node.has_tag_name(tag))
                .map(|node| node.text().unwrap_or_default().trim().to_owned())
        };
        if text("title").as_deref() != Some("Stable Channel Update for Desktop") {
            continue;
        }
        let Some(published) = text("published").and_then(|when| when.parse::<Timestamp>().ok())
        else {
            continue;
        };
        let content = text("content").unwrap_or_default();
        let Some(version) = first_dotted_version(&content) else {
            continue;
        };
        let lower = content.to_ascii_lowercase();
        let security =
            lower.contains("security fixes") || lower.contains("security fix and reward");
        releases.push(Release {
            version,
            published,
            security,
        });
    }
    releases.sort_by_key(|release| std::cmp::Reverse(release.published));
    Ok(releases)
}

fn first_dotted_version(text: &str) -> Option<String> {
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() || ch == '.' {
            current.push(ch);
        } else {
            let candidate = current.trim_matches('.');
            let parts: Vec<&str> = candidate.split('.').collect();
            if parts.len() >= 3 && parts.iter().all(|part| !part.is_empty()) {
                return Some(candidate.to_owned());
            }
            current.clear();
        }
    }
    let candidate = current.trim_matches('.');
    let parts: Vec<&str> = candidate.split('.').collect();
    (parts.len() >= 3 && parts.iter().all(|part| !part.is_empty())).then(|| candidate.to_owned())
}

fn is_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() >= 2
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|ch| ch.is_ascii_digit()))
}

/// The Chrome for Testing platform that serves `platform`'s Chrome build.
fn cft_platform(platform: Platform) -> &'static str {
    match platform {
        Platform::MacosArm64 => "mac-arm64",
        Platform::MacosX64 => "mac-x64",
        Platform::WindowsX64 | Platform::WindowsArm64 => "win64",
        Platform::LinuxX64 => "linux64",
        Platform::LinuxArm64 => "linux-arm64",
    }
}

/// A signed manifest already published, and when it went out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    pub chrome: String,
    pub published_at: Timestamp,
}

/// What the job should do with its pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullRequest {
    None,
    Create,
    Update,
}

impl PullRequest {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Create => "create",
            Self::Update => "update",
        }
    }
}

/// An issue the job should open, unless one with its title is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub title: String,
    pub body: String,
}

/// What one run of the job does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The new `toolchains/source.json`, when the Stable build moved.
    pub source: Option<String>,
    /// The Chrome version the source pins before and after.
    pub from_chrome: String,
    pub to_chrome: String,
    pub from_min_chrome: String,
    pub to_min_chrome: String,
    /// The new source version, when it changed.
    pub source_version: u64,
    pub security: bool,
    pub pull_request: PullRequest,
    pub branch: &'static str,
    pub title: String,
    pub body: String,
    pub issue: Option<Issue>,
}

/// The first three parts of a version, which identify a Chrome release
/// across its platform builds: `159.0.8154.59` and `159.0.8154.58` are
/// the same release.
fn release_line(version: &str) -> String {
    version.split('.').take(3).collect::<Vec<_>>().join(".")
}

fn release_of<'a>(releases: &'a [Release], chrome: &str) -> Option<&'a Release> {
    let line = release_line(chrome);
    releases
        .iter()
        .find(|release| release_line(&release.version) == line)
}

/// Adds `days` working days (Monday to Friday) of 24 hours each to `start`.
pub fn add_working_days(start: Timestamp, days: u32) -> Timestamp {
    let mut when = start;
    let mut added = 0;
    while added < days {
        when = when
            .checked_add(jiff::Span::new().hours(24))
            .unwrap_or(when);
        let weekday = when.to_zoned(TimeZone::UTC).date().weekday();
        if !matches!(
            weekday,
            jiff::civil::Weekday::Saturday | jiff::civil::Weekday::Sunday
        ) {
            added += 1;
        }
    }
    when
}

/// Computes what the job does. `source` is `toolchains/source.json`, which
/// is the open pull request's copy when one is open. `published` is the
/// signed manifest in the `toolchain-manifest` release, if any. `now` is
/// the job's clock.
pub fn plan(
    source: &str,
    stable: &Stable,
    releases: &[Release],
    published: Option<&Published>,
    pull_request_open: bool,
    now: Timestamp,
) -> Result<Plan, String> {
    let mut document: Source = serde_json::from_str(source)
        .map_err(|error| format!("source.json doesn't parse: {error}"))?;
    let current = document
        .platforms
        .values()
        .find_map(|tools| tools.get(&Tool::Chrome))
        .map(|chrome| chrome.version.clone())
        .ok_or("source.json pins no Chrome")?;
    let from_min_chrome = document.min_chrome.clone();
    let release = release_of(releases, &stable.version);
    let security = release.is_some_and(|release| release.security);
    let mut to_min_chrome = from_min_chrome.clone();
    let mut updated = None;
    if stable.version != current {
        for (platform, tools) in &mut document.platforms {
            let Some(chrome) = tools.get_mut(&Tool::Chrome) else {
                continue;
            };
            let url = stable
                .downloads
                .get(cft_platform(*platform))
                .ok_or_else(|| {
                    format!("the Chrome for Testing feed lists no build for {platform}")
                })?;
            chrome.version = stable.version.clone();
            if let Some(part) = chrome.parts.first_mut() {
                part.url = url.clone();
            }
            // A publisher that states no SHA-256 for the new build leaves
            // none; the build measures BLAKE3 itself.
            for part in &mut chrome.parts {
                part.sha256 = None;
            }
        }
        document.version += 1;
        if security {
            document.min_chrome = stable.version.clone();
            to_min_chrome = stable.version.clone();
        }
        let mut text =
            serde_json::to_string_pretty(&document).map_err(|error| error.to_string())?;
        text.push('\n');
        updated = Some(text);
    }
    let pull_request = match (&updated, pull_request_open) {
        (Some(_), false) => PullRequest::Create,
        (Some(_), true) => PullRequest::Update,
        (None, _) => PullRequest::None,
    };
    let title = if updated.is_some() {
        format!("Update Chrome for Testing to {}", stable.version)
    } else {
        String::new()
    };
    let mut body = String::new();
    if updated.is_some() {
        body.push_str(&format!(
            "Chrome for Testing's Stable channel moved from `{current}` to `{}`.\n\n",
            stable.version
        ));
        if security {
            body.push_str(&format!(
                "Google's release notes mark this release as a security fix, so this pull request also raises `min_chrome` from `{from_min_chrome}` to `{}`. Orbs' browsers below `min_chrome` restart on the new build at their next step boundary.\n\n",
                stable.version
            ));
        }
        if let Some(release) = release {
            body.push_str(&format!(
                "Chrome Releases announced the release on {}.\n\n",
                release.published.strftime("%Y-%m-%d")
            ));
        }
        body.push_str(&format!(
            "It raises the source to version {} and updates each platform's Chrome build and download address. The `Toolchains` workflow builds the manifest and checks the hashes on every platform.\n\nOnce this passes, merge it and tag the merge on `main` with `toolchains-{}`; a maintainer approves the `sign` job, and devices fetch the new manifest within a day. `docs/releasing.md` describes the steps.\n",
            document.version, document.version
        ));
    }
    let mut issue = None;
    let mut waiting: Vec<&Release> = releases
        .iter()
        .filter(|release| release.security)
        .filter(|release| {
            // A manifest signed after the release can still pin an older
            // Chrome, so only the version it pins counts.
            published.is_none_or(|published| {
                compare_versions(&published.chrome, &release.version).is_lt()
            })
        })
        .filter(|release| {
            let deadline = add_working_days(release.published, WORKING_DAYS);
            now >= deadline
        })
        .collect();
    waiting.sort_by_key(|release| release.published);
    if let Some(release) = waiting.first() {
        let deadline = add_working_days(release.published, WORKING_DAYS);
        let title = format!(
            "Chrome {} security release has no signed toolchain manifest",
            release.version
        );
        let body = format!(
            "Chrome Releases announced Chrome {} on {}, and the notes mark it as a security fix. {} working days passed on {}, and the latest signed toolchain manifest {}.\n\nOrbs' browsers keep running on the build the manifest pins until a new manifest publishes. Check the `Chrome updates` workflow run, merge its pull request, tag the merge with `toolchains-<version>`, and approve the `sign` job. `docs/releasing.md` describes the steps.\n",
            release.version,
            release.published.strftime("%Y-%m-%d"),
            WORKING_DAYS,
            deadline.strftime("%Y-%m-%d"),
            match published {
                Some(published) => format!(
                    "still pins Chrome {} (published {})",
                    published.chrome,
                    published.published_at.strftime("%Y-%m-%d")
                ),
                None => "wasn't found".to_owned(),
            }
        );
        issue = Some(Issue { title, body });
    }
    Ok(Plan {
        source: updated,
        from_chrome: current,
        to_chrome: stable.version.clone(),
        from_min_chrome,
        to_min_chrome,
        source_version: document.version,
        security,
        pull_request,
        branch: BRANCH,
        title,
        body,
        issue,
    })
}

/// The report the job's workflow reads, as JSON.
pub fn report(plan: &Plan) -> serde_json::Value {
    serde_json::json!({
        "changed": plan.source.is_some(),
        "fromChrome": plan.from_chrome,
        "toChrome": plan.to_chrome,
        "fromMinChrome": plan.from_min_chrome,
        "toMinChrome": plan.to_min_chrome,
        "security": plan.security,
        "sourceVersion": plan.source_version,
        "pullRequest": plan.pull_request.as_str(),
        "branch": plan.branch,
        "title": plan.title,
        "body": plan.body,
        "issue": plan.issue.as_ref().map(|issue| serde_json::json!({
            "title": issue.title,
            "body": issue.body,
        })),
    })
}

/// The current date and time, as the job's clock reads it.
pub fn now() -> Timestamp {
    Timestamp::now()
}

/// A timestamp for a log line.
pub fn describe(timestamp: Timestamp) -> String {
    let zoned: Zoned = timestamp.to_zoned(TimeZone::UTC);
    zoned.strftime("%Y-%m-%d %H:%M UTC").to_string()
}

/// `source_version` of a source text, for a test or a log line.
pub fn source_version(source: &str) -> Option<u64> {
    serde_json::from_str::<Document<super::manifest::SourcePart>>(source)
        .ok()
        .map(|document| document.version)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A copy, because each Chrome update changes `toolchains/source.json`.
    const SOURCE: &str = include_str!("../../tests/fixtures/chrome/source-159.json");
    const CFT_159: &str = include_str!("../../tests/fixtures/chrome/cft-159.json");
    const RELEASES: &str = include_str!("../../tests/fixtures/chrome/releases-desktop.xml");

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn moved(version: &str) -> Stable {
        let mut stable = parse_cft(CFT_159).unwrap();
        stable.version = version.to_owned();
        for url in stable.downloads.values_mut() {
            *url = url.replace("159.0.8154.59", version);
        }
        stable
    }

    fn release_xml(entries: &[(&str, &str, bool)]) -> String {
        let mut feed =
            String::from("<?xml version=\"1.0\"?><feed xmlns=\"http://www.w3.org/2005/Atom\">");
        for (title, published, security) in entries {
            let version = published_version(published);
            let notes = if *security {
                format!(
                    "Chrome {version} for Windows, Mac and Linux contains a number of fixes. Security Fixes and Rewards. This update includes 12 security fixes."
                )
            } else {
                format!(
                    "Chrome {version} for Windows, Mac and Linux contains a number of fixes and improvements -- a list of changes is available in the log."
                )
            };
            feed.push_str(&format!(
                "<entry><title>{title}</title><published>{published}</published><content type=\"html\">{notes}</content></entry>"
            ));
        }
        feed.push_str("</feed>");
        feed
    }

    fn published_version(_published: &str) -> &'static str {
        "160.0.8195.19"
    }

    /// Stable moved: the job writes the expected manifest change and asks
    /// for one pull request. No move: it does nothing.
    #[test]
    fn a_stable_move_updates_the_source_and_opens_one_pull_request() {
        let stable = parse_cft(CFT_159).unwrap();
        let releases = parse_releases(RELEASES).unwrap();
        let now = at("2026-12-14T16:00:00Z");
        // The source already pins 159.0.8154.59, and a signed manifest
        // followed its security release: nothing to do.
        let published = Published {
            chrome: "159.0.8154.59".to_owned(),
            published_at: at("2026-12-10T10:00:00Z"),
        };
        let idle = plan(SOURCE, &stable, &releases, Some(&published), false, now).unwrap();
        assert_eq!(idle.pull_request, PullRequest::None);
        assert!(idle.source.is_none());
        assert!(idle.issue.is_none());

        // Stable moved to 160.0.8195.19; the notes call it a security fix.
        let new = moved("160.0.8195.19");
        let feed = release_xml(&[(
            "Stable Channel Update for Desktop",
            "2026-12-14T12:00:00Z",
            true,
        )]);
        let releases = parse_releases(&feed).unwrap();
        let moved_plan = plan(SOURCE, &new, &releases, None, false, now).unwrap();
        assert_eq!(moved_plan.pull_request, PullRequest::Create);
        assert_eq!(moved_plan.branch, "toolchain-chrome-update");
        assert_eq!(moved_plan.from_chrome, "159.0.8154.59");
        assert_eq!(moved_plan.to_chrome, "160.0.8195.19");
        assert_eq!(moved_plan.source_version, 2);
        assert!(moved_plan.security);
        assert!(!moved_plan.title.is_empty() && moved_plan.body.contains("min_chrome"));
        let updated: Source = serde_json::from_str(moved_plan.source.as_ref().unwrap()).unwrap();
        assert_eq!(updated.version, 2);
        assert_eq!(updated.min_chrome, "160.0.8195.19");
        for (platform, tools) in &updated.platforms {
            let chrome = &tools[&Tool::Chrome];
            assert_eq!(chrome.version, "160.0.8195.19");
            assert!(
                chrome.parts[0].url.contains("160.0.8195.19"),
                "{platform}: {}",
                chrome.parts[0].url
            );
        }
        // Python and Node stay as they were.
        let before: Source = serde_json::from_str(SOURCE).unwrap();
        assert_eq!(
            updated.platforms[&Platform::MacosArm64][&Tool::Python],
            before.platforms[&Platform::MacosArm64][&Tool::Python]
        );
        let windows = &updated.platforms[&Platform::WindowsArm64][&Tool::Chrome];
        assert!(
            windows.parts[0].url.contains("/win64/"),
            "{}",
            windows.parts[0].url
        );

        // A move without a security fix leaves min_chrome alone.
        let feed = release_xml(&[(
            "Stable Channel Update for Desktop",
            "2026-12-14T12:00:00Z",
            false,
        )]);
        let releases = parse_releases(&feed).unwrap();
        let plain = plan(SOURCE, &new, &releases, None, false, now).unwrap();
        assert!(!plain.security);
        assert_eq!(plain.to_min_chrome, "159.0.8154.59");
        let updated: Source = serde_json::from_str(plain.source.as_ref().unwrap()).unwrap();
        assert_eq!(updated.min_chrome, "159.0.8154.59");
    }

    /// A second move before the pull request merges updates the same pull
    /// request, with the next source version.
    #[test]
    fn a_second_move_updates_the_same_pull_request() {
        let now = at("2026-12-14T16:00:00Z");
        let feed = release_xml(&[(
            "Stable Channel Update for Desktop",
            "2026-12-14T12:00:00Z",
            false,
        )]);
        let releases = parse_releases(&feed).unwrap();
        let first = plan(SOURCE, &moved("160.0.8195.19"), &releases, None, false, now).unwrap();
        assert_eq!(first.pull_request, PullRequest::Create);
        // The open pull request's branch now holds the first move. Stable
        // moves again.
        let branch_source = first.source.clone().unwrap();
        let feed = release_xml(&[(
            "Stable Channel Update for Desktop",
            "2026-12-14T15:30:00Z",
            false,
        )]);
        // The same feed's entry names 160; a second feed names 161.
        let mut again = release_xml(&[(
            "Stable Channel Update for Desktop",
            "2026-12-14T15:30:00Z",
            false,
        )]);
        again = again.replace("160.0.8195.19", "161.0.8212.0");
        let releases = parse_releases(&again).unwrap();
        let second = plan(
            &branch_source,
            &moved("161.0.8212.0"),
            &releases,
            None,
            true,
            now,
        )
        .unwrap();
        let _ = feed;
        assert_eq!(second.pull_request, PullRequest::Update);
        assert_eq!(second.branch, first.branch);
        assert_eq!(second.source_version, 3);
        assert_eq!(second.from_chrome, "160.0.8195.19");
        assert_eq!(second.to_chrome, "161.0.8212.0");
        // No move, with a pull request open, touches nothing.
        let idle = plan(
            &branch_source,
            &moved("160.0.8195.19"),
            &parse_releases(&release_xml(&[(
                "Stable Channel Update for Desktop",
                "2026-12-14T12:00:00Z",
                false,
            )]))
            .unwrap(),
            None,
            true,
            now,
        )
        .unwrap();
        assert_eq!(idle.pull_request, PullRequest::None);
    }

    /// A Stable security release with no signed manifest after 2 working
    /// days opens an issue; a signed manifest that follows it closes the
    /// question, and the clock counts only working days.
    #[test]
    fn a_security_release_without_a_signed_manifest_opens_an_issue() {
        let releases = parse_releases(RELEASES).unwrap();
        let security = releases
            .iter()
            .find(|release| release.security)
            .expect("the recorded feed has a security release");
        assert_eq!(release_line(&security.version), "159.0.8154");
        // Tuesday 8 December 2026, 20:08 UTC; two working days end on
        // Thursday 10 December, 20:08 UTC.
        assert_eq!(security.published, at("2026-12-08T20:08:25.807Z"));
        let deadline = add_working_days(security.published, WORKING_DAYS);
        assert_eq!(deadline, at("2026-12-10T20:08:25.807Z"));
        let stable = parse_cft(CFT_159).unwrap();

        let before = plan(
            SOURCE,
            &stable,
            &releases,
            None,
            false,
            at("2026-12-10T08:00:00Z"),
        )
        .unwrap();
        assert!(before.issue.is_none());
        let after = plan(
            SOURCE,
            &stable,
            &releases,
            None,
            false,
            at("2026-12-11T09:00:00Z"),
        )
        .unwrap();
        let issue = after.issue.expect("an issue after 2 working days");
        assert!(
            issue.title.contains("Chrome 159.0.8154.58"),
            "{}",
            issue.title
        );
        assert!(issue.body.contains("2026-12-08"), "{}", issue.body);

        // A signed manifest with the release's build closes it.
        let followed = Published {
            chrome: "159.0.8154.59".to_owned(),
            published_at: at("2026-12-09T10:00:00Z"),
        };
        let quiet = plan(
            SOURCE,
            &stable,
            &releases,
            Some(&followed),
            false,
            at("2026-12-11T09:00:00Z"),
        )
        .unwrap();
        assert!(quiet.issue.is_none());
        // An older manifest doesn't.
        let old = Published {
            chrome: "158.0.8127.135".to_owned(),
            published_at: at("2026-12-01T10:00:00Z"),
        };
        let open = plan(
            SOURCE,
            &stable,
            &releases,
            Some(&old),
            false,
            at("2026-12-11T09:00:00Z"),
        )
        .unwrap();
        assert!(open.issue.is_some());
        // Nor does one signed after the release that still pins an older
        // Chrome.
        let late = Published {
            published_at: at("2026-12-09T10:00:00Z"),
            ..old
        };
        let open = plan(
            SOURCE,
            &stable,
            &releases,
            Some(&late),
            false,
            at("2026-12-11T09:00:00Z"),
        )
        .unwrap();
        assert!(open.issue.is_some());

        // A Friday release waits until Tuesday.
        let friday = at("2026-12-11T15:00:00Z");
        assert_eq!(add_working_days(friday, 2), at("2026-12-15T15:00:00Z"));
    }

    #[test]
    fn the_chrome_for_testing_feed_maps_platforms() {
        let stable = parse_cft(CFT_159).unwrap();
        assert_eq!(stable.version, "159.0.8154.59");
        assert!(stable.downloads["linux-arm64"].contains("linux-arm64"));
        assert!(stable.downloads["win64"].contains("win64"));
        assert_eq!(release_line("159.0.8154.58"), release_line("159.0.8154.59"));
        assert_eq!(describe(at("2026-12-14T16:00:00Z")), "2026-12-14 16:00 UTC");
    }
}
