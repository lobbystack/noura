//! The live view: `Page.startScreencast` frames of the active tab, paced
//! to a frame rate, and the input commands the pane and the model send.
//!
//! Chrome sends the next frame only after the last one is acknowledged,
//! so the controller paces the stream by when it acknowledges. Chrome
//! sends frames only when the page paints; a still page sends none after
//! the first.

use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::cdp::Event;
use super::types::{Control, Input, KeyKind, MouseButton, MouseKind, TabId};
use super::{Inner, Session};

/// How the live view streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveOptions {
    /// The most frames a second.
    pub max_fps: u32,
    /// The largest image, in pixels; Chrome scales the page down to fit.
    pub max_width: u32,
    pub max_height: u32,
    /// JPEG quality, 0 to 100.
    pub quality: u8,
}

impl Default for LiveOptions {
    fn default() -> Self {
        Self {
            max_fps: 10,
            max_width: 1280,
            max_height: 800,
            quality: 70,
        }
    }
}

/// One frame of the active tab.
#[derive(Clone)]
pub struct Frame {
    pub tab: TabId,
    /// The image, as JPEG.
    pub jpeg: Arc<Vec<u8>>,
    /// The viewport in CSS pixels. Input events take CSS pixels, so a
    /// point in the image maps by `viewport_width / image width`.
    pub viewport_width: f64,
    pub viewport_height: f64,
    /// The page's address when the frame arrived.
    pub address: String,
    /// Where the Orb's last mouse event went in this tab, in CSS pixels.
    pub orb_cursor: Option<(f64, f64)>,
    pub control: Control,
}

impl std::fmt::Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Frame")
            .field("tab", &self.tab)
            .field("jpeg_bytes", &self.jpeg.len())
            .field("viewport_width", &self.viewport_width)
            .field("viewport_height", &self.viewport_height)
            .field("address", &self.address)
            .finish()
    }
}

/// A stream of frames. It stops when dropped.
pub struct LiveView {
    frames: mpsc::Receiver<Frame>,
}

impl LiveView {
    /// The next frame, or `None` once the browser is gone for good.
    pub async fn next_frame(&mut self) -> Option<Frame> {
        self.frames.recv().await
    }
}

pub(super) fn start(inner: Arc<Inner>, options: LiveOptions) -> LiveView {
    // Two frames at most wait; a slow reader sees the newest.
    let (sender, frames) = mpsc::channel(2);
    tokio::spawn(stream(Arc::downgrade(&inner), options, sender));
    LiveView { frames }
}

async fn stream(inner: std::sync::Weak<Inner>, options: LiveOptions, sender: mpsc::Sender<Frame>) {
    let interval = Duration::from_secs_f64(1.0 / f64::from(options.max_fps.max(1)));
    loop {
        let Some(strong) = inner.upgrade() else {
            return;
        };
        let mut current = strong.current.subscribe();
        let mut active = strong.active.subscribe();
        let session = current.borrow_and_update().clone();
        let tab = *active.borrow_and_update();
        let target = match (&session, tab) {
            (Some(session), Some(tab)) => strong
                .tab_session(session, tab)
                .await
                .ok()
                .map(|id| (session.clone(), tab, id)),
            _ => None,
        };
        drop(strong);
        let Some((session, tab, id)) = target else {
            // Nothing to show yet: wait for Chrome or a tab.
            tokio::select! {
                _ = current.changed() => {}
                _ = active.changed() => {}
                () = sender.closed() => return,
                () = tokio::time::sleep(Duration::from_millis(250)) => {}
            }
            continue;
        };
        let keep_going = stream_tab(
            &inner,
            &session,
            tab,
            &id,
            options,
            interval,
            &sender,
            &mut current,
            &mut active,
        )
        .await;
        let _ = session
            .cdp
            .call_within(
                "Page.stopScreencast",
                json!({}),
                Some(&id),
                Duration::from_secs(2),
            )
            .await;
        if !keep_going {
            return;
        }
    }
}

/// Streams one tab until the tab, the session or the reader goes. Returns
/// whether to keep streaming.
#[allow(clippy::too_many_arguments)]
async fn stream_tab(
    inner: &std::sync::Weak<Inner>,
    session: &Arc<Session>,
    tab: TabId,
    id: &str,
    options: LiveOptions,
    interval: Duration,
    sender: &mpsc::Sender<Frame>,
    current: &mut tokio::sync::watch::Receiver<Option<Arc<Session>>>,
    active: &mut tokio::sync::watch::Receiver<Option<TabId>>,
) -> bool {
    let wanted = id.to_owned();
    let mut events = session.cdp.subscribe(move |event: &Event| {
        event.method == "Page.screencastFrame" && event.session.as_deref() == Some(wanted.as_str())
    });
    let _ = session.cdp.call("Page.enable", json!({}), Some(id)).await;
    let started = session
        .cdp
        .call(
            "Page.startScreencast",
            json!({
                "format": "jpeg",
                "quality": options.quality.min(100),
                "maxWidth": options.max_width,
                "maxHeight": options.max_height,
                "everyNthFrame": 1,
            }),
            Some(id),
        )
        .await;
    if started.is_err() {
        tokio::time::sleep(Duration::from_millis(250)).await;
        return !sender.is_closed();
    }
    let mut last_ack: Option<Instant> = None;
    loop {
        tokio::select! {
            event = events.recv() => {
                let Some(event) = event else {
                    return !sender.is_closed();
                };
                let Some(inner) = inner.upgrade() else {
                    return false;
                };
                if let Some(frame) = frame(&inner, tab, &event.params) {
                    // A full queue drops this frame; the reader gets the
                    // next one.
                    let _ = sender.try_send(frame);
                }
                drop(inner);
                if let Some(last) = last_ack {
                    let due = last + interval;
                    let now = Instant::now();
                    if due > now {
                        tokio::time::sleep(due - now).await;
                    }
                }
                last_ack = Some(Instant::now());
                let ack = event.params["sessionId"].clone();
                let _ = session
                    .cdp
                    .call("Page.screencastFrameAck", json!({"sessionId": ack}), Some(id))
                    .await;
            }
            changed = current.changed() => {
                return changed.is_ok();
            }
            changed = active.changed() => {
                return changed.is_ok();
            }
            () = sender.closed() => return false,
        }
    }
}

fn frame(inner: &Inner, tab: TabId, params: &Value) -> Option<Frame> {
    let data = params["data"].as_str()?;
    let jpeg = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()?;
    let metadata = &params["metadata"];
    let address = inner
        .tabs
        .lock()
        .expect("tabs")
        .get(tab)
        .map(|entry| entry.url.clone())
        .unwrap_or_default();
    let orb_cursor = inner
        .orb_cursor
        .lock()
        .expect("cursor")
        .filter(|(cursor_tab, _, _)| *cursor_tab == tab)
        .map(|(_, x, y)| (x, y));
    Some(Frame {
        tab,
        jpeg: Arc::new(jpeg),
        viewport_width: metadata["deviceWidth"].as_f64().unwrap_or(0.0),
        viewport_height: metadata["deviceHeight"].as_f64().unwrap_or(0.0),
        address,
        orb_cursor,
        control: *inner.control.borrow(),
    })
}

/// The CDP command for one input event.
pub(super) fn input_command(input: &Input) -> (&'static str, Value) {
    match input {
        Input::Mouse {
            kind,
            x,
            y,
            button,
            clicks,
            modifiers,
        } => (
            "Input.dispatchMouseEvent",
            json!({
                "type": match kind {
                    MouseKind::Pressed => "mousePressed",
                    MouseKind::Released => "mouseReleased",
                    MouseKind::Moved => "mouseMoved",
                },
                "x": x,
                "y": y,
                "button": button_name(*button),
                "clickCount": clicks,
                "modifiers": modifiers.0,
            }),
        ),
        Input::Wheel {
            x,
            y,
            delta_x,
            delta_y,
            modifiers,
        } => (
            "Input.dispatchMouseEvent",
            json!({
                "type": "mouseWheel",
                "x": x,
                "y": y,
                "deltaX": delta_x,
                "deltaY": delta_y,
                "modifiers": modifiers.0,
            }),
        ),
        Input::Key {
            kind,
            key,
            code,
            text,
            key_code,
            modifiers,
        } => {
            let mut params = json!({
                "type": match kind {
                    KeyKind::Down => "keyDown",
                    KeyKind::RawDown => "rawKeyDown",
                    KeyKind::Up => "keyUp",
                    KeyKind::Char => "char",
                },
                "key": key,
                "code": code,
                "windowsVirtualKeyCode": key_code,
                "nativeVirtualKeyCode": key_code,
                "modifiers": modifiers.0,
            });
            if let Some(text) = text {
                params["text"] = json!(text);
                params["unmodifiedText"] = json!(text);
            }
            ("Input.dispatchKeyEvent", params)
        }
        Input::Text(text) => ("Input.insertText", json!({"text": text})),
    }
}

fn button_name(button: MouseButton) -> &'static str {
    match button {
        MouseButton::None => "none",
        MouseButton::Left => "left",
        MouseButton::Middle => "middle",
        MouseButton::Right => "right",
    }
}
