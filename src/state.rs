use std::time::Instant;

use smithay::{
    desktop::{PopupManager, Space, Window, WindowSurfaceType},
    input::{keyboard::XkbConfig, Seat, SeatState},
    reexports::{
        calloop::LoopSignal,
        wayland_server::{
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
            Display, DisplayHandle,
        },
    },
    utils::{Logical, Point},
    wayland::{
        compositor::CompositorClientState,
        compositor::CompositorState,
        output::OutputManagerState,
        selection::data_device::DataDeviceState,
        shell::xdg::XdgShellState,
        shm::ShmState,
    },
};

/// Core compositor state shared across protocol handlers, the event loop, and backends.
///
/// Kept backend-agnostic (no `winit` or `DRM` types) so Phase 1's 2D world camera
/// and Phase 3's bare-metal backend can plug in without restructuring state.
pub struct QuiltState {
    pub start_time: Instant,
    pub space: Space<Window>,
    pub popups: PopupManager,

    // Wayland protocol globals
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub shm_state: ShmState,
    // Kept alive: owns the wl_output and xdg_output globals.
    #[allow(dead_code)]
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Self>,
    pub data_device_state: DataDeviceState,

    // Input & event loop plumbing
    pub seat: Seat<Self>,
    pub loop_signal: LoopSignal,
    pub display_handle: DisplayHandle,
}

impl QuiltState {
    pub fn new(display: &Display<Self>, loop_signal: LoopSignal) -> Self {
        let display_handle = display.handle();

        // Register core Wayland globals so clients can allocate buffers,
        // create surfaces, open xdg_toplevel windows, and receive input.
        let compositor_state = CompositorState::new::<Self>(&display_handle);
        let xdg_shell_state = XdgShellState::new::<Self>(&display_handle);
        let shm_state = ShmState::new::<Self>(&display_handle, vec![]);
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&display_handle);
        let data_device_state = DataDeviceState::new::<Self>(&display_handle);

        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&display_handle, "quilt");
        seat.add_keyboard(XkbConfig::default(), 200, 25)
            .expect("failed to initialize xkb keyboard on seat");
        seat.add_pointer();

        Self {
            start_time: Instant::now(),
            space: Space::default(),
            popups: PopupManager::default(),
            compositor_state,
            xdg_shell_state,
            shm_state,
            output_manager_state,
            seat_state,
            data_device_state,
            seat,
            loop_signal,
            display_handle,
        }
    }

    /// Resolve the Wayland surface and its origin under a logical point.
    ///
    /// Phase 1's 2D world camera/zoom transform will slot in here.
    pub fn surface_under(
        &self,
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        let (window, window_loc) = self.space.element_under(pos)?;
        let (surface, surface_offset) =
            window.surface_under(pos - window_loc.to_f64(), WindowSurfaceType::ALL)?;
        Some((surface, (surface_offset + window_loc).to_f64()))
    }
}

/// Per-client state attached when a Wayland client connects to the listening socket.
#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, client_id: ClientId) {
        tracing::debug!(?client_id, "Wayland client initialized");
    }

    fn disconnected(&self, client_id: ClientId, reason: DisconnectReason) {
        tracing::debug!(?client_id, ?reason, "Wayland client disconnected");
    }
}
