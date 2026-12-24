//! An override-redirect X11 window: the window manager leaves it alone,
//! so it takes no focus and shows in no list, and an empty input region
//! lets clicks through. Without a compositor nothing blends it, so it
//! takes the pill's own outline and shows no shadow.

use app_ui::recording_canvas::Bitmap;
use app_ui::recording_pill::{Edge, WINDOW};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    AtomEnum, ClipOrdering, ColormapAlloc, ConfigureWindowAux, ConnectionExt as _, CreateGCAux,
    CreateWindowAux, Gcontext, ImageFormat, Rectangle, StackMode, VisualClass, WindowClass,
};
use x11rb::rust_connection::RustConnection;

use super::{Area, Window, place, to_bgra};

/// A pixel this opaque belongs to the pill's outline.
const OUTLINE: u8 = 128;

pub struct X11Window {
    connection: RustConnection,
    screen: usize,
    window: u32,
    gc: Gcontext,
    edge: Edge,
    monitor: Area,
    scale: f32,
    size: [u16; 2],
    at: (i32, i32),
    blended: bool,
    mapped: bool,
    pixels: Vec<u8>,
}

impl X11Window {
    /// Whether an X server answers and has a 32-bit visual.
    pub fn available() -> bool {
        std::env::var_os("DISPLAY").is_some()
            && x11rb::connect(None)
                .is_ok_and(|(connection, screen)| visual(&connection, screen).is_some())
    }

    fn try_open(edge: Edge) -> Result<Option<Self>, Box<dyn std::error::Error>> {
        let (connection, screen) = x11rb::connect(None)?;
        let Some(visual) = visual(&connection, screen) else {
            return Ok(None);
        };
        let root = connection.setup().roots[screen].root;
        let Some(monitor) = working_monitor(&connection, root)? else {
            return Ok(None);
        };
        let scale = scale(&connection);
        let blended = composited(&connection, screen)?;
        let colors = connection.generate_id()?;
        connection.create_colormap(ColormapAlloc::NONE, colors, root, visual)?;
        let window = connection.generate_id()?;
        connection.create_window(
            32,
            window,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            &CreateWindowAux::new()
                .override_redirect(1)
                .background_pixel(0)
                .border_pixel(0)
                .colormap(colors),
        )?;
        connection.shape_rectangles(
            SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            window,
            0,
            0,
            &[],
        )?;
        let gc = connection.generate_id()?;
        connection.create_gc(gc, window, &CreateGCAux::new())?;
        let mut opened = Self {
            connection,
            screen,
            window,
            gc,
            edge,
            monitor,
            scale,
            size: [0, 0],
            at: (0, 0),
            blended,
            mapped: false,
            pixels: Vec::new(),
        };
        opened.place()?;
        Ok(Some(opened))
    }

    /// Put the window where its monitor and scale want it, above the rest.
    fn place(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let unit = f64::from(self.scale);
        let (x, y) = place(self.monitor, self.edge, unit);
        self.at = (x as i32, y as i32);
        self.size = [WINDOW.x, WINDOW.y].map(|side| (side * self.scale).round() as u16);
        self.connection.configure_window(
            self.window,
            &ConfigureWindowAux::new()
                .x(self.at.0)
                .y(self.at.1)
                .width(u32::from(self.size[0]))
                .height(u32::from(self.size[1]))
                .stack_mode(StackMode::ABOVE),
        )?;
        self.connection.flush()?;
        Ok(())
    }

    fn try_put(&mut self, bitmap: &Bitmap) -> Result<(), Box<dyn std::error::Error>> {
        if !self.blended {
            self.connection.shape_rectangles(
                SO::SET,
                SK::BOUNDING,
                ClipOrdering::UNSORTED,
                self.window,
                0,
                0,
                &outline(bitmap),
            )?;
        }
        if !self.mapped {
            self.mapped = true;
            self.connection.map_window(self.window)?;
        }
        self.pixels.resize(bitmap.rgba.len(), 0);
        to_bgra(&bitmap.rgba, &mut self.pixels);
        // As many rows at once as the server takes in one request.
        let row = bitmap.width * 4;
        let rows = ((self.connection.maximum_request_bytes() - 64) / row).max(1);
        for (index, pixels) in self.pixels.chunks(rows * row).enumerate() {
            self.connection.put_image(
                ImageFormat::Z_PIXMAP,
                self.window,
                self.gc,
                bitmap.width as u16,
                (pixels.len() / row) as u16,
                0,
                (index * rows) as i16,
                0,
                32,
                pixels,
            )?;
        }
        self.connection.flush()?;
        Ok(())
    }

    fn try_check(&mut self) -> Result<bool, Box<dyn std::error::Error>> {
        while self.connection.poll_for_event()?.is_some() {}
        let root = self.connection.setup().roots[self.screen].root;
        let here = monitors(&self.connection, root)?;
        if !here.contains(&self.monitor) {
            let Some(monitor) = working_monitor(&self.connection, root)? else {
                return Ok(false);
            };
            self.monitor = monitor;
        }
        self.place()?;
        Ok(true)
    }
}

impl Window for X11Window {
    fn open(edge: Edge) -> Option<Self> {
        Self::try_open(edge)
            .inspect_err(|error| tracing::info!(%error, "X11 refused the recording window"))
            .ok()
            .flatten()
    }

    fn scale(&self) -> f32 {
        self.scale
    }

    fn put(&mut self, bitmap: &Bitmap) {
        if let Err(error) = self.try_put(bitmap) {
            tracing::debug!(%error, "X11 took no picture");
        }
    }

    fn check(&mut self) -> bool {
        self.try_check().unwrap_or(false)
    }

    fn announce(&mut self, _: &str) {}
}

/// The 32-bit visual, whose fourth byte a compositor blends with.
fn visual(connection: &RustConnection, screen: usize) -> Option<u32> {
    connection
        .setup()
        .roots
        .get(screen)?
        .allowed_depths
        .iter()
        .filter(|depth| depth.depth == 32)
        .flat_map(|depth| &depth.visuals)
        .find(|visual| visual.class == VisualClass::TRUE_COLOR && visual.red_mask == 0x00ff_0000)
        .map(|visual| visual.visual_id)
}

/// Pixels per point, from the same setting the rest of the desktop reads.
fn scale(connection: &RustConnection) -> f32 {
    x11rb::resource_manager::new_from_default(connection)
        .ok()
        .and_then(|settings| settings.get_value::<f32>("Xft.dpi", "").ok().flatten())
        .map_or(1.0, |dpi| (dpi / 96.0).clamp(1.0, 4.0))
}

fn composited(
    connection: &RustConnection,
    screen: usize,
) -> Result<bool, Box<dyn std::error::Error>> {
    let atom = connection
        .intern_atom(false, format!("_NET_WM_CM_S{screen}").as_bytes())?
        .reply()?
        .atom;
    Ok(connection.get_selection_owner(atom)?.reply()?.owner != x11rb::NONE)
}

fn monitors(
    connection: &RustConnection,
    root: u32,
) -> Result<Vec<Area>, Box<dyn std::error::Error>> {
    Ok(connection
        .randr_get_monitors(root, true)?
        .reply()?
        .monitors
        .iter()
        .map(|monitor| Area {
            x: f64::from(monitor.x),
            y: f64::from(monitor.y),
            width: f64::from(monitor.width),
            height: f64::from(monitor.height),
        })
        .collect())
}

/// The monitor under the middle of the window you type in, or else under
/// the pointer.
fn working_monitor(
    connection: &RustConnection,
    root: u32,
) -> Result<Option<Area>, Box<dyn std::error::Error>> {
    let monitors = monitors(connection, root)?;
    let at = |(x, y): (f64, f64)| {
        monitors
            .iter()
            .find(|m| (m.x..m.x + m.width).contains(&x) && (m.y..m.y + m.height).contains(&y))
            .copied()
    };
    if let Some(found) = active_middle(connection, root).ok().flatten().and_then(at) {
        return Ok(Some(found));
    }
    let pointer = connection.query_pointer(root)?.reply()?;
    Ok(at((f64::from(pointer.root_x), f64::from(pointer.root_y)))
        .or_else(|| monitors.first().copied()))
}

fn active_middle(
    connection: &RustConnection,
    root: u32,
) -> Result<Option<(f64, f64)>, Box<dyn std::error::Error>> {
    let atom = connection
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")?
        .reply()?
        .atom;
    let active = connection
        .get_property(false, root, atom, AtomEnum::WINDOW, 0, 1)?
        .reply()?
        .value32()
        .and_then(|mut values| values.next())
        .filter(|window| *window != x11rb::NONE);
    let Some(active) = active else {
        return Ok(None);
    };
    let size = connection.get_geometry(active)?.reply()?;
    let corner = connection
        .translate_coordinates(active, root, 0, 0)?
        .reply()?;
    Ok(Some((
        f64::from(corner.dst_x) + f64::from(size.width) / 2.0,
        f64::from(corner.dst_y) + f64::from(size.height) / 2.0,
    )))
}

/// The pill's opaque part, one rectangle for each run of pixels in a row.
fn outline(bitmap: &Bitmap) -> Vec<Rectangle> {
    let mut runs = Vec::new();
    for (y, row) in bitmap.rgba.chunks_exact(bitmap.width * 4).enumerate() {
        let mut start = None;
        for x in 0..=bitmap.width {
            let inside = x < bitmap.width && row[x * 4 + 3] >= OUTLINE;
            match (inside, start) {
                (true, None) => start = Some(x),
                (false, Some(from)) => {
                    start = None;
                    runs.push(Rectangle {
                        x: from as i16,
                        y: y as i16,
                        width: (x - from) as u16,
                        height: 1,
                    });
                }
                _ => {}
            }
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_outline_holds_the_opaque_pixels_row_by_row() {
        let mut bitmap = Bitmap {
            width: 5,
            height: 2,
            rgba: vec![0; 40],
        };
        for (x, y, alpha) in [(1, 0, 255), (2, 0, 200), (4, 0, 128), (0, 1, 127)] {
            bitmap.rgba[(y * 5 + x) * 4 + 3] = alpha;
        }
        let runs: Vec<_> = outline(&bitmap)
            .iter()
            .map(|run| (run.x, run.y, run.width))
            .collect();
        assert_eq!(runs, [(1, 0, 2), (4, 0, 1)]);
    }
}
