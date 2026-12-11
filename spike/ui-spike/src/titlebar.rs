//! Kendi çizdiğimiz başlık çubuğu ve kenar tutamaçları.

use dioxus::desktop::tao::window::ResizeDirection;
use dioxus::desktop::window;
use dioxus::prelude::*;

const ICON_MIN: &str = r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M5 12h14"/></svg>"#;
const ICON_MAX: &str = r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><rect x="5" y="5" width="14" height="14" rx="2"/></svg>"#;
const ICON_CLOSE: &str = r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M18 6 6 18M6 6l12 12"/></svg>"#;
const ICON_MAIL: &str = r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="2"/><path d="m22 7-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 7"/></svg>"#;

/// 40 px başlık çubuğu. Boş alanda basılınca pencere sürüklenir, çift tıklayınca büyür/küçülür.
/// `children` başlıkla pencere düğmeleri arasına konur (deneme düğmeleri için).
#[component]
pub fn TitleBar(title: String, children: Element) -> Element {
    rsx! {
        div { class: "tb",
            onmousedown: |e| {
                if e.trigger_button() == Some(dioxus::html::input_data::MouseButton::Primary) {
                    window().drag();
                }
            },
            ondoubleclick: |_| window().toggle_maximized(),
            span { class: "logo", dangerous_inner_html: ICON_MAIL }
            span { class: "name", "{title}" }
            div { class: "grow" }
            // Düğmelerde basma olayı sürüklemeyi başlatmasın.
            div { style: "display:flex;gap:6px;align-items:center",
                onmousedown: |e| e.stop_propagation(),
                ondoubleclick: |e| e.stop_propagation(),
                {children}
                button { class: "wc", title: "Küçült", onclick: |_| window().set_minimized(true), dangerous_inner_html: ICON_MIN }
                button { class: "wc", title: "Büyüt", onclick: |_| window().toggle_maximized(), dangerous_inner_html: ICON_MAX }
                button { class: "wc x", title: "Kapat", onclick: |_| window().close(), dangerous_inner_html: ICON_CLOSE }
            }
        }
    }
}

/// Pencere kenarlarında 6 px görünmez tutamaçlar; sekiz yönde boyutlandırır.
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
        for (cls, dir) in EDGES {
            div {
                key: "{cls}",
                class: "rz {cls}",
                onmousedown: move |e| {
                    e.stop_propagation();
                    let _ = window().drag_resize_window(dir);
                },
            }
        }
    }
}
