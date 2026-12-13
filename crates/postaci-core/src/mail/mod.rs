//! The mail page: its folders, rows and the message in the reading pane.

pub mod attachments;
pub mod cache;
pub mod folders;
pub mod items;
pub mod list;
pub mod main;
pub mod move_targets;
pub mod search;
pub mod undo;
pub mod watcher;

#[cfg(test)]
pub(crate) mod fixtures;
