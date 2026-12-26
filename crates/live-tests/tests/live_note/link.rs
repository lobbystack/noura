//! A connection between one computer and the server that behaves as real
//! ones do: it takes time, loses packets, uploads slowly, drops, and goes
//! silent without closing, as after a computer slept or changed networks.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

/// How a connection behaves.
#[derive(Clone, Copy, Debug, Default)]
pub struct Quality {
    /// The time a byte takes each way: half a round trip.
    pub one_way: Duration,
    /// How many of a thousand packets get lost. TCP sends one again after
    /// about a round trip, at least 200 ms, and what follows it waits.
    pub lost_per_mille: u32,
    /// Bytes a second towards the server, or 0 for no limit.
    pub upload: u64,
    /// Bytes a second from the server, or 0 for no limit.
    pub download: u64,
}

impl Quality {
    /// A connection whose round trip takes `millis`.
    pub fn round_trip(millis: u64) -> Self {
        Self {
            one_way: Duration::from_millis(millis / 2),
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Up,
    /// Every connection closes, and new ones close at once.
    Cut,
    /// Connections stay open and nothing passes.
    Silent,
}

/// How late a packet may leave without slowing the ones after it.
const LATE: Duration = Duration::from_millis(50);

/// The requests a connection carried: when each left, and its first line.
type Requests = Arc<Mutex<Vec<(Instant, String)>>>;

/// One computer's connection to the server.
pub struct Link {
    pub base: String,
    state: watch::Sender<(State, u64)>,
    sent: Arc<AtomicU64>,
    received: Arc<AtomicU64>,
    refused: Arc<AtomicU64>,
    requests: Requests,
}

impl Link {
    /// A connection to the server at `base`, an `http://localhost` address.
    pub async fn to(base: &str, quality: Quality) -> Self {
        let target: u16 = base
            .rsplit_once(':')
            .and_then(|(_, port)| port.parse().ok())
            .expect("a port");
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let port = listener.local_addr().expect("an address").port();
        let (state, _) = watch::channel((State::Up, 0));
        let (sent, received) = (Arc::<AtomicU64>::default(), Arc::<AtomicU64>::default());
        let requests = Requests::default();
        let refused = Arc::<AtomicU64>::default();
        let link = Self {
            refused: refused.clone(),
            base: format!("http://localhost:{port}"),
            state: state.clone(),
            sent: sent.clone(),
            received: received.clone(),
            requests: requests.clone(),
        };
        tokio::spawn(async move {
            while let Ok((near, _)) = listener.accept().await {
                let now = *state.borrow();
                if now.0 == State::Cut {
                    refused.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let state = state.clone();
                let counts = (sent.clone(), received.clone());
                let requests = requests.clone();
                tokio::spawn(async move {
                    let Ok(far) = TcpStream::connect(("127.0.0.1", target)).await else {
                        return;
                    };
                    let _ = near.set_nodelay(true);
                    let _ = far.set_nodelay(true);
                    let (near_in, near_out) = near.into_split();
                    let (far_in, far_out) = far.into_split();
                    let ends = state.subscribe();
                    let up = carry(
                        near_in,
                        far_out,
                        quality,
                        quality.upload,
                        (counts.0, Some(requests)),
                        now.1,
                        state.subscribe(),
                    );
                    let down = carry(
                        far_in,
                        near_out,
                        quality,
                        quality.download,
                        (counts.1, None),
                        now.1,
                        state.subscribe(),
                    );
                    tokio::select! {
                        _ = async { tokio::join!(up, down) } => {}
                        () = closed(ends, now.1) => {}
                    }
                });
            }
        });
        link
    }

    /// Closes every connection and refuses new ones.
    pub fn cut(&self) {
        self.state.send_modify(|s| *s = (State::Cut, s.1 + 1));
    }

    /// Nothing passes any more on the connections there are, and nobody is
    /// told. New ones work, as after a change of network.
    pub fn silence(&self) {
        self.state.send_modify(|s| *s = (State::Silent, s.1 + 1));
    }

    /// New connections work. Ones that went silent stay so for good, as
    /// after a change of network.
    pub fn restore(&self) {
        self.state.send_modify(|s| s.0 = State::Up);
    }

    /// Connections tried while the link was cut, since the last call.
    pub fn take_refused(&self) -> u64 {
        self.refused.swap(0, Ordering::Relaxed)
    }

    /// The requests since the last call.
    pub fn take_requests(&self) -> Vec<(Instant, String)> {
        std::mem::take(&mut self.requests.lock().unwrap())
    }

    /// Bytes sent and received since the last call.
    pub fn take_traffic(&self) -> (u64, u64) {
        (
            self.sent.swap(0, Ordering::Relaxed),
            self.received.swap(0, Ordering::Relaxed),
        )
    }
}

/// Ends once the link is cut after a connection that started in `era`.
async fn closed(mut state: watch::Receiver<(State, u64)>, era: u64) {
    let _ = state
        .wait_for(|(state, now)| *state == State::Cut && *now > era)
        .await;
}

/// Carries bytes one way, each piece arriving when the link delivers it.
async fn carry(
    mut from: tokio::net::tcp::OwnedReadHalf,
    mut to: tokio::net::tcp::OwnedWriteHalf,
    quality: Quality,
    rate: u64,
    (count, requests): (Arc<AtomicU64>, Option<Requests>),
    era: u64,
    state: watch::Receiver<(State, u64)>,
) {
    let (queue, mut arriving) = mpsc::unbounded_channel::<(Instant, Vec<u8>)>();
    let read = async move {
        let mut buffer = vec![0; 1400];
        let mut free_at = Instant::now();
        let mut earliest = Instant::now();
        let mut seed = 0x9e37_79b9_u32 ^ (era as u32);
        while let Ok(length @ 1..) = from.read(&mut buffer).await {
            count.fetch_add(length as u64, Ordering::Relaxed);
            let now = Instant::now();
            if let Some(requests) = &requests
                && [&b"GET /"[..], b"POST /", b"PUT /", b"DELETE /"]
                    .iter()
                    .any(|method| buffer[..length].starts_with(method))
            {
                let line = buffer[..length].split(|byte| *byte == b'\r').next();
                let line = String::from_utf8_lossy(line.unwrap_or_default());
                requests.lock().unwrap().push((now, line.into_owned()));
            }
            if rate > 0 {
                // A packet that left late, as Windows' timers let it, takes no
                // time from the ones after it.
                free_at =
                    free_at.max(now - LATE) + Duration::from_secs_f64(length as f64 / rate as f64);
                tokio::time::sleep_until(free_at).await;
            }
            let mut due = Instant::now() + quality.one_way;
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            if seed % 1000 < quality.lost_per_mille {
                due += (quality.one_way * 2).max(Duration::from_millis(200));
            }
            earliest = earliest.max(due);
            if queue.send((earliest, buffer[..length].to_vec())).is_err() {
                return;
            }
        }
    };
    let write = async move {
        while let Some((due, bytes)) = arriving.recv().await {
            tokio::time::sleep_until(due).await;
            // A connection the link went silent on never speaks again.
            if state.borrow().1 != era {
                std::future::pending::<()>().await;
            }
            if to.write_all(&bytes).await.is_err() {
                return;
            }
        }
        let _ = to.shutdown().await;
    };
    tokio::join!(read, write);
}
