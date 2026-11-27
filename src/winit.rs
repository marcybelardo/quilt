use std::time::Duration;

use smithay::{
    backend::{
        renderer::{
            damage::OutputDamageTracker,
            element::surface::WaylandSurfaceRenderElement,
            gles::GlesRenderer,
        },
        winit::{self, WinitEvent},
    },
    desktop::space::render_output,
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::calloop::EventLoop,
    utils::Transform,
};

use crate::{input, state::QuiltState};

const CLEAR_COLOR: [f32; 4] = [0.1, 0.11, 0.13, 1.0];

/// Initialize the nested `winit` window, create a Wayland `Output`, and run the compositor loop.
pub fn run(
    mut event_loop: EventLoop<'static, QuiltState>,
    state: &mut QuiltState,
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut backend, mut winit_events) = winit::init::<GlesRenderer>()?;

    let mode = Mode {
        size: backend.window_size(),
        refresh: 60_000,
    };

    let output = Output::new(
        "winit".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Smithay".to_string(),
            model: "Winit".to_string(),
        },
    );
    let _global = output.create_global::<QuiltState>(&state.display_handle);
    // Winit's GLES framebuffer has a bottom-left origin, so flip 180° for Wayland's top-left coords.
    output.change_current_state(
        Some(mode),
        Some(Transform::Flipped180),
        None,
        Some((0, 0).into()),
    );
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));

    let mut damage_tracker = OutputDamageTracker::from_output(&output);

    // Drive calloop alongside winit's event pump. A short timeout keeps winit
    // responsive while still waking immediately on Wayland client socket activity.
    event_loop.run(Some(Duration::from_millis(16)), state, |state| {
        winit_events.dispatch_new_events(|event| match event {
            WinitEvent::Resized { size, .. } => {
                output.change_current_state(
                    Some(Mode {
                        size,
                        refresh: 60_000,
                    }),
                    None,
                    None,
                    None,
                );
            }
            WinitEvent::Input(event) => {
                input::process_input_event(state, event);
            }
            WinitEvent::CloseRequested => {
                state.loop_signal.stop();
            }
            WinitEvent::Redraw | WinitEvent::Focus(_) => {}
        });

        render_frame(&mut backend, &output, &mut damage_tracker, state);
    })?;

    Ok(())
}

/// Render the `Space<Window>` to the nested `winit` surface, submit damage,
/// send frame callbacks to clients, and flush pending Wayland events.
fn render_frame(
    backend: &mut winit::WinitGraphicsBackend<GlesRenderer>,
    output: &Output,
    damage_tracker: &mut OutputDamageTracker,
    state: &mut QuiltState,
) {
    let age = backend.buffer_age().unwrap_or(0);

    let render_damage = {
        let Ok((renderer, mut framebuffer)) = backend.bind() else {
            tracing::warn!("failed to bind winit framebuffer");
            return;
        };

        let render_result = render_output::<_, WaylandSurfaceRenderElement<GlesRenderer>, _, _>(
            output,
            renderer,
            &mut framebuffer,
            1.0,
            age,
            [&state.space],
            &[],
            damage_tracker,
            CLEAR_COLOR,
        );

        match render_result {
            Ok(result) => result.damage,
            Err(err) => {
                tracing::warn!(?err, "failed to render output");
                None
            }
        }
    };

    if let Some(damage) = render_damage {
        if let Err(err) = backend.submit(Some(damage)) {
            tracing::warn!(?err, "failed to submit winit frame");
        }
    }

    // Notify clients that their frame has been presented so they can schedule the next one.
    let elapsed = state.start_time.elapsed();
    for window in state.space.elements() {
        window.send_frame(output, elapsed, Some(Duration::ZERO), |_, _| {
            Some(output.clone())
        });
    }

    state.space.refresh();
    state.popups.cleanup();
    let _ = state.display_handle.flush_clients();
}
