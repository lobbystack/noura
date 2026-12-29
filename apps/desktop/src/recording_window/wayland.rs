//! A layer-shell surface, which KDE, Sway, Hyprland and others show above
//! full-screen apps. The desktop picks the screen: the one you work on.

use app_ui::recording_canvas::Bitmap;
use app_ui::recording_pill::{Edge, INSET, WINDOW};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shm::{Shm, ShmHandler, slot::SlotPool};
use smithay_client_toolkit::{
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    registry_handlers,
};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_output, wl_shm, wl_surface};
use wayland_client::{Connection, EventQueue, QueueHandle};

use super::{MARGIN, Window, to_bgra};

pub struct WaylandWindow {
    queue: EventQueue<State>,
    state: State,
    layer: LayerSurface,
    pool: SlotPool,
}

struct State {
    registry: RegistryState,
    outputs: OutputState,
    shm: Shm,
    scale: i32,
    ready: bool,
    closed: bool,
}

/// The desktop's connection with the parts a surface needs, when it has
/// them.
fn connect() -> Option<(EventQueue<State>, State, CompositorState, LayerShell)> {
    std::env::var_os("WAYLAND_DISPLAY")?;
    let connection = Connection::connect_to_env().ok()?;
    let (globals, queue) = registry_queue_init(&connection).ok()?;
    let handle = queue.handle();
    let compositor = CompositorState::bind(&globals, &handle).ok()?;
    let shell = LayerShell::bind(&globals, &handle).ok()?;
    let state = State {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &handle),
        shm: Shm::bind(&globals, &handle).ok()?,
        scale: 1,
        ready: false,
        closed: false,
    };
    Some((queue, state, compositor, shell))
}

impl WaylandWindow {
    pub fn available() -> bool {
        connect().is_some()
    }
}

impl Window for WaylandWindow {
    fn open(edge: Edge) -> Option<Self> {
        let (mut queue, mut state, compositor, shell) = connect()?;
        let handle = queue.handle();
        let surface = compositor.create_surface(&handle);
        // Clicks go through to what's under it.
        let nowhere = Region::new(&compositor).ok()?;
        surface.set_input_region(Some(nowhere.wl_region()));
        let layer = shell.create_layer_surface(
            &handle,
            surface,
            Layer::Overlay,
            Some("noura-recording"),
            None,
        );
        let gap = (MARGIN - INSET) as i32;
        match edge {
            Edge::Top => {
                layer.set_anchor(Anchor::TOP);
                layer.set_margin(gap, 0, 0, 0);
            }
            Edge::Bottom => {
                layer.set_anchor(Anchor::BOTTOM);
                layer.set_margin(0, 0, gap, 0);
            }
        }
        // It takes no room of its own and stays clear of panels.
        layer.set_exclusive_zone(0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(WINDOW.x as u32, WINDOW.y as u32);
        layer.commit();
        for _ in 0..5 {
            queue.roundtrip(&mut state).ok()?;
            if state.ready || state.closed {
                break;
            }
        }
        if !state.ready || state.closed {
            return None;
        }
        let pool = SlotPool::new((WINDOW.x * WINDOW.y) as usize * 4 * 4, &state.shm).ok()?;
        Some(Self {
            queue,
            state,
            layer,
            pool,
        })
    }

    /// Whole numbers only: the desktop scales the picture down for a
    /// screen in between.
    fn scale(&self) -> f32 {
        self.state.scale as f32
    }

    fn put(&mut self, bitmap: &Bitmap) {
        let (width, height) = (bitmap.width as i32, bitmap.height as i32);
        if let Ok((buffer, pixels)) =
            self.pool
                .create_buffer(width, height, width * 4, wl_shm::Format::Argb8888)
        {
            to_bgra(&bitmap.rgba, pixels);
            let surface = self.layer.wl_surface();
            surface.set_buffer_scale((width / WINDOW.x as i32).max(1));
            surface.damage_buffer(0, 0, width, height);
            if buffer.attach_to(surface).is_ok() {
                self.layer.commit();
            }
        }
        // Sends the frame, and hears a new scale or that the screen went.
        self.state.closed |= self.queue.roundtrip(&mut self.state).is_err();
    }

    fn check(&mut self) -> bool {
        self.state.closed |= self.queue.roundtrip(&mut self.state).is_err();
        !self.state.closed
    }

    fn announce(&mut self, _: &str) {}
}

impl CompositorHandler for State {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        scale: i32,
    ) {
        self.scale = scale.clamp(1, 4);
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for State {
    /// The screen went away.
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.closed = true;
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &LayerSurface,
        _: LayerSurfaceConfigure,
        _: u32,
    ) {
        self.ready = true;
    }
}

impl ShmHandler for State {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }

    registry_handlers![OutputState];
}

delegate_compositor!(State);
delegate_output!(State);
delegate_shm!(State);
delegate_layer!(State);
delegate_registry!(State);
