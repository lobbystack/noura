//! Builds, signs, checks and prefetches Noura's toolchain manifest.
//!
//! ```text
//! noura-toolchains build <source.json> <manifest.json> [--platform <name>]...
//! noura-toolchains sign <manifest.json> <manifest.json.minisig>
//! noura-toolchains verify <manifest.json> <manifest.json.minisig> [--public-key <key>]
//! noura-toolchains keygen <folder>
//! noura-toolchains prefetch <platform> <app-data> [--manifest-url <url>] [--public-key <key>]
//! noura-toolchains chrome-update <source.json> <cft.json> <releases.xml> [--out <source.json>]
//!     [--report <report.json>] [--now <rfc3339>] [--published <manifest.json>]
//!     [--published-at <rfc3339>] [--open-pr true|false]
//! ```
//!
//! `build` downloads every part the source names, checks the SHA-256
//! hash the source states, and writes the manifest with each part's size
//! and BLAKE3 hash. `sign` reads the minisign secret key from
//! `NOURA_TOOLCHAIN_MANIFEST_KEY` and its password, if any, from
//! `NOURA_TOOLCHAIN_MANIFEST_KEY_PASSWORD`. `keygen` writes a key pair
//! without a password, `manifest.key` and `manifest.pub`, into a folder
//! that holds neither, and prints the public key. `--public-key` takes
//! the key's base64 line or a path to its `.pub` file.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use orb_runtime::toolchains::chrome_update;
use orb_runtime::toolchains::manifest::{self, Document, Part, Source, Tool, Toolchain};
use orb_runtime::toolchains::{ClientOptions, MANIFEST_PUBLIC_KEY, Platform, ToolchainClient};
use sha2::Digest;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a Tokio runtime");
    match runtime.block_on(run(&args)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("noura-toolchains: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(args: &[String]) -> Result<(), String> {
    let (command, rest) = args.split_first().ok_or_else(usage)?;
    let (positional, options) = split_options(rest)?;
    let positional: Vec<&str> = positional.iter().map(String::as_str).collect();
    match (command.as_str(), positional.as_slice()) {
        ("build", [source, out]) => {
            let platforms = options
                .get("platform")
                .map(|names| {
                    names
                        .iter()
                        .map(|name| Platform::parse(name).ok_or(format!("unknown platform {name}")))
                        .collect::<Result<Vec<_>, _>>()
                })
                .transpose()?;
            build(Path::new(source), Path::new(out), platforms).await
        }
        ("sign", [manifest, out]) => sign(Path::new(manifest), Path::new(out)),
        ("verify", [manifest, signature]) => {
            let key = public_key(&options)?;
            let bytes = read(manifest)?;
            let signature = String::from_utf8(read(signature)?).map_err(|e| e.to_string())?;
            let checked = manifest::verify(&bytes, &signature, &key).map_err(|e| e.to_string())?;
            println!("manifest version {} verifies", checked.version);
            Ok(())
        }
        ("keygen", [folder]) => keygen(Path::new(folder)),
        ("chrome-update", [source, cft, releases]) => chrome_update(
            Path::new(source),
            Path::new(cft),
            Path::new(releases),
            &options,
        ),
        ("prefetch", [platform, app_data]) => {
            let platform =
                Platform::parse(platform).ok_or(format!("unknown platform {platform}"))?;
            let mut client_options = ClientOptions {
                public_key: Some(public_key(&options)?),
                ..ClientOptions::default()
            };
            if let Some(url) = options.get("manifest-url").and_then(|urls| urls.last()) {
                client_options.manifest_url = url.clone();
                client_options.signature_url = format!("{url}.minisig");
            }
            let client = ToolchainClient::open(Path::new(app_data), client_options)
                .map_err(|e| e.to_string())?;
            for installed in client.prefetch(platform).await.map_err(|e| e.to_string())? {
                println!(
                    "{} {} {}",
                    installed.tool,
                    installed.version,
                    installed.executable.display()
                );
            }
            Ok(())
        }
        _ => Err(usage()),
    }
}

fn usage() -> String {
    "usage: noura-toolchains build|sign|verify|keygen|prefetch …; see the source for arguments"
        .into()
}

type Options = HashMap<String, Vec<String>>;

fn split_options(args: &[String]) -> Result<(Vec<String>, Options), String> {
    let mut positional = Vec::new();
    let mut options: Options = HashMap::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if let Some(name) = arg.strip_prefix("--") {
            let value = iter.next().ok_or(format!("--{name} needs a value"))?;
            options
                .entry(name.to_owned())
                .or_default()
                .push(value.clone());
        } else {
            positional.push(arg.clone());
        }
    }
    Ok((positional, options))
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("couldn't read {path}: {error}"))
}

/// The key from `--public-key`, or the one this build carries.
fn public_key(options: &Options) -> Result<String, String> {
    if let Some(key) = options.get("public-key").and_then(|keys| keys.last()) {
        return Ok(match std::fs::read_to_string(key) {
            Ok(file) => file,
            Err(_) => key.clone(),
        });
    }
    MANIFEST_PUBLIC_KEY
        .map(str::to_owned)
        .ok_or_else(|| "this build has no manifest key; pass --public-key".into())
}

/// What one download measured.
#[derive(Clone)]
struct Measured {
    size: u64,
    blake3: String,
}

async fn build(source: &Path, out: &Path, only: Option<Vec<Platform>>) -> Result<(), String> {
    let text = std::fs::read(source).map_err(|e| format!("couldn't read the source: {e}"))?;
    let source: Source = serde_json::from_slice(&text).map_err(|e| e.to_string())?;
    manifest::check_source(&source).map_err(|e| e.to_string())?;
    let http = reqwest::Client::builder()
        .user_agent(concat!("noura-toolchains/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;
    let mut measured: HashMap<String, Measured> = HashMap::new();
    let mut platforms = BTreeMap::new();
    for (platform, tools) in &source.platforms {
        if only.as_ref().is_some_and(|only| !only.contains(platform)) {
            continue;
        }
        let mut built = BTreeMap::new();
        for (tool, toolchain) in tools {
            let mut parts = Vec::new();
            for part in &toolchain.parts {
                let found = match measured.get(&part.url) {
                    Some(found) => found.clone(),
                    None => {
                        eprintln!("downloading {}", part.url);
                        let found = measure(&http, &part.url, part.sha256.as_deref()).await?;
                        measured.insert(part.url.clone(), found.clone());
                        found
                    }
                };
                parts.push(Part {
                    url: part.url.clone(),
                    size: found.size,
                    blake3: found.blake3,
                    format: part.format,
                    into: part.into.clone(),
                });
            }
            built.insert(
                *tool,
                Toolchain {
                    version: toolchain.version.clone(),
                    executable: toolchain.executable.clone(),
                    site_packages: toolchain.site_packages.clone(),
                    parts,
                },
            );
        }
        platforms.insert(*platform, built);
    }
    let document = Document {
        format: source.format,
        version: source.version,
        min_chrome: source.min_chrome.clone(),
        package_indexes: source.package_indexes.clone(),
        platforms,
    };
    manifest::check(&document).map_err(|e| e.to_string())?;
    let mut json = serde_json::to_string_pretty(&document).map_err(|e| e.to_string())?;
    json.push('\n');
    std::fs::write(out, json).map_err(|e| format!("couldn't write the manifest: {e}"))?;
    eprintln!(
        "wrote manifest version {} to {}",
        document.version,
        out.display()
    );
    Ok(())
}

async fn measure(
    http: &reqwest::Client,
    url: &str,
    sha256: Option<&str>,
) -> Result<Measured, String> {
    let mut response = http
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| format!("{url}: {e}"))?;
    let mut size = 0u64;
    let mut blake = blake3::Hasher::new();
    let mut sha = sha2::Sha256::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| format!("{url}: {e}"))? {
        size += chunk.len() as u64;
        blake.update(&chunk);
        sha.update(&chunk);
    }
    let sha = sha
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if let Some(expected) = sha256
        && expected != sha
    {
        return Err(format!(
            "{url}: SHA-256 {sha} differs from the source's {expected}"
        ));
    }
    Ok(Measured {
        size,
        blake3: blake.finalize().to_hex().to_string(),
    })
}

fn sign(manifest_path: &Path, out: &Path) -> Result<(), String> {
    let key = std::env::var("NOURA_TOOLCHAIN_MANIFEST_KEY")
        .map_err(|_| "NOURA_TOOLCHAIN_MANIFEST_KEY isn't set".to_owned())?;
    // minisign prompts on the terminal for `None`; an empty password opens
    // a key that has none.
    let password = std::env::var("NOURA_TOOLCHAIN_MANIFEST_KEY_PASSWORD").unwrap_or_default();
    let secret = secret_key_text(&key)?;
    let secret = minisign::SecretKeyBox::from_string(&secret)
        .and_then(|boxed| boxed.into_secret_key(Some(password)))
        .map_err(|e| format!("the manifest key doesn't open: {e}"))?;
    let bytes = std::fs::read(manifest_path).map_err(|e| e.to_string())?;
    let document: manifest::Manifest =
        serde_json::from_slice(&bytes).map_err(|e| format!("the manifest doesn't parse: {e}"))?;
    manifest::check(&document).map_err(|e| e.to_string())?;
    let trusted = format!("noura toolchain manifest version {}", document.version);
    let signature = minisign::sign(
        None,
        &secret,
        std::io::Cursor::new(&bytes),
        Some(&trusted),
        Some("signature from the Noura toolchain manifest key"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(out, signature.into_string()).map_err(|e| e.to_string())?;
    eprintln!("signed manifest version {}", document.version);
    Ok(())
}

/// The secret key file's text, from the file itself or from base64 of it,
/// as `cargo packager signer generate` writes keys.
fn secret_key_text(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.starts_with("untrusted comment:") {
        return Ok(value.to_owned());
    }
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD
        .decode(value)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .filter(|text| text.starts_with("untrusted comment:"))
        .ok_or_else(|| "NOURA_TOOLCHAIN_MANIFEST_KEY isn't a minisign secret key".into())
}

fn keygen(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    // An empty password writes the checksum but encrypts nothing.
    let pair = minisign::KeyPair::generate_encrypted_keypair(Some(String::new()))
        .map_err(|e| e.to_string())?;
    let public: PathBuf = folder.join("manifest.pub");
    let secret: PathBuf = folder.join("manifest.key");
    if public.exists() || secret.exists() {
        return Err(format!(
            "{} already holds a key; keygen never replaces one",
            folder.display()
        ));
    }
    let public_box = pair.pk.to_box().map_err(|e| e.to_string())?;
    let secret_box = pair.sk.to_box(None).map_err(|e| e.to_string())?;
    std::fs::write(&public, public_box.into_string()).map_err(|e| e.to_string())?;
    std::fs::write(&secret, secret_box.into_string()).map_err(|e| e.to_string())?;
    println!("{}", pair.pk.to_base64());
    Ok(())
}

/// The scheduled Chrome update job's plan (ticket 25): reads the recorded
/// Chrome for Testing and Chrome Releases feeds, writes the new
/// `source.json` when Stable moved, and writes a JSON report of what to
/// push or open.
fn chrome_update(
    source: &Path,
    cft: &Path,
    releases: &Path,
    options: &Options,
) -> Result<(), String> {
    let source_text = std::fs::read_to_string(source)
        .map_err(|error| format!("couldn't read the source: {error}"))?;
    let cft_text =
        std::fs::read_to_string(cft).map_err(|error| format!("couldn't read {cft:?}: {error}"))?;
    let releases_text = std::fs::read_to_string(releases)
        .map_err(|error| format!("couldn't read {releases:?}: {error}"))?;
    let stable = chrome_update::parse_cft(&cft_text)?;
    let releases = chrome_update::parse_releases(&releases_text)?;
    let now = match options.get("now").and_then(|values| values.last()) {
        Some(text) => text
            .parse()
            .map_err(|error| format!("--now {text} isn't a timestamp: {error}"))?,
        None => chrome_update::now(),
    };
    let published = match options.get("published").and_then(|values| values.last()) {
        Some(path) => {
            let bytes =
                std::fs::read(path).map_err(|error| format!("couldn't read {path}: {error}"))?;
            let manifest: manifest::Manifest = serde_json::from_slice(&bytes)
                .map_err(|error| format!("{path} doesn't parse: {error}"))?;
            let chrome = manifest
                .platforms
                .values()
                .find_map(|tools| tools.get(&Tool::Chrome))
                .map(|chrome| chrome.version.clone())
                .ok_or_else(|| format!("{path} pins no Chrome"))?;
            let published_at = options
                .get("published-at")
                .and_then(|values| values.last())
                .ok_or("--published needs --published-at")?
                .parse()
                .map_err(|error| format!("--published-at isn't a timestamp: {error}"))?;
            Some(chrome_update::Published {
                chrome,
                published_at,
            })
        }
        None => None,
    };
    let open_pr = options
        .get("open-pr")
        .and_then(|values| values.last())
        .is_some_and(|value| value == "true");
    let plan = chrome_update::plan(
        &source_text,
        &stable,
        &releases,
        published.as_ref(),
        open_pr,
        now,
    )?;
    if let Some(updated) = &plan.source {
        let out = options
            .get("out")
            .and_then(|values| values.last())
            .map_or_else(|| source.to_owned(), PathBuf::from);
        std::fs::write(&out, updated)
            .map_err(|error| format!("couldn't write {out:?}: {error}"))?;
        eprintln!(
            "Chrome {} -> {} in source version {} (min_chrome {} -> {})",
            plan.from_chrome,
            plan.to_chrome,
            plan.source_version,
            plan.from_min_chrome,
            plan.to_min_chrome
        );
    } else {
        eprintln!(
            "Chrome is still {} in the source; nothing to update",
            plan.from_chrome
        );
    }
    let report = chrome_update::report(&plan);
    if let Some(path) = options.get("report").and_then(|values| values.last()) {
        std::fs::write(
            path,
            format!(
                "{}\n",
                serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
            ),
        )
        .map_err(|error| format!("couldn't write {path}: {error}"))?;
    } else {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
        );
    }
    Ok(())
}
