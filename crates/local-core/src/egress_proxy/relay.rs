//! Copies bytes between a client and the host it reached, until both
//! sides finish, the connection sits idle too long, or its pass, its run
//! or the proxy closes.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::watch;
use tokio::time::Instant;

const BUFFER: usize = 16 * 1024;

/// The signals that close a connection early: its pass, its run and the
/// proxy. Each sends `true` once, when it closes.
pub(super) struct Stop {
    signals: Vec<watch::Receiver<bool>>,
}

impl Stop {
    pub fn new(signals: Vec<watch::Receiver<bool>>) -> Self {
        Self { signals }
    }

    pub fn is_stopped(&self) -> bool {
        self.signals.iter().any(|signal| *signal.borrow())
    }

    /// Resolves once any signal closes, or its sender is gone.
    pub async fn stopped(&mut self) {
        let waits = self.signals.iter_mut().map(|signal| {
            Box::pin(async move {
                let _ = signal.wait_for(|closed| *closed).await;
            })
        });
        futures::future::select_all(waits).await;
    }
}

/// Which way bytes flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Directions {
    /// A tunnel: both ways.
    Both,
    /// A plain HTTP request whose head and body already went upstream:
    /// only the response comes back.
    ResponseOnly,
}

/// Relays until both directions end, the connection idles for `idle`, or
/// `stop` fires.
pub(super) async fn relay(
    client: TcpStream,
    upstream: TcpStream,
    directions: Directions,
    idle: Duration,
    mut stop: Stop,
) {
    let start = Instant::now();
    let activity = Arc::new(AtomicU64::new(0));
    let (client_read, client_write) = client.into_split();
    let (upstream_read, upstream_write) = upstream.into_split();
    let up = copy(client_read, upstream_write, Arc::clone(&activity), start);
    let down = copy(upstream_read, client_write, Arc::clone(&activity), start);
    tokio::pin!(up, down);
    let mut up_done = directions == Directions::ResponseOnly;
    let mut down_done = false;
    while !(up_done && down_done) {
        let last = Duration::from_millis(activity.load(Ordering::Relaxed));
        let deadline = start + last + idle;
        tokio::select! {
            () = &mut up, if !up_done => up_done = true,
            () = &mut down, if !down_done => down_done = true,
            () = tokio::time::sleep_until(deadline) => {
                let last = Duration::from_millis(activity.load(Ordering::Relaxed));
                if start.elapsed() >= last + idle {
                    tracing::debug!("closed an idle proxy connection");
                    break;
                }
            }
            () = stop.stopped() => break,
        }
    }
}

/// Relays what `upstream`, Noura's own bridge, answers to `client`, until
/// either side closes or `stop` fires. The bridge can wait hours for you
/// before it answers, so no idle limit applies. It learns that the client
/// went, as this closes its connection too.
pub(super) async fn relay_answer(client: TcpStream, upstream: TcpStream, mut stop: Stop) {
    let (mut client_read, mut client_write) = client.into_split();
    // Dropping the writing half would tell the bridge that the client went.
    let (mut upstream_read, _upstream_write) = upstream.into_split();
    let answered = async {
        let _ = tokio::io::copy(&mut upstream_read, &mut client_write).await;
        let _ = client_write.shutdown().await;
    };
    // The request is all the client had to say, so the rest goes nowhere.
    let left = async {
        let _ = tokio::io::copy(&mut client_read, &mut tokio::io::sink()).await;
    };
    tokio::select! {
        () = answered => {}
        () = left => {}
        () = stop.stopped() => {}
    }
}

/// Copies until the reader ends, then ends the writer's side.
async fn copy(
    mut reader: impl AsyncRead + Unpin,
    mut writer: impl AsyncWrite + Unpin,
    activity: Arc<AtomicU64>,
    start: Instant,
) {
    let mut buffer = vec![0u8; BUFFER];
    let touch = || {
        let elapsed = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        activity.store(elapsed, Ordering::Relaxed);
    };
    loop {
        let read = match reader.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        touch();
        if writer.write_all(&buffer[..read]).await.is_err() {
            return;
        }
        touch();
    }
    let _ = writer.shutdown().await;
}
