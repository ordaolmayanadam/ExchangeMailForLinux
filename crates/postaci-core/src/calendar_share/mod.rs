//! The calendar as the app gives it to other programs on this computer (Linux only: the session's D-Bus, and through
//! it `postaci mcp` for local agents). What is given, and what is left out, is decided here and nowhere else: a private
//! event is only its time and status, and links go without their query, where meeting services put the password.

pub mod content;
pub mod range;
mod service;

pub use service::{CalendarShare, Shown};

/// Why the calendar was not given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareError {
    /// Turned off in Settings.
    Disabled,
    /// No mailbox is open (or its password was refused).
    SignedOut,
    /// Exchange could not be reached, or did not answer in time.
    Offline,
    /// Dates that can't be read, end before start, or more than [`range::MAX_DAYS`] days.
    InvalidRange,
    /// No such event (any more).
    NotFound,
}

impl ShareError {
    pub const ALL: [ShareError; 5] =
        [ShareError::Disabled, ShareError::SignedOut, ShareError::Offline, ShareError::InvalidRange, ShareError::NotFound];

    /// The error's name on the bus, and in the log.
    pub fn name(self) -> &'static str {
        match self {
            ShareError::Disabled => "Disabled",
            ShareError::SignedOut => "SignedOut",
            ShareError::Offline => "Offline",
            ShareError::InvalidRange => "InvalidRange",
            ShareError::NotFound => "NotFound",
        }
    }

    /// For the agent that asked: what is wrong and what helps.
    pub fn message(self) -> &'static str {
        match self {
            ShareError::Disabled => "Calendar access for local agents is off. The user can turn it on in Postacı: Settings > Calendar.",
            ShareError::SignedOut => "No mailbox is open in Postacı. Ask the user to sign in there.",
            ShareError::Offline => "Postacı could not reach the Exchange server. Try again later.",
            ShareError::InvalidRange => {
                "The range is not valid. Give start and end as YYYY-MM-DD or RFC 3339 times, end after start, at most 62 days apart."
            }
            ShareError::NotFound => "There is no such event (any more). List the events again for current ids.",
        }
    }
}
