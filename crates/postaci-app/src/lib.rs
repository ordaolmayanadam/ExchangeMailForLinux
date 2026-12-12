//! Postacı's desktop interface (Dioxus; WebKitGTK on Linux). The pages draw the core's view models and hold no logic
//! of their own: what a page does is in `postaci-core`.

pub mod args;
pub mod bind;
pub mod desktop;
pub mod icons;
pub mod shell;
pub mod theme;
pub mod titlebar;
pub mod window;

/// The page's style: layout, sizes and the Buzul look. Colors come only from the palette's variables.
pub const APP_CSS: &str = include_str!("../assets/app.css");
