//! Fixture manifests, test keys and a local server for the toolchain
//! client's tests. Nothing here reaches the real network.

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use orb_runtime::toolchains::manifest::{Document, Manifest, Part, Toolchain};
use orb_runtime::toolchains::{ArchiveFormat, ClientOptions, Clock, Platform, Tool};

/// A minisign key pair for one test.
pub struct Keys {
    pair: minisign::KeyPair,
}

impl Keys {
    pub fn new() -> Self {
        Self {
            pair: minisign::KeyPair::generate_unencrypted_keypair().unwrap(),
        }
    }

    pub fn public(&self) -> String {
        self.pair.pk.to_base64()
    }

    pub fn sign(&self, bytes: &[u8]) -> String {
        minisign::sign(
            None,
            &self.pair.sk,
            std::io::Cursor::new(bytes),
            Some("test manifest"),
            None,
        )
        .unwrap()
        .into_string()
    }
}

/// A clock tests move by hand.
#[derive(Clone)]
pub struct FakeClock(Arc<Mutex<SystemTime>>);

impl FakeClock {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
        )))
    }

    pub fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        *self.0.lock().unwrap()
    }
}

/// An HTTP server on loopback that serves fixed files and counts each
/// path's requests. Turning it off makes every request fail, as offline.
pub struct Server {
    address: SocketAddr,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    hits: Arc<Mutex<HashMap<String, usize>>>,
    on: Arc<AtomicBool>,
}

impl Server {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let files: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
        let hits: Arc<Mutex<HashMap<String, usize>>> = Arc::default();
        let on = Arc::new(AtomicBool::new(true));
        let (served, counted, open) = (files.clone(), hits.clone(), on.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let (served, counted, open) = (served.clone(), counted.clone(), open.clone());
                std::thread::spawn(move || answer(stream, &served, &counted, &open));
            }
        });
        Self {
            address,
            files,
            hits,
            on,
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    pub fn put(&self, path: &str, bytes: Vec<u8>) {
        self.files.lock().unwrap().insert(path.to_owned(), bytes);
    }

    pub fn get(&self, path: &str) -> Vec<u8> {
        self.files.lock().unwrap()[path].clone()
    }

    pub fn hits(&self, path: &str) -> usize {
        self.hits.lock().unwrap().get(path).copied().unwrap_or(0)
    }

    pub fn turn_off(&self) {
        self.on.store(false, Ordering::SeqCst);
    }

    /// Serves `manifest` and its signature by `keys`.
    pub fn publish(&self, manifest: &Manifest, keys: &Keys) -> Vec<u8> {
        let bytes = serde_json::to_vec_pretty(manifest).unwrap();
        self.put("/manifest.json", bytes.clone());
        self.put("/manifest.json.minisig", keys.sign(&bytes).into_bytes());
        bytes
    }

    pub fn options(&self, keys: &Keys, clock: &FakeClock) -> ClientOptions {
        ClientOptions {
            manifest_url: self.url("/manifest.json"),
            signature_url: self.url("/manifest.json.minisig"),
            public_key: Some(keys.public()),
            platform: Some(platform()),
            clock: Arc::new(clock.clone()),
            allow_loopback_http: true,
        }
    }
}

fn answer(
    mut stream: TcpStream,
    files: &Mutex<HashMap<String, Vec<u8>>>,
    hits: &Mutex<HashMap<String, usize>>,
    on: &AtomicBool,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut request = Vec::new();
    let mut buffer = [0u8; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(read) => request.extend_from_slice(&buffer[..read]),
        }
    }
    if !on.load(Ordering::SeqCst) {
        // Offline: the connection ends without an answer.
        return;
    }
    let text = String::from_utf8_lossy(&request);
    let path = text.split_whitespace().nth(1).unwrap_or("/").to_owned();
    *hits.lock().unwrap().entry(path.clone()).or_default() += 1;
    let body = files.lock().unwrap().get(&path).cloned();
    let _ = match body {
        Some(body) => {
            // Slow enough that concurrent installs overlap.
            std::thread::sleep(Duration::from_millis(100));
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                    .as_bytes(),
                )
                .and_then(|()| stream.write_all(&body))
        }
        None => stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    };
}

/// The platform the tests take toolchains for: this computer's, or
/// `linux-x64` on one the manifest doesn't cover.
pub fn platform() -> Platform {
    Platform::current().unwrap_or(Platform::LinuxX64)
}

/// A gzip-compressed tar archive of `files`, as (path, contents, mode).
pub fn tar_gz(files: &[(&str, &[u8], u32)]) -> Vec<u8> {
    let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut builder = tar::Builder::new(encoder);
    for (path, contents, mode) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(*mode);
        header.set_cksum();
        builder.append_data(&mut header, path, *contents).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

/// A zip archive of `files`, as (path, contents).
pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .unix_permissions(0o755);
    for (path, contents) in files {
        writer.start_file(*path, options).unwrap();
        writer.write_all(contents).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// A part the server serves at `path`.
pub fn part(server: &Server, path: &str, bytes: Vec<u8>, format: ArchiveFormat) -> Part {
    let part = Part {
        url: server.url(path),
        size: bytes.len() as u64,
        blake3: blake3::hash(&bytes).to_hex().to_string(),
        format,
        into: String::new(),
    };
    server.put(path, bytes);
    part
}

/// A manifest at `version` with fake Chrome, Python and Node for this
/// platform, served by `server`. `tag` goes into each toolchain's files,
/// so two manifests with different tags pin different builds.
pub fn manifest(server: &Server, version: u64, tag: &str) -> Manifest {
    let mut tools = BTreeMap::new();
    for (tool, name, folder) in [
        (Tool::Chrome, "chrome", "chrome-test"),
        (Tool::Python, "python3", "python/bin"),
        (Tool::Node, "node", "node-test/bin"),
    ] {
        let executable = format!("{folder}/{name}");
        let script = format!("#!/bin/sh\necho {name} {tag}\n");
        let bytes = tar_gz(&[(&executable, script.as_bytes(), 0o755)]);
        let path = format!("/{tag}/{name}.tar.gz");
        tools.insert(
            tool,
            Toolchain {
                version: format!("1.{version}.0"),
                executable,
                site_packages: None,
                parts: vec![part(server, &path, bytes, ArchiveFormat::TarGz)],
            },
        );
    }
    Document {
        format: 1,
        version,
        min_chrome: "1.0.0".into(),
        package_indexes: vec!["pypi.org".into()],
        platforms: BTreeMap::from([(platform(), tools)]),
    }
}

/// An app data folder for one test.
pub fn app_data() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

/// What the cache folder holds besides its bookkeeping.
pub fn cache_entries(app_data: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(app_data.join("toolchains"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| {
            !matches!(name.as_str(), ".downloads" | ".locks")
                && !name.ends_with(".used")
                && !name.starts_with("manifest.json")
        })
        .collect();
    names.sort();
    names
}
