//! Cross-platform filenames in sync (sync-v2.md §13): names macOS, Linux,
//! iOS and Android allow travel as canonical paths; a Windows device maps
//! them to reversible local aliases and sends the canonical names back.

use crate::sync_support::{Folder, Pair, Proxy, Server, approve, first_desktop, pair};
use app_core::sync::workspace::WorkspaceSync;

const LECTURE: &str = "PDFs/HEC: Lecture 1.pdf";
const DRAFT: &str = "Notes/Question? | Draft*.md";
const RESERVED: &str = "Reserved/CON";
const NUL_TXT: &str = "Reserved/NUL.txt";
const TRAILING: &str = "Trailing/Plan.";
const LITERAL_PUA: &str = "Collisions/a\u{f03a}b.md";
const PERCENT: &str = "Collisions/a%3A.md";

fn write_mac_files(folder: &Folder) {
    for (path, bytes) in [
        (LECTURE, &b"pdf"[..]),
        (DRAFT, b"# Draft\n"),
        (RESERVED, b"device"),
        (NUL_TXT, b"device text"),
        (TRAILING, b"dot"),
        ("Collisions/a:b.md", b"colon"),
        (LITERAL_PUA, b"literal private use"),
        (PERCENT, b"percent"),
    ] {
        folder.write(path, bytes);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn posix_names_with_colon_question_and_pipe_sync_instead_of_being_skipped() {
    let Pair {
        server: _server,
        proxy: _proxy,
        laptop: _laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = pair().await;
    write_mac_files(&a);
    sync_a.round(&mut service, 0).await.expect("a round");
    assert!(
        sync_a.status().skipped.is_empty(),
        "{:?}",
        sync_a.status().skipped
    );
    assert_eq!(sync_a.status().pending, 0, "the files went up");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(b.files(), a.files());
    assert_eq!(b.files()[DRAFT], b"# Draft\n");
    assert_eq!(b.files()[RESERVED], b"device");
    assert_eq!(b.files()[TRAILING], b"dot");
    // Both a colon and a literal Private Use character survive as distinct
    // files, on a POSIX folder too.
    assert_eq!(b.files()["Collisions/a:b.md"], b"colon");
    assert_eq!(b.files()[LITERAL_PUA], b"literal private use");
    assert_eq!(b.files()[PERCENT], b"percent");
    // Renaming and deleting a name Windows cannot hold still sync.
    std::fs::rename(a.path(DRAFT), a.path("Notes/Question? | Final*.md")).unwrap();
    std::fs::remove_file(a.path(TRAILING)).unwrap();
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(a.files(), b.files());
    assert!(a.files().contains_key("Notes/Question? | Final*.md"));
    assert!(!a.files().contains_key(DRAFT));
    assert!(!a.files().contains_key(TRAILING));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_simulated_windows_folder_maps_aliases_and_sends_canonical_names_back() {
    let server = Server::start().await;
    let proxy = Proxy::start(&server.base).await;
    let mut laptop = first_desktop(&server, "ana@example.com").await;
    let mut service = laptop.connect_through(&proxy.base).await;
    let mut a = Folder::new("Field notes");
    write_mac_files(&a);
    let mut sync_a = WorkspaceSync::turn_on(
        &mut service,
        a.engine.clone(),
        "Field notes",
        &mut a.registry,
    )
    .await
    .expect("sync turns on");
    sync_a.round(&mut service, 0).await.expect("a round");
    let mut desktop = approve(
        &server,
        &mut laptop,
        std::slice::from_mut(sync_a.remote_mut().expect("connected")),
    )
    .await;
    let mut b = Folder::new("Windows copy");
    b.set_windows_sync_names(true);
    let mut sync_b = WorkspaceSync::download(
        &mut desktop.service,
        b.engine.clone(),
        sync_a.workspace(),
        &mut b.registry,
    )
    .await
    .expect("the download starts");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    assert_eq!(a.files(), b.files());
    assert!(sync_a.status().skipped.is_empty());
    assert!(
        sync_b.status().skipped.is_empty(),
        "{:?}",
        sync_b.status().skipped
    );

    // The Windows-shaped folder holds aliases, not the forbidden names.
    let root = b.dir.path();
    assert!(root.join("PDFs/HEC\u{f03a} Lecture 1.pdf").is_file());
    assert!(
        root.join("Notes/Question\u{f03f} \u{f07c} Draft\u{f02a}.md")
            .is_file()
    );
    assert!(root.join("Reserved/\u{f143}ON").is_file());
    assert!(root.join("Reserved/\u{f14e}UL.txt").is_file());
    assert!(root.join("Trailing/Plan\u{f02e}").is_file());
    assert!(root.join("Collisions/a\u{f03a}b.md").is_file());
    assert!(root.join("Collisions/a\u{f0ff}\u{f03a}b.md").is_file());
    assert!(root.join("Collisions/a%3A.md").is_file());

    // Changes on the Windows-shaped folder use canonical paths on the wire.
    b.write(DRAFT, b"# Written on Windows\n");
    b.write("Windows/New: file?.md", b"# New from Windows\n");
    std::fs::rename(b.path(RESERVED), b.path("Reserved/Draft: CON?")).unwrap();
    std::fs::remove_file(b.path(TRAILING)).unwrap();
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    assert_eq!(a.files(), b.files());
    assert_eq!(a.files()[DRAFT], b"# Written on Windows\n");
    assert_eq!(a.files()["Windows/New: file?.md"], b"# New from Windows\n");
    assert!(a.files().contains_key("Reserved/Draft: CON?"));
    assert!(!a.files().contains_key(RESERVED));
    assert!(!a.files().contains_key(TRAILING));
    assert_eq!(sync_a.status().conflicts, 0);
    assert_eq!(sync_b.status().conflicts, 0);
}
