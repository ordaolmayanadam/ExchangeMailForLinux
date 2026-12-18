//! The settings page as data (design, "Yaklaşımlar"): its sections, groups and cards, the keyboard shortcut list and
//! the settings search. The page draws from this and the search finds in it, so the two never disagree.

pub mod layout;
pub mod search;
pub mod shortcut_list;

#[cfg(test)]
mod tests;
