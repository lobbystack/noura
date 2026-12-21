//! The toolchain manifest: per platform, the exact builds of Chrome for
//! Testing, Python, uv, Node and optional componentize-qjs, each with its
//! download address, size, BLAKE3 hash and how to unpack it, signed with
//! Noura's manifest key.
//!
//! `toolchains/source.json` in the repository holds the same document
//! without sizes and hashes; the `noura-toolchains build` command fills
//! them in.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// The manifest format this build reads.
pub const MANIFEST_FORMAT: u32 = 1;

/// The largest manifest the client accepts.
pub const MAX_MANIFEST_BYTES: usize = 1 << 20;

/// A platform the manifest pins toolchains for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Platform {
    #[serde(rename = "macos-arm64")]
    MacosArm64,
    #[serde(rename = "macos-x64")]
    MacosX64,
    #[serde(rename = "windows-x64")]
    WindowsX64,
    #[serde(rename = "windows-arm64")]
    WindowsArm64,
    #[serde(rename = "linux-x64")]
    LinuxX64,
    #[serde(rename = "linux-arm64")]
    LinuxArm64,
}

impl Platform {
    pub const ALL: [Platform; 6] = [
        Self::MacosArm64,
        Self::MacosX64,
        Self::WindowsX64,
        Self::WindowsArm64,
        Self::LinuxX64,
        Self::LinuxArm64,
    ];

    /// The platform this build runs on, if the manifest covers it.
    pub fn current() -> Option<Self> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("macos", "aarch64") => Some(Self::MacosArm64),
            ("macos", "x86_64") => Some(Self::MacosX64),
            ("windows", "x86_64") => Some(Self::WindowsX64),
            ("windows", "aarch64") => Some(Self::WindowsArm64),
            ("linux", "x86_64") => Some(Self::LinuxX64),
            ("linux", "aarch64") => Some(Self::LinuxArm64),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::MacosArm64 => "macos-arm64",
            Self::MacosX64 => "macos-x64",
            Self::WindowsX64 => "windows-x64",
            Self::WindowsArm64 => "windows-arm64",
            Self::LinuxX64 => "linux-x64",
            Self::LinuxArm64 => "linux-arm64",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|platform| platform.name() == name)
    }

    pub fn is_windows(self) -> bool {
        matches!(self, Self::WindowsX64 | Self::WindowsArm64)
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A toolchain the manifest pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Chrome,
    Python,
    Uv,
    Node,
    #[serde(rename = "componentize-qjs")]
    ComponentizeQjs,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Self::Chrome => "Chrome",
            Self::Python => "Python",
            Self::Uv => "uv",
            Self::Node => "Node",
            Self::ComponentizeQjs => "componentize-qjs",
        }
    }
}

impl fmt::Display for Tool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// How a downloaded part unpacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArchiveFormat {
    #[serde(rename = "zip")]
    Zip,
    #[serde(rename = "tar.gz")]
    TarGz,
}

/// One download of a signed manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// An `https://` address.
    pub url: String,
    /// The exact size in bytes.
    pub size: u64,
    /// The BLAKE3 hash of the download, as 64 lowercase hexadecimal digits.
    pub blake3: String,
    pub format: ArchiveFormat,
    /// The folder inside the toolchain's folder to unpack into, with `/`
    /// between names. Empty for the toolchain's folder itself.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub into: String,
}

/// One download as the source file lists it, before the build measures
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcePart {
    pub url: String,
    pub format: ArchiveFormat,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub into: String,
    /// The SHA-256 hash the publisher states, which the build checks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

/// One toolchain for one platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Toolchain<P> {
    /// The version the toolchain reports, such as `3.13.18`.
    pub version: String,
    /// The program to run, relative to the toolchain's folder, with `/`
    /// between names.
    pub executable: String,
    /// For Windows' embeddable Python: the folder, relative to the
    /// toolchain's, that its `._pth` file gains, with `import site`, so
    /// `pip` and packages load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site_packages: Option<String>,
    pub parts: Vec<P>,
}

/// A manifest, or its source when `P` is [`SourcePart`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document<P> {
    /// [`MANIFEST_FORMAT`].
    pub format: u32,
    /// Grows with each published manifest. A client never accepts one
    /// older than the one it holds.
    pub version: u64,
    /// The oldest Chrome a run may keep using (ticket 25).
    pub min_chrome: String,
    /// The hosts the egress proxy lets every command reach.
    pub package_indexes: Vec<String>,
    pub platforms: BTreeMap<Platform, BTreeMap<Tool, Toolchain<P>>>,
}

/// A signed manifest.
pub type Manifest = Document<Part>;

/// The manifest's source file.
pub type Source = Document<SourcePart>;

impl Toolchain<Part> {
    /// The toolchain's identity: the BLAKE3 hash of its entry, which names
    /// its folder in the cache, `toolchains/<id>/`.
    pub fn id(&self) -> String {
        let bytes = serde_json::to_vec(self).expect("a toolchain serializes");
        blake3::hash(&bytes).to_hex().to_string()
    }
}

impl Manifest {
    /// The toolchain `tool` for `platform`, if the manifest pins one.
    pub fn toolchain(&self, platform: Platform, tool: Tool) -> Option<&Toolchain<Part>> {
        self.platforms.get(&platform)?.get(&tool)
    }
}

/// Why a manifest was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ManifestError {
    #[error("the manifest's signature doesn't verify under Noura's manifest key")]
    BadSignature,
    #[error("the manifest key isn't a minisign public key")]
    BadKey,
    #[error("the manifest is larger than 1 MiB")]
    TooLarge,
    #[error("the manifest doesn't parse: {0}")]
    Parse(String),
    #[error("the manifest is invalid: {0}")]
    Invalid(String),
    #[error("the manifest's format {0} is newer than this build reads")]
    UnknownFormat(u32),
    #[error(
        "the manifest's version {offered} is older than version {held}, which this device holds"
    )]
    Rollback { offered: u64, held: u64 },
    #[error("the manifest repeats version {0} with other contents")]
    ChangedVersion(u64),
}

/// Loosened checks, for tests.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VerifyOptions {
    /// Accepts `http://` addresses on loopback, for tests' local servers.
    pub allow_loopback_http: bool,
}

/// Checks `signature` (a minisign signature file's text) over `bytes`
/// with `public_key` (the base64 key line, or a whole `.pub` file), then
/// parses and checks the manifest.
pub fn verify(bytes: &[u8], signature: &str, public_key: &str) -> Result<Manifest, ManifestError> {
    verify_with(bytes, signature, public_key, VerifyOptions::default())
}

/// [`verify`] with `options`.
pub fn verify_with(
    bytes: &[u8],
    signature: &str,
    public_key: &str,
    options: VerifyOptions,
) -> Result<Manifest, ManifestError> {
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(ManifestError::TooLarge);
    }
    let key = parse_public_key(public_key)?;
    let signature =
        minisign_verify::Signature::decode(signature).map_err(|_| ManifestError::BadSignature)?;
    key.verify(bytes, &signature, false)
        .map_err(|_| ManifestError::BadSignature)?;
    let manifest: Manifest =
        serde_json::from_slice(bytes).map_err(|error| ManifestError::Parse(error.to_string()))?;
    check_with(&manifest, options)?;
    Ok(manifest)
}

fn parse_public_key(text: &str) -> Result<minisign_verify::PublicKey, ManifestError> {
    let text = text.trim();
    minisign_verify::PublicKey::from_base64(text)
        .or_else(|_| minisign_verify::PublicKey::decode(text))
        .map_err(|_| ManifestError::BadKey)
}

/// Whether `offered` may replace `held`: a newer version replaces it, the
/// same version with the same contents changes nothing, and anything else
/// fails.
pub fn accept(held: Option<&Manifest>, offered: &Manifest) -> Result<bool, ManifestError> {
    let Some(held) = held else {
        return Ok(true);
    };
    if offered.version < held.version {
        return Err(ManifestError::Rollback {
            offered: offered.version,
            held: held.version,
        });
    }
    if offered.version == held.version {
        return if offered == held {
            Ok(false)
        } else {
            Err(ManifestError::ChangedVersion(offered.version))
        };
    }
    Ok(true)
}

/// Checks a manifest's fields beyond what parsing checks.
pub fn check(manifest: &Manifest) -> Result<(), ManifestError> {
    check_with(manifest, VerifyOptions::default())
}

fn check_with(manifest: &Manifest, options: VerifyOptions) -> Result<(), ManifestError> {
    check_document(manifest, |part| {
        check_url(&part.url, options)?;
        check_relative("into", &part.into, true)?;
        if part.size == 0 {
            return Err(invalid(format!("{} has no size", part.url)));
        }
        if !is_hex(&part.blake3, 64) {
            return Err(invalid(format!("{} has no BLAKE3 hash", part.url)));
        }
        Ok(())
    })
}

/// Checks a source file's fields.
pub fn check_source(source: &Source) -> Result<(), ManifestError> {
    check_document(source, |part| {
        check_url(&part.url, VerifyOptions::default())?;
        check_relative("into", &part.into, true)?;
        if let Some(sha256) = &part.sha256
            && !is_hex(sha256, 64)
        {
            return Err(invalid(format!(
                "{} has a malformed SHA-256 hash",
                part.url
            )));
        }
        Ok(())
    })
}

fn check_document<P>(
    document: &Document<P>,
    check_part: impl Fn(&P) -> Result<(), ManifestError>,
) -> Result<(), ManifestError> {
    if document.format != MANIFEST_FORMAT {
        return Err(ManifestError::UnknownFormat(document.format));
    }
    if !is_version(&document.min_chrome) {
        return Err(invalid("min_chrome isn't a version".into()));
    }
    for host in &document.package_indexes {
        if !is_host(host) {
            return Err(invalid(format!("{host:?} isn't a host name")));
        }
    }
    for (platform, tools) in &document.platforms {
        for required in [Tool::Chrome, Tool::Python, Tool::Node] {
            if !tools.contains_key(&required) {
                return Err(invalid(format!("{platform} has no {required}")));
            }
        }
        for (tool, toolchain) in tools {
            if !is_version(&toolchain.version) {
                return Err(invalid(format!("{platform} {tool} has no version")));
            }
            check_relative("executable", &toolchain.executable, false)?;
            if let Some(site) = &toolchain.site_packages {
                check_relative("site_packages", site, false)?;
            }
            if toolchain.parts.is_empty() {
                return Err(invalid(format!(
                    "{platform} {tool} has nothing to download"
                )));
            }
            for part in &toolchain.parts {
                check_part(part)?;
            }
        }
    }
    Ok(())
}

fn invalid(detail: String) -> ManifestError {
    ManifestError::Invalid(detail)
}

fn check_url(url: &str, options: VerifyOptions) -> Result<(), ManifestError> {
    let loopback = options.allow_loopback_http
        && ["http://127.0.0.1:", "http://localhost:", "http://[::1]:"]
            .iter()
            .any(|prefix| url.starts_with(prefix));
    let rest = url
        .strip_prefix("https://")
        .or_else(|| loopback.then(|| url.split_once("://").map_or("", |(_, rest)| rest)))
        .ok_or_else(|| invalid(format!("{url} isn't an https:// address")))?;
    if rest.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(invalid(format!("{url:?} isn't an address")));
    }
    Ok(())
}

/// A relative path with `/` between plain names: no `..`, `.`, empty
/// names, backslashes or drive letters.
fn check_relative(field: &str, path: &str, may_be_empty: bool) -> Result<(), ManifestError> {
    if path.is_empty() {
        return if may_be_empty {
            Ok(())
        } else {
            Err(invalid(format!("{field} is empty")))
        };
    }
    let fine = path.split('/').all(|name| {
        !name.is_empty() && name != "." && name != ".." && !name.contains(['\\', ':', '\0'])
    });
    if fine {
        Ok(())
    } else {
        Err(invalid(format!("{field} {path:?} isn't a relative path")))
    }
}

fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Dot-separated numbers, such as `159.0.8154.59`.
fn is_version(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text
            .split('.')
            .all(|piece| !piece.is_empty() && piece.bytes().all(|b| b.is_ascii_digit()))
}

fn is_host(host: &str) -> bool {
    host.len() <= 253
        && host.split('.').count() >= 2
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// Compares two dotted versions number by number.
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let numbers = |text: &str| -> Vec<u64> {
        text.split('.')
            .map(|piece| piece.parse().unwrap_or(0))
            .collect()
    };
    numbers(a).cmp(&numbers(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_key_this_build_carries_parses() {
        let key = crate::toolchains::MANIFEST_PUBLIC_KEY.expect("a manifest key");
        assert!(key.starts_with("RW"), "{key}");
        assert!(parse_public_key(key).is_ok(), "{key}");
    }

    #[test]
    fn versions_compare_by_number() {
        use std::cmp::Ordering;
        assert_eq!(
            compare_versions("159.0.8154.59", "159.0.8154.100"),
            Ordering::Less
        );
        assert_eq!(
            compare_versions("160.0.0.1", "159.9.9.9"),
            Ordering::Greater
        );
        assert_eq!(compare_versions("3.13.18", "3.13.18"), Ordering::Equal);
    }

    #[test]
    fn relative_paths_stay_inside() {
        for good in ["python/bin/python3", "Lib/site-packages", "a"] {
            assert!(check_relative("x", good, false).is_ok(), "{good}");
        }
        for bad in ["/abs", "../up", "a/../b", "a//b", "a\\b", "C:/x", "./a", ""] {
            assert!(check_relative("x", bad, false).is_err(), "{bad}");
        }
    }

    #[test]
    fn platforms_round_trip_their_names() {
        for platform in Platform::ALL {
            assert_eq!(Platform::parse(platform.name()), Some(platform));
            let json = serde_json::to_string(&platform).unwrap();
            assert_eq!(json, format!("\"{}\"", platform.name()));
        }
    }

    #[test]
    fn componentize_qjs_is_optional_and_pinned_in_source_json() {
        assert_eq!(
            serde_json::to_string(&Tool::ComponentizeQjs).unwrap(),
            "\"componentize-qjs\""
        );
        assert_eq!(
            serde_json::from_str::<Tool>("\"componentize-qjs\"").unwrap(),
            Tool::ComponentizeQjs
        );
        let raw = include_str!("../../../../toolchains/source.json");
        let source: Source = serde_json::from_str(raw).expect("source.json parses");
        check_source(&source).expect("source.json passes validation");
        for platform in Platform::ALL {
            let tools = source.platforms.get(&platform).expect("platform present");
            let tool = tools
                .get(&Tool::ComponentizeQjs)
                .expect("componentize-qjs pinned");
            assert_eq!(tool.version, "0.6.2");
            assert_eq!(tool.parts.len(), 1);
            assert!(tool.parts[0].sha256.is_some());
        }
        // Existing signed manifests without componentize-qjs stay valid.
        let mut without = source;
        for tools in without.platforms.values_mut() {
            tools.remove(&Tool::ComponentizeQjs);
        }
        check_source(&without).expect("manifest without componentize-qjs stays valid");
    }
}
