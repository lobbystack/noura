//! A Chrome DevTools Protocol connection over `--remote-debugging-pipe`.
//!
//! Chrome reads commands from one pipe and writes responses and events to
//! another, each message a JSON object ended by a NUL byte. One thread
//! reads, one writes, and callers wait on a channel for their response.
//! Sessions are flat: a command for a tab carries the tab's `sessionId`.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot, watch};

/// The largest message the controller reads. A full-page screenshot of a
/// long page can reach tens of megabytes; anything past this ends the
/// connection rather than growing without bound.
const MAX_MESSAGE: usize = 256 << 20;

/// What a command can fail with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CdpError {
    /// The pipe closed: Chrome exited or crashed.
    Closed,
    /// No response within the call's time.
    Timeout,
    /// Chrome answered with an error.
    Protocol { code: i64, message: String },
}

/// An event Chrome sent.
#[derive(Debug)]
pub(crate) struct Event {
    pub method: String,
    pub params: Value,
    pub session: Option<String>,
}

type Filter = Box<dyn Fn(&Event) -> bool + Send + Sync>;

struct Subscriber {
    filter: Filter,
    sender: mpsc::UnboundedSender<Arc<Event>>,
}

struct Shared {
    pending: Mutex<HashMap<u64, oneshot::Sender<Result<Value, CdpError>>>>,
    subscribers: Mutex<Vec<Subscriber>>,
    closed: watch::Sender<bool>,
}

/// One connection to one Chrome process.
pub(crate) struct Cdp {
    shared: Arc<Shared>,
    writer: std::sync::mpsc::Sender<Vec<u8>>,
    next_id: AtomicU64,
    timeout: Duration,
}

impl Cdp {
    /// Starts the reader and writer threads on Chrome's two pipe ends.
    pub fn new(
        to_chrome: impl Write + Send + 'static,
        from_chrome: impl Read + Send + 'static,
        timeout: Duration,
    ) -> Arc<Self> {
        let shared = Arc::new(Shared {
            pending: Mutex::new(HashMap::new()),
            subscribers: Mutex::new(Vec::new()),
            closed: watch::Sender::new(false),
        });
        let (writer, queue) = std::sync::mpsc::channel::<Vec<u8>>();
        let write_shared = shared.clone();
        std::thread::Builder::new()
            .name("noura-cdp-write".into())
            .spawn(move || write_loop(to_chrome, queue, &write_shared))
            .expect("a thread for the CDP pipe");
        let read_shared = shared.clone();
        std::thread::Builder::new()
            .name("noura-cdp-read".into())
            .spawn(move || read_loop(from_chrome, &read_shared))
            .expect("a thread for the CDP pipe");
        Arc::new(Self {
            shared,
            writer,
            next_id: AtomicU64::new(1),
            timeout,
        })
    }

    /// Sends a command and waits for its result.
    pub async fn call(
        &self,
        method: &str,
        params: Value,
        session: Option<&str>,
    ) -> Result<Value, CdpError> {
        self.call_within(method, params, session, self.timeout)
            .await
    }

    pub async fn call_within(
        &self,
        method: &str,
        params: Value,
        session: Option<&str>,
        timeout: Duration,
    ) -> Result<Value, CdpError> {
        if self.is_closed() {
            return Err(CdpError::Closed);
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut message = json!({ "id": id, "method": method, "params": params });
        if let Some(session) = session {
            message["sessionId"] = Value::String(session.to_owned());
        }
        let (sender, receiver) = oneshot::channel();
        self.shared
            .pending
            .lock()
            .expect("pending calls")
            .insert(id, sender);
        let mut bytes = serde_json::to_vec(&message).expect("a CDP message serializes");
        bytes.push(0);
        if self.writer.send(bytes).is_err() {
            self.shared
                .pending
                .lock()
                .expect("pending calls")
                .remove(&id);
            return Err(CdpError::Closed);
        }
        match tokio::time::timeout(timeout, receiver).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(CdpError::Closed),
            Err(_) => {
                self.shared
                    .pending
                    .lock()
                    .expect("pending calls")
                    .remove(&id);
                Err(CdpError::Timeout)
            }
        }
    }

    /// Events that pass `filter`, from now until the receiver drops or the
    /// connection closes.
    pub fn subscribe(
        &self,
        filter: impl Fn(&Event) -> bool + Send + Sync + 'static,
    ) -> mpsc::UnboundedReceiver<Arc<Event>> {
        let (sender, receiver) = mpsc::unbounded_channel();
        if !self.is_closed() {
            self.shared
                .subscribers
                .lock()
                .expect("subscribers")
                .push(Subscriber {
                    filter: Box::new(filter),
                    sender,
                });
        }
        receiver
    }

    pub fn is_closed(&self) -> bool {
        *self.shared.closed.borrow()
    }

    /// Resolves once the connection closes.
    #[cfg(test)]
    pub async fn closed(&self) {
        let mut closed = self.shared.closed.subscribe();
        let _ = closed.wait_for(|closed| *closed).await;
    }
}

fn write_loop(mut pipe: impl Write, queue: std::sync::mpsc::Receiver<Vec<u8>>, shared: &Shared) {
    while let Ok(bytes) = queue.recv() {
        if pipe.write_all(&bytes).and_then(|()| pipe.flush()).is_err() {
            close(shared);
            return;
        }
    }
}

fn read_loop(mut pipe: impl Read, shared: &Shared) {
    let mut buffer = Vec::with_capacity(64 * 1024);
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let read = match pipe.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        let mut start = buffer.len();
        buffer.extend_from_slice(&chunk[..read]);
        while let Some(end) = buffer[start..].iter().position(|&byte| byte == 0) {
            let end = start + end;
            dispatch(&buffer[..end], shared);
            buffer.drain(..=end);
            start = 0;
        }
        if buffer.len() > MAX_MESSAGE {
            tracing::warn!("a CDP message passed {MAX_MESSAGE} bytes; closing the connection");
            break;
        }
    }
    close(shared);
}

fn dispatch(message: &[u8], shared: &Shared) {
    let Ok(mut value) = serde_json::from_slice::<Value>(message) else {
        tracing::debug!("an unreadable CDP message");
        return;
    };
    if let Some(id) = value.get("id").and_then(Value::as_u64) {
        let Some(sender) = shared.pending.lock().expect("pending calls").remove(&id) else {
            return;
        };
        let result = match value.get_mut("error") {
            Some(error) => Err(CdpError::Protocol {
                code: error.get("code").and_then(Value::as_i64).unwrap_or(0),
                message: error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
            }),
            None => Ok(value
                .get_mut("result")
                .map(Value::take)
                .unwrap_or(Value::Null)),
        };
        let _ = sender.send(result);
        return;
    }
    let Some(method) = value.get("method").and_then(Value::as_str) else {
        return;
    };
    let event = Arc::new(Event {
        method: method.to_owned(),
        session: value
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::to_owned),
        params: value
            .get_mut("params")
            .map(Value::take)
            .unwrap_or(Value::Null),
    });
    let mut subscribers = shared.subscribers.lock().expect("subscribers");
    subscribers.retain(|subscriber| {
        if subscriber.sender.is_closed() {
            return false;
        }
        if (subscriber.filter)(&event) {
            return subscriber.sender.send(event.clone()).is_ok();
        }
        true
    });
}

fn close(shared: &Shared) {
    shared.closed.send_replace(true);
    for (_, sender) in shared.pending.lock().expect("pending calls").drain() {
        let _ = sender.send(Err(CdpError::Closed));
    }
    shared.subscribers.lock().expect("subscribers").clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake Chrome on the other end of two in-memory pipes: it answers
    /// each command with its own method name and sends one event first.
    #[tokio::test]
    async fn calls_get_their_own_answers_and_events_reach_subscribers() {
        let (chrome_reads, we_write) = std::io::pipe().unwrap();
        let (we_read, mut chrome_writes) = std::io::pipe().unwrap();
        let cdp = Cdp::new(we_write, we_read, Duration::from_secs(5));
        let mut events = cdp.subscribe(|event| event.method == "Page.loadEventFired");
        std::thread::spawn(move || {
            let mut reader = std::io::BufReader::new(chrome_reads);
            loop {
                let mut message = Vec::new();
                if std::io::BufRead::read_until(&mut reader, 0, &mut message).unwrap() == 0 {
                    return;
                }
                message.pop();
                let request: Value = serde_json::from_slice(&message).unwrap();
                let event = json!({"method": "Page.loadEventFired", "params": {"n": request["id"]}, "sessionId": "s"});
                let mut out = serde_json::to_vec(&event).unwrap();
                out.push(0);
                let answer = if request["method"] == "Fail.me" {
                    json!({"id": request["id"], "error": {"code": -32000, "message": "nope"}})
                } else {
                    json!({"id": request["id"], "result": {"method": request["method"]}})
                };
                out.extend(serde_json::to_vec(&answer).unwrap());
                out.push(0);
                chrome_writes.write_all(&out).unwrap();
            }
        });
        let (a, b) = tokio::join!(
            cdp.call("A.one", json!({}), None),
            cdp.call("B.two", json!({}), Some("s"))
        );
        assert_eq!(a.unwrap()["method"], "A.one");
        assert_eq!(b.unwrap()["method"], "B.two");
        assert_eq!(
            cdp.call("Fail.me", json!({}), None).await,
            Err(CdpError::Protocol {
                code: -32000,
                message: "nope".into()
            })
        );
        let event = events.recv().await.unwrap();
        assert_eq!(event.session.as_deref(), Some("s"));
        drop(cdp);
    }

    #[tokio::test]
    async fn a_closed_pipe_fails_waiting_calls() {
        let (chrome_reads, we_write) = std::io::pipe().unwrap();
        let (we_read, chrome_writes) = std::io::pipe().unwrap();
        let cdp = Cdp::new(we_write, we_read, Duration::from_secs(5));
        let call = cdp.call("A.one", json!({}), None);
        let closer = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            drop(chrome_writes);
            drop(chrome_reads);
        };
        let (result, ()) = tokio::join!(call, closer);
        assert_eq!(result, Err(CdpError::Closed));
        cdp.closed().await;
        assert_eq!(
            cdp.call("A.two", json!({}), None).await,
            Err(CdpError::Closed)
        );
    }
}
