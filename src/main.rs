mod handlers;
mod input;
mod state;
mod winit;

use std::{process::Command, sync::Arc};

use smithay::{
    reexports::{
        calloop::{generic::Generic, EventLoop, Interest, Mode, PostAction},
        wayland_server::Display,
    },
    wayland::socket::ListeningSocketSource,
};
use tracing_subscriber::EnvFilter;

use crate::state::{ClientState, QuiltState};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(env_filter).init();

    // Create the calloop event loop and the Wayland display server.
    let event_loop: EventLoop<QuiltState> = EventLoop::try_new()?;
    let display: Display<QuiltState> = Display::new()?;

    // Bind an available Wayland socket (e.g., wayland-1) and wrap it as a calloop source.
    let listening_socket = ListeningSocketSource::new_auto()?;
    let socket_name = listening_socket.socket_name().to_os_string();

    println!(
        "WAYLAND_DISPLAY={}",
        socket_name.to_string_lossy()
    );
    tracing::info!(?socket_name, "Listening on Wayland socket");

    let mut state = QuiltState::new(&display, event_loop.get_signal());

    let loop_handle = event_loop.handle();

    // Accept new Wayland client connections as they arrive on the socket.
    loop_handle.insert_source(listening_socket, |client_stream, _, state| {
        if let Err(err) = state
            .display_handle
            .insert_client(client_stream, Arc::new(ClientState::default()))
        {
            tracing::warn!(?err, "failed to insert Wayland client");
        }
    })?;

    // Dispatch incoming Wayland protocol messages whenever the display fd is readable.
    loop_handle.insert_source(
        Generic::new(display, Interest::READ, Mode::Level),
        |_, display, state| {
            // SAFETY: Display is owned by this calloop source and not moved out.
            unsafe {
                if let Err(err) = display.get_mut().dispatch_clients(state) {
                    tracing::warn!(?err, "failed to dispatch Wayland clients");
                }
            }
            Ok(PostAction::Continue)
        },
    )?;

    // Spawn any CLI-requested client only after winit::run enters the event loop,
    // so it never races or orphans if nested window initialization fails.
    let mut args = std::env::args_os().skip(1);
    if let Some(program) = args.next() {
        let rest: Vec<_> = args.collect();
        let client_socket = socket_name.clone();
        loop_handle.insert_idle(move |_| {
            tracing::info!(?program, "Spawning initial Wayland client");
            if let Err(err) = Command::new(&program)
                .args(&rest)
                .env("WAYLAND_DISPLAY", &client_socket)
                .spawn()
            {
                tracing::error!(?program, ?err, "failed to spawn initial client");
            }
        });
    }

    if let Err(err) = winit::run(event_loop, &mut state) {
        let host_wayland = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "<unset>".into());
        let host_display = std::env::var("DISPLAY").unwrap_or_else(|_| "<unset>".into());
        return Err(format!(
            "failed to start nested winit backend (host WAYLAND_DISPLAY={host_wayland}, DISPLAY={host_display}): {err}"
        )
        .into());
    }

    Ok(())
}
