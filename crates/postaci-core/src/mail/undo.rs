//! "“Kemal Aksoy” silindi · Geri al" after a delete or a move (C# `UndoOffer`): it was done without a question, and
//! Undo puts it back while the offer lasts.

use std::time::Duration;

/// How long Undo is offered.
pub const UNDO_LASTS: Duration = Duration::from_secs(10);

/// What was done ("“Kemal Aksoy” silindi"), shown with Undo while it can be undone.
#[derive(Debug, Clone, PartialEq)]
pub struct UndoOffer {
    pub text: String,
}
