//! Messages read lately, kept to show again at once (C# `ReadingCache`). Only in memory: nothing of the mail is
//! written to disk.

use postaci_ews::model::{MailDetail, ThreadMessage};
use std::collections::{HashSet, VecDeque};

/// A message as the server sent it, with its conversation and the pictures its body shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub detail: MailDetail,
    pub thread: Option<Vec<ThreadMessage>>,
    /// The pictures in the body, already loaded: content id and data URI.
    pub inline_images: Vec<(String, String)>,
}

impl Entry {
    fn size(&self) -> usize {
        self.detail.body.chars().count()
            + self.thread.iter().flatten().map(|m| m.body.chars().count()).sum::<usize>()
            + self.inline_images.iter().map(|(_, data)| data.chars().count()).sum::<usize>()
    }
}

/// Up to `capacity` messages and about `max_chars` characters of text and pictures; the one used longest ago goes
/// first.
pub struct ReadingCache {
    capacity: usize,
    max_chars: usize,
    /// Newest first.
    order: VecDeque<(String, Entry, usize)>,
    size: usize,
}

impl Default for ReadingCache {
    fn default() -> ReadingCache {
        ReadingCache::new(50, 40_000_000)
    }
}

impl ReadingCache {
    pub fn new(capacity: usize, max_chars: usize) -> ReadingCache {
        ReadingCache { capacity, max_chars, order: VecDeque::new(), size: 0 }
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    fn position(&self, key: &str) -> Option<usize> {
        self.order.iter().position(|(k, _, _)| k == key)
    }

    /// Whether the message is kept, without counting as a use.
    pub fn contains(&self, key: &str) -> bool {
        self.position(key).is_some()
    }

    pub fn get(&mut self, key: &str) -> Option<Entry> {
        let at = self.position(key)?;
        let node = self.order.remove(at)?;
        let entry = node.1.clone();
        self.order.push_front(node);
        Some(entry)
    }

    pub fn put(&mut self, key: &str, entry: Entry) {
        self.remove(key);
        let size = entry.size();
        if size > self.max_chars {
            return; // would push out everything else
        }
        self.order.push_front((key.to_owned(), entry, size));
        self.size += size;
        while self.order.len() > self.capacity || self.size > self.max_chars {
            if let Some((_, _, gone)) = self.order.pop_back() {
                self.size -= gone;
            }
        }
    }

    /// The message is kept under a new key: its change key changed with something that does not change what is
    /// shown (its read state, set here).
    pub fn rekey(&mut self, from: &str, to: &str) {
        if from == to || !self.contains(from) {
            return;
        }
        self.remove(to);
        if let Some(at) = self.position(from) {
            self.order[at].0 = to.to_owned();
        }
    }

    /// Kept conversations take the read state just set here (their unread messages show open).
    pub fn set_read(&mut self, item_ids: &HashSet<String>, is_read: bool) {
        for (_, entry, _) in &mut self.order {
            for m in entry.thread.iter_mut().flatten() {
                if item_ids.contains(&m.item_id.id) {
                    m.is_read = is_read;
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.order.clear();
        self.size = 0;
    }

    fn remove(&mut self, key: &str) {
        if let Some(at) = self.position(key)
            && let Some((_, _, size)) = self.order.remove(at)
        {
            self.size -= size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_ews::model::{Importance, ItemId};

    fn detail(id: &str, body: &str) -> MailDetail {
        MailDetail {
            item_id: ItemId::new(id, Some("ck".into())),
            subject: "Konu".into(),
            from: None,
            to: vec![],
            cc: vec![],
            bcc: vec![],
            sent: None,
            received: None,
            body: body.into(),
            is_html: true,
            is_read: true,
            importance: Importance::Normal,
            attachments: vec![],
            item_class: None,
        }
    }

    fn entry(id: &str) -> Entry {
        Entry { detail: detail(id, "<p>x</p>"), thread: None, inline_images: vec![] }
    }

    #[test]
    fn the_cache_keeps_the_messages_used_last() {
        let mut cache = ReadingCache::new(3, 40_000_000);
        for id in ["a", "b", "c"] {
            cache.put(id, entry(id));
        }
        assert!(cache.get("a").is_some()); // used again: now the newest
        cache.put("d", entry("d"));
        assert!(cache.get("b").is_none());
        assert!(cache.get("a").is_some());
        assert!(cache.get("c").is_some());
        assert!(cache.get("d").is_some());
    }

    #[test]
    fn the_cache_stays_under_its_size_counting_inline_pictures() {
        let mut cache = ReadingCache::new(50, 1000);
        cache.put("a", Entry { inline_images: vec![("p1".into(), "x".repeat(600))], ..entry("a") });
        cache.put("b", Entry { inline_images: vec![("p2".into(), "x".repeat(600))], ..entry("b") });
        assert!(cache.get("a").is_none());
        assert!(cache.get("b").is_some());
    }

    #[test]
    fn a_message_larger_than_the_whole_cache_is_not_kept() {
        let mut cache = ReadingCache::new(50, 1000);
        cache.put("a", entry("a"));
        cache.put("big", Entry { detail: detail("big", &"x".repeat(5000)), ..entry("big") });
        assert!(cache.get("big").is_none());
        assert!(cache.get("a").is_some());
    }

    #[test]
    fn a_kept_message_moves_to_its_new_key_and_conversations_take_the_new_read_state() {
        let mut cache = ReadingCache::default();
        cache.put("m|a|1", entry("a"));
        let message = |id: &str| ThreadMessage {
            item_id: ItemId::new(id, Some("1".into())),
            subject: "S".into(),
            from: None,
            to: vec![],
            received: None,
            body: "b".into(),
            is_html: true,
            preview: String::new(),
            item_class: "IPM.Note".into(),
            is_read: false,
        };
        cache.put("c|x", Entry { thread: Some(vec![message("t1"), message("t2")]), ..entry("t1") });

        cache.rekey("m|a|1", "m|a|2");
        cache.set_read(&["t1".to_owned()].into(), true);

        assert!(cache.get("m|a|1").is_none());
        assert!(cache.get("m|a|2").is_some());
        let kept = cache.get("c|x").unwrap().thread.unwrap();
        assert!(kept[0].is_read);
        assert!(!kept[1].is_read);
        assert_eq!(cache.len(), 2);
    }
}
