//! The app's own title bar (design 5.3): 40 px with the icon, the name and the window buttons in the desktop's order.
//! Pressing on its empty part drags the window, a double click maximizes or restores it; the edges resize it.

use crate::icons::svg;
use crate::window::{ButtonLayout, WindowButton};
use dioxus::desktop::tao::event::{Event, WindowEvent};
use dioxus::desktop::tao::window::ResizeDirection;
use dioxus::desktop::{use_wry_event_handler, window};
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;
use postaci_core::strings::{text, S};

#[component]
pub fn TitleBar(
    title: String,
    layout: ButtonLayout,
    /// What the close button does instead of closing the window (the compose window asks first).
    on_close: Option<EventHandler<()>>,
    children: Element,
) -> Element {
    let maximized = use_maximized();
    let buttons = move |side: Vec<WindowButton>| {
        // A side without buttons keeps no room (the title bar's gap would push the logo off the rail's icons).
        if side.is_empty() {
            return rsx! {};
        }
        rsx! {
            div { class: "wcs",
                // No drag, and the focus stays where it was (Windows' caption buttons take none).
                onmousedown: |e| {
                    e.stop_propagation();
                    e.prevent_default();
                },
                ondoubleclick: |e| e.stop_propagation(),
                for button in side {
                    match button {
                        WindowButton::Minimize => rsx! {
                            button { class: "wc", tabindex: "-1", title: text(S::TitleBar_Minimize), "aria-label": text(S::TitleBar_Minimize),
                                onclick: |_| window().set_minimized(true), dangerous_inner_html: svg("minus", 15) }
                        },
                        WindowButton::Maximize => {
                            let label = if maximized() { text(S::TitleBar_Restore) } else { text(S::TitleBar_Maximize) };
                            rsx! {
                                button { class: "wc", tabindex: "-1", title: label, "aria-label": label,
                                    onclick: |_| window().toggle_maximized(), dangerous_inner_html: svg("square", 15) }
                            }
                        }
                        WindowButton::Close => rsx! {
                            button { class: "wc x", tabindex: "-1", title: text(S::TitleBar_Close), "aria-label": text(S::TitleBar_Close),
                                onclick: move |_| match on_close {
                                    Some(close) => close.call(()),
                                    None => window().close(),
                                },
                                dangerous_inner_html: svg("x", 15) }
                        },
                    }
                }
            }
        }
    };
    rsx! {
        div { class: "tb",
            onmousedown: |e| {
                if e.trigger_button() == Some(MouseButton::Primary) {
                    window().drag();
                }
            },
            ondoubleclick: |_| window().toggle_maximized(),
            {buttons(layout.left.clone())}
            span { class: "logo", dangerous_inner_html: svg("mail", 14) }
            span { class: "name", "{title}" }
            div { class: "grow" }
            div { class: "tb-extra", onmousedown: |e| e.stop_propagation(), ondoubleclick: |e| e.stop_propagation(), {children} }
            {buttons(layout.right.clone())}
        }
    }
}

/// Whether this window is maximized, followed as it changes.
pub fn use_maximized() -> Signal<bool> {
    let mut maximized = use_signal(|| window().is_maximized());
    use_wry_event_handler(move |event, _| {
        if let Event::WindowEvent { window_id, event: WindowEvent::Resized(_), .. } = event
            && *window_id == window().id()
        {
            let now = window().is_maximized();
            if now != *maximized.peek() {
                maximized.set(now);
            }
        }
    });
    maximized
}

/// Keeps the desktop told of the window's shadow (`rounded`: the app's own title bar, not maximized) as it changes
/// and as the window is resized.
pub fn use_window_shadow(rounded: bool) {
    let current = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(rounded)));
    current.set(rounded);
    use_effect(use_reactive!(|rounded| crate::window::apply_shadow(rounded)));
    use_wry_event_handler(move |event, _| {
        if let Event::WindowEvent { window_id, event: WindowEvent::Resized(_) | WindowEvent::Focused(true), .. } = event
            && *window_id == window().id()
        {
            crate::window::apply_shadow(current.get());
        }
    });
}

/// Invisible handles on the window's edges and corners: 6 px inside a window without a shadow, half in its shadow
/// with one.
#[component]
pub fn ResizeEdges() -> Element {
    const EDGES: [(&str, ResizeDirection); 8] = [
        ("n", ResizeDirection::North),
        ("s", ResizeDirection::South),
        ("e", ResizeDirection::East),
        ("w", ResizeDirection::West),
        ("ne", ResizeDirection::NorthEast),
        ("nw", ResizeDirection::NorthWest),
        ("se", ResizeDirection::SouthEast),
        ("sw", ResizeDirection::SouthWest),
    ];
    rsx! {
        for (edge, direction) in EDGES {
            div {
                key: "{edge}",
                class: "rz {edge}",
                onmousedown: move |e| {
                    e.stop_propagation();
                    let _ = window().drag_resize_window(direction);
                },
            }
        }
    }
}
