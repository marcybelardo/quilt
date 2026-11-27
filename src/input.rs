use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent,
        KeyState, KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
    },
    input::{
        keyboard::{keysyms, FilterResult},
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    utils::SERIAL_COUNTER,
};

use crate::state::QuiltState;

/// Route input events from any Smithay `InputBackend` (winit in Phase 0, libinput in Phase 3)
/// into the compositor's `Seat` and window focus state.
pub fn process_input_event<B: InputBackend>(state: &mut QuiltState, event: InputEvent<B>) {
    match event {
        InputEvent::Keyboard { event, .. } => handle_keyboard::<B>(state, event),
        InputEvent::PointerMotion { event, .. } => handle_pointer_motion::<B>(state, event),
        InputEvent::PointerMotionAbsolute { event, .. } => {
            handle_pointer_motion_absolute::<B>(state, event)
        }
        InputEvent::PointerButton { event, .. } => handle_pointer_button::<B>(state, event),
        InputEvent::PointerAxis { event, .. } => handle_pointer_axis::<B>(state, event),
        _ => {}
    }
}

fn handle_keyboard<B: InputBackend>(state: &mut QuiltState, event: B::KeyboardKeyEvent) {
    let Some(keyboard) = state.seat.get_keyboard() else {
        return;
    };

    let serial = SERIAL_COUNTER.next_serial();
    let time = Event::time_msec(&event);
    let keycode = event.key_code();
    let key_state = event.state();

    keyboard.input::<(), _>(
        state,
        keycode,
        key_state,
        serial,
        time,
        |state, modifiers, handle| {
            if key_state == KeyState::Pressed && modifiers.logo {
                let sym = handle.modified_sym();
                if sym == keysyms::KEY_q.into() || sym == keysyms::KEY_Escape.into() {
                    state.loop_signal.stop();
                    return FilterResult::Intercept(());
                }
            }
            FilterResult::Forward
        },
    );
}

fn handle_pointer_motion<B: InputBackend>(state: &mut QuiltState, event: B::PointerMotionEvent) {
    let Some(pointer) = state.seat.get_pointer() else {
        return;
    };

    let pos = pointer.current_location() + event.delta();
    let under = state.surface_under(pos);
    let serial = SERIAL_COUNTER.next_serial();
    let time = Event::time_msec(&event);

    pointer.motion(
        state,
        under,
        &MotionEvent {
            location: pos,
            serial,
            time,
        },
    );
    pointer.frame(state);
}

fn handle_pointer_motion_absolute<B: InputBackend>(
    state: &mut QuiltState,
    event: B::PointerMotionAbsoluteEvent,
) {
    let Some(output) = state.space.outputs().next().cloned() else {
        return;
    };
    let Some(output_geo) = state.space.output_geometry(&output) else {
        return;
    };
    let Some(pointer) = state.seat.get_pointer() else {
        return;
    };

    let pos = event.position_transformed(output_geo.size) + output_geo.loc.to_f64();
    let under = state.surface_under(pos);
    let serial = SERIAL_COUNTER.next_serial();
    let time = Event::time_msec(&event);

    pointer.motion(
        state,
        under,
        &MotionEvent {
            location: pos,
            serial,
            time,
        },
    );
    pointer.frame(state);
}

fn handle_pointer_button<B: InputBackend>(state: &mut QuiltState, event: B::PointerButtonEvent) {
    let Some(pointer) = state.seat.get_pointer() else {
        return;
    };
    let Some(keyboard) = state.seat.get_keyboard() else {
        return;
    };

    let serial = SERIAL_COUNTER.next_serial();
    let button = event.button_code();
    let button_state = event.state();
    let time = Event::time_msec(&event);

    if button_state == ButtonState::Pressed && !pointer.is_grabbed() {
        let pos = pointer.current_location();
        if let Some((window, _loc)) = state
            .space
            .element_under(pos)
            .map(|(w, l)| (w.clone(), l))
        {
            // Click-to-focus: raise the window and route keyboard input to its surface.
            state.space.raise_element(&window, true);
            let focus = window.toplevel().map(|t| t.wl_surface().clone());
            keyboard.set_focus(state, focus, serial);
            for elem in state.space.elements() {
                elem.set_activated(elem == &window);
                if let Some(toplevel) = elem.toplevel() {
                    toplevel.send_pending_configure();
                }
            }
        } else {
            keyboard.set_focus(state, None, serial);
            for elem in state.space.elements() {
                elem.set_activated(false);
                if let Some(toplevel) = elem.toplevel() {
                    toplevel.send_pending_configure();
                }
            }
        }
    }

    pointer.button(
        state,
        &ButtonEvent {
            button,
            state: button_state,
            serial,
            time,
        },
    );
    pointer.frame(state);
}

fn handle_pointer_axis<B: InputBackend>(state: &mut QuiltState, event: B::PointerAxisEvent) {
    let Some(pointer) = state.seat.get_pointer() else {
        return;
    };

    let source = event.source();
    let horizontal_amount = event.amount(Axis::Horizontal).unwrap_or_else(|| {
        event
            .amount_v120(Axis::Horizontal)
            .map(|v| v * 15.0 / 120.0)
            .unwrap_or(0.0)
    });
    let vertical_amount = event.amount(Axis::Vertical).unwrap_or_else(|| {
        event
            .amount_v120(Axis::Vertical)
            .map(|v| v * 15.0 / 120.0)
            .unwrap_or(0.0)
    });

    let mut frame = AxisFrame::new(Event::time_msec(&event)).source(source);
    if horizontal_amount != 0.0 {
        frame = frame.value(Axis::Horizontal, horizontal_amount);
        if let Some(discrete) = event.amount_v120(Axis::Horizontal) {
            frame = frame.v120(Axis::Horizontal, discrete as i32);
        }
    }
    if vertical_amount != 0.0 {
        frame = frame.value(Axis::Vertical, vertical_amount);
        if let Some(discrete) = event.amount_v120(Axis::Vertical) {
            frame = frame.v120(Axis::Vertical, discrete as i32);
        }
    }

    if source == AxisSource::Finger {
        if event.amount(Axis::Horizontal) == Some(0.0) {
            frame = frame.stop(Axis::Horizontal);
        }
        if event.amount(Axis::Vertical) == Some(0.0) {
            frame = frame.stop(Axis::Vertical);
        }
    }

    pointer.axis(state, frame);
    pointer.frame(state);
}
