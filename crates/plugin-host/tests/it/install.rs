//! Seam 3: installing plugins from folders. The host compiles each
//! component on this device, caches the compiled code in its library, and
//! never accepts code compiled elsewhere.

use crate::support;
use plugin_host::{CodeSource, InstallErrorCode, PluginError, PluginHost, Services};
use support::plugins::{self, HELLO_MANIFEST};

struct Setup {
    folder: tempfile::TempDir,
    library: tempfile::TempDir,
}

impl Setup {
    fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
            library: tempfile::tempdir().unwrap(),
        }
    }

    fn host(&self) -> PluginHost {
        plugins::host(self.library.path())
    }

    /// Everything in the library folder, by name.
    fn library_files(&self) -> Vec<String> {
        let mut found = Vec::new();
        for entry in walk(self.library.path()) {
            found.push(
                entry
                    .strip_prefix(self.library.path())
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        found.sort();
        found
    }
}

fn walk(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(walk(&path));
        }
        found.push(path);
    }
    found
}

#[test]
fn installing_compiles_once_and_a_second_start_runs_the_cached_code() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    let host = setup.host();

    let candidate = host.inspect(setup.folder.path()).expect("the folder reads");
    assert_eq!(candidate.manifest().id, "hello");
    host.install(&candidate).expect("the plugin installs");
    assert_eq!(host.installed_ids(), ["hello"]);
    drop(host);

    // The next start of Noura finds the compiled code the install cached.
    let host = setup.host();
    let loaded = host.load("hello").expect("the plugin loads");
    assert_eq!(loaded.source(), CodeSource::Cache);
    let instance = host.start(
        &loaded,
        &loaded.manifest().capabilities,
        Services::default(),
    );
    let pages = instance.pages().expect("the plugin lists its pages");
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].title, "Hello");
}

#[test]
fn a_cache_that_is_gone_compiles_again_on_load() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    let host = setup.host();
    host.install(&host.inspect(setup.folder.path()).unwrap())
        .unwrap();
    for file in setup.library_files() {
        if file.ends_with(".cwasm") {
            std::fs::remove_file(setup.library.path().join(file)).unwrap();
        }
    }

    let loaded = setup.host().load("hello").expect("the plugin loads");

    assert_eq!(loaded.source(), CodeSource::Compiled);
    assert!(
        setup
            .library_files()
            .iter()
            .any(|file| file.ends_with(".cwasm")),
        "the load cached its code again"
    );
    assert_eq!(
        setup.host().load("hello").unwrap().source(),
        CodeSource::Cache
    );
}

/// After a Wasmtime update, the cache can hold code that this engine can't
/// run: code another engine compiled, or a file cut short. Under the name
/// this engine looks for, it still compiles again and runs.
#[test]
fn cached_code_this_engine_cant_load_compiles_again() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let mut config = wasmtime::Config::new();
    config.wasm_component_model(true);
    let foreign = wasmtime::Engine::new(&config)
        .unwrap()
        .precompile_component(&hello)
        .unwrap();
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    let host = setup.host();
    host.install(&host.inspect(setup.folder.path()).unwrap())
        .unwrap();
    drop(host);
    let [cached] = setup
        .library_files()
        .into_iter()
        .filter(|file| file.ends_with(".cwasm"))
        .collect::<Vec<_>>()
        .try_into()
        .expect("one cached file");
    let cached = setup.library.path().join(cached);
    let ours = std::fs::read(&cached).unwrap();

    for code in [foreign, ours[..ours.len() / 2].to_vec()] {
        std::fs::write(&cached, &code).unwrap();

        let host = setup.host();
        let loaded = host.load("hello").expect("the plugin loads");

        assert_eq!(loaded.source(), CodeSource::Compiled);
        let instance = host.start(
            &loaded,
            &loaded.manifest().capabilities,
            Services::default(),
        );
        assert_eq!(instance.pages().unwrap()[0].title, "Hello");
        // The load replaced the file with code this engine runs.
        assert_eq!(host.load("hello").unwrap().source(), CodeSource::Cache);
    }
}

/// The app and the MCP server share one library. When both find the
/// compiled code gone, as after an engine update, each compiles and caches
/// it at once, and neither reads the other's half-written file.
#[test]
fn hosts_that_share_a_library_cache_the_same_code_at_once_and_each_runs_it() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    let host = setup.host();
    host.install(&host.inspect(setup.folder.path()).unwrap())
        .unwrap();
    drop(host);

    for _ in 0..2 {
        for file in setup.library_files() {
            if file.ends_with(".cwasm") {
                std::fs::remove_file(setup.library.path().join(file)).unwrap();
            }
        }
        let loads: Vec<_> = (0..3)
            .map(|_| {
                let library = setup.library.path().to_owned();
                std::thread::spawn(move || {
                    let host = plugins::host(&library);
                    let loaded = host.load("hello").expect("the plugin loads");
                    let instance = host.start(
                        &loaded,
                        &loaded.manifest().capabilities,
                        Services::default(),
                    );
                    instance.pages().unwrap()[0].title.clone()
                })
            })
            .collect();
        for load in loads {
            assert_eq!(load.join().unwrap(), "Hello");
        }
        let files = setup.library_files();
        assert_eq!(
            files.iter().filter(|file| file.ends_with(".cwasm")).count(),
            1,
            "{files:?}"
        );
        assert!(
            !files.iter().any(|file| file.contains(".work-")),
            "{files:?}"
        );
        assert_eq!(
            setup.host().load("hello").unwrap().source(),
            CodeSource::Cache
        );
    }
}

#[test]
fn a_start_removes_the_compiled_code_an_interrupted_cache_write_left() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    let host = setup.host();
    host.install(&host.inspect(setup.folder.path()).unwrap())
        .unwrap();
    drop(host);
    let leftover = setup.library.path().join("hello/.work-1-1");
    std::fs::write(&leftover, b"half of the code").unwrap();

    let host = setup.host();

    assert!(!leftover.exists());
    assert_eq!(host.load("hello").unwrap().source(), CodeSource::Cache);
}

#[test]
fn a_changed_component_compiles_again_and_runs_the_new_code() {
    let (Some(hello), Some(probe)) = (
        plugins::built("hello_plugin"),
        plugins::built("probe_plugin"),
    ) else {
        return;
    };
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    let host = setup.host();
    host.install(&host.inspect(setup.folder.path()).unwrap())
        .unwrap();

    // A new build lands in the folder under the same name.
    std::fs::write(setup.folder.path().join("hello_plugin.wasm"), &probe).unwrap();
    let update = host
        .inspect_update("hello", setup.folder.path())
        .expect("the new build reads");
    host.update(&update).expect("the new build installs");

    let host = setup.host();
    let loaded = host.load("hello").expect("the plugin loads");
    assert_eq!(loaded.source(), CodeSource::Cache);
    let instance = host.start(
        &loaded,
        &loaded.manifest().capabilities,
        Services::default(),
    );
    assert_eq!(instance.pages().unwrap()[0].title, "Probe");
    // Only the new build's compiled code stays cached.
    let cached: Vec<_> = setup
        .library_files()
        .into_iter()
        .filter(|file| file.ends_with(".cwasm"))
        .collect();
    assert_eq!(cached.len(), 1, "{cached:?}");
}

/// Windows refuses to rename a folder that holds an open file, so a running
/// plugin holds none of the library's files open, and a new build can
/// replace the one that runs. Linux lists every open and mapped file.
#[test]
fn a_new_build_replaces_a_running_plugin_that_holds_no_library_file_open() {
    let (Some(hello), Some(probe)) = (
        plugins::built("hello_plugin"),
        plugins::built("probe_plugin"),
    ) else {
        return;
    };
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    let host = setup.host();
    host.install(&host.inspect(setup.folder.path()).unwrap())
        .unwrap();
    drop(host);
    let host = setup.host();
    let loaded = host.load("hello").unwrap();
    assert_eq!(loaded.source(), CodeSource::Cache);
    let running = host.start(
        &loaded,
        &loaded.manifest().capabilities,
        Services::default(),
    );
    #[cfg(target_os = "linux")]
    assert_eq!(open_files_under(setup.library.path()), Vec::<String>::new());

    std::fs::write(setup.folder.path().join("hello_plugin.wasm"), &probe).unwrap();
    let update = host.inspect_update("hello", setup.folder.path()).unwrap();
    host.update(&update)
        .expect("the new build replaces the running one");

    // The old build keeps running from memory until it stops.
    assert_eq!(running.pages().unwrap()[0].title, "Hello");
    let loaded = host.load("hello").unwrap();
    let new = host.start(
        &loaded,
        &loaded.manifest().capabilities,
        Services::default(),
    );
    assert_eq!(new.pages().unwrap()[0].title, "Probe");
}

/// The files under `folder` that this process holds open or mapped.
#[cfg(target_os = "linux")]
fn open_files_under(folder: &std::path::Path) -> Vec<String> {
    let folder = folder.canonicalize().unwrap();
    let mut open = Vec::new();
    for entry in std::fs::read_dir("/proc/self/fd").unwrap().flatten() {
        if let Ok(target) = std::fs::read_link(entry.path())
            && target.starts_with(&folder)
        {
            open.push(target.display().to_string());
        }
    }
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
    for line in maps.lines() {
        if let Some(start) = line.find('/')
            && std::path::Path::new(&line[start..]).starts_with(&folder)
        {
            open.push(line[start..].to_owned());
        }
    }
    open
}

#[test]
fn a_plugin_installs_only_once() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    let host = setup.host();
    host.install(&host.inspect(setup.folder.path()).unwrap())
        .unwrap();

    let error = host
        .inspect(setup.folder.path())
        .err()
        .expect("the same ID is refused");

    assert_eq!(error.code, InstallErrorCode::AlreadyInstalled);
    assert!(error.message.contains("hello"), "{}", error.message);
}

#[test]
fn a_folder_that_offers_precompiled_code_fails_to_install() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let mut config = wasmtime::Config::new();
    config.wasm_component_model(true);
    let precompiled = wasmtime::Engine::new(&config)
        .unwrap()
        .precompile_component(&hello)
        .unwrap();
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &precompiled,
    );
    let host = setup.host();

    let error = host
        .inspect(setup.folder.path())
        .err()
        .expect("precompiled code is refused");

    assert_eq!(error.code, InstallErrorCode::PrecompiledCode);
    assert!(setup.library_files().is_empty());
}

#[test]
fn bytes_that_arent_a_component_fail_to_install() {
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        b"not WebAssembly",
    );

    let error = setup
        .host()
        .inspect(setup.folder.path())
        .err()
        .expect("refused");

    assert_eq!(error.code, InstallErrorCode::NotAComponent);
}

#[test]
fn a_candidate_starts_once_and_leaves_the_library_empty() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    let host = setup.host();
    let candidate = host.inspect(setup.folder.path()).unwrap();

    host.try_start(&candidate).expect("the plugin starts");

    assert_eq!(setup.library_files(), Vec::<String>::new());
    assert_eq!(host.installed_ids(), Vec::<String>::new());
}

#[test]
fn a_component_whose_start_code_traps_compiles_and_fails_to_start() {
    let setup = Setup::new();
    let component = wat::parse_str(
        r#"(component
             (core module $m
               (func $start unreachable)
               (start $start))
             (core instance (instantiate $m)))"#,
    )
    .unwrap();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &component,
    );
    let host = setup.host();
    let candidate = host
        .inspect(setup.folder.path())
        .expect("the component compiles");

    let error = host.try_start(&candidate).expect_err("the start fails");

    assert!(matches!(error, PluginError::Instantiate(_)), "{error:?}");
}

#[test]
fn a_missing_entry_component_fails_to_install() {
    let setup = Setup::new();
    std::fs::write(setup.folder.path().join("plugin.toml"), HELLO_MANIFEST).unwrap();

    let error = setup
        .host()
        .inspect(setup.folder.path())
        .err()
        .expect("refused");

    assert_eq!(error.code, InstallErrorCode::EntryMissing);
}

#[cfg(unix)]
#[test]
fn an_entry_that_links_out_of_the_folder_fails_to_install() {
    let setup = Setup::new();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("elsewhere.wasm"), b"\0asm").unwrap();
    std::fs::write(setup.folder.path().join("plugin.toml"), HELLO_MANIFEST).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("elsewhere.wasm"),
        setup.folder.path().join("hello_plugin.wasm"),
    )
    .unwrap();

    let error = setup
        .host()
        .inspect(setup.folder.path())
        .err()
        .expect("refused");

    assert_eq!(error.code, InstallErrorCode::EntryOutsideFolder);
}

#[test]
fn uninstalling_removes_the_code_and_its_compiled_cache() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    let host = setup.host();
    host.install(&host.inspect(setup.folder.path()).unwrap())
        .unwrap();

    host.uninstall("hello").expect("the plugin uninstalls");

    assert!(host.installed_ids().is_empty());
    assert!(
        setup.library_files().is_empty(),
        "{:?}",
        setup.library_files()
    );
    assert_eq!(
        host.load("hello").err().unwrap().code,
        InstallErrorCode::NotInstalled
    );
    // The folder it came from keeps its files.
    assert_eq!(
        std::fs::read(setup.folder.path().join("hello_plugin.wasm")).unwrap(),
        hello
    );
}

#[test]
fn starting_the_host_removes_what_an_interrupted_install_left() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let setup = Setup::new();
    plugins::write_folder(
        setup.folder.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    let host = setup.host();
    host.install(&host.inspect(setup.folder.path()).unwrap())
        .unwrap();
    drop(host);
    // An install that stopped halfway leaves a work folder, which never
    // counts as installed.
    let work = setup.library.path().join(".work-4242-0");
    std::fs::create_dir(&work).unwrap();
    std::fs::write(work.join("plugin.toml"), HELLO_MANIFEST).unwrap();
    std::fs::write(work.join("component.wasm"), &hello).unwrap();

    let host = setup.host();

    assert!(!work.exists(), "the work folder stayed");
    assert_eq!(host.installed_ids(), ["hello"]);
    assert_eq!(host.load("hello").unwrap().source(), CodeSource::Cache);
}
