//! A fake browser pane controller for the UI tests: numbered frames,
//! recorded input, and Take over / Done that flip who controls the
//! browser.

use std::sync::{Arc, Mutex};

use app_core::{
    BrowserControl, PaneButton, PaneController, PaneFrame, PaneInput, PaneSession, PaneSnapshot,
};

/// The run the kit plugin's Host page places a pane for.
pub const PANE_RUN: &str = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b";

#[derive(Default)]
struct State {
    seq: u64,
    address: String,
    control: Option<BrowserControl>,
    cursor: Option<(f64, f64)>,
    take_overs: usize,
    dones: usize,
    inputs: Vec<PaneInput>,
    color: [u8; 3],
}

#[derive(Clone, Default)]
pub struct FakePane {
    state: Arc<Mutex<State>>,
    /// The runs this controller serves panes for; all runs when empty.
    runs: Vec<String>,
}

impl FakePane {
    pub fn for_run() -> Self {
        Self {
            state: Arc::new(Mutex::new(State::default())),
            runs: vec![PANE_RUN.to_owned()],
        }
    }

    /// Sends a new numbered frame with `address`, in a solid color the
    /// image holds.
    pub fn send_frame(&self, address: &str, color: [u8; 3]) {
        let mut state = self.state.lock().unwrap();
        state.seq += 1;
        state.address = address.to_owned();
        state.color = color;
    }

    pub fn set_cursor(&self, cursor: Option<(f64, f64)>) {
        self.state.lock().unwrap().cursor = cursor;
    }

    pub fn control(&self) -> BrowserControl {
        self.state
            .lock()
            .unwrap()
            .control
            .unwrap_or(BrowserControl::Orb)
    }

    pub fn take_overs(&self) -> usize {
        self.state.lock().unwrap().take_overs
    }

    pub fn dones(&self) -> usize {
        self.state.lock().unwrap().dones
    }

    pub fn inputs(&self) -> Vec<PaneInput> {
        self.state.lock().unwrap().inputs.clone()
    }

    pub fn address(&self) -> String {
        self.state.lock().unwrap().address.clone()
    }
}

/// A small PNG of one solid color.
fn frame_png(color: [u8; 3]) -> Vec<u8> {
    let pixel =
        image::RgbaImage::from_pixel(4, 3, image::Rgba([color[0], color[1], color[2], 255]));
    let mut bytes = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut bytes);
    pixel
        .write_to(&mut cursor, image::ImageFormat::Png)
        .unwrap();
    bytes
}

impl PaneController for FakePane {
    fn session(&self, run: &str) -> Option<Arc<dyn PaneSession>> {
        if self.runs.is_empty() || self.runs.iter().any(|known| known == run) {
            Some(Arc::new(self.clone()))
        } else {
            None
        }
    }
}

impl PaneSession for FakePane {
    fn snapshot(&self) -> PaneSnapshot {
        let state = self.state.lock().unwrap();
        let frame = (state.seq > 0).then(|| PaneFrame {
            seq: state.seq,
            jpeg: Arc::new(frame_png(state.color)),
            viewport_width: 1280.0,
            viewport_height: 800.0,
            address: state.address.clone(),
            cursor: state.cursor,
            control: state.control.unwrap_or(BrowserControl::Orb),
        });
        PaneSnapshot {
            address: state.address.clone(),
            control: state.control.unwrap_or(BrowserControl::Orb),
            cursor: state.cursor,
            frame,
        }
    }

    fn take_over(&self) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        state.take_overs += 1;
        state.control = Some(BrowserControl::You);
        Ok(())
    }

    fn done(&self) {
        let mut state = self.state.lock().unwrap();
        state.dones += 1;
        state.control = Some(BrowserControl::Orb);
    }

    fn input(&self, input: PaneInput) -> Result<(), String> {
        let state = self.state.lock().unwrap();
        if state.control != Some(BrowserControl::You) {
            return Err("Take over first.".to_owned());
        }
        drop(state);
        self.state.lock().unwrap().inputs.push(input);
        Ok(())
    }
}

/// Whether `input` is a left mouse press.
pub fn is_press(input: &PaneInput) -> bool {
    matches!(
        input,
        PaneInput::Mouse {
            kind: app_core::PaneMouse::Pressed,
            button: PaneButton::Left,
            ..
        }
    )
}

/// Whether `input` is a scroll.
pub fn is_wheel(input: &PaneInput) -> bool {
    matches!(input, PaneInput::Wheel { .. })
}

/// Whether `input` is a key or text event.
pub fn is_key(input: &PaneInput) -> bool {
    matches!(input, PaneInput::Key { .. } | PaneInput::Text(_))
}
