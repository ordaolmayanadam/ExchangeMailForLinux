//! Postacı's state and behaviour, without the interface: the Rust counterpart of `ExchangeMail.ViewModels` and its
//! texts. Nothing here depends on Dioxus or on the desktop; the app asks for those through traits.

pub mod app_info;
pub mod auto_reply;
pub mod calendar;
pub mod calendar_share;
pub mod clock;
pub mod compose;
pub mod contacts;
pub mod diagnostics;
pub mod error_text;
pub mod format;
pub mod login;
pub mod mail;
pub mod message_html;
pub mod model;
pub mod notifications;
pub mod palette;
pub mod paths;
pub mod preferences;
pub mod reminders;
pub mod session;
pub mod settings;
pub mod settings_page;
pub mod settings_view;
pub mod startup;
pub mod strings;
pub mod theme;

#[cfg(test)]
pub(crate) mod test_dir;
