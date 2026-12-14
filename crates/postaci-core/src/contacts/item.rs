//! A contact as the list and the card show it, and the list's letter groups (C# `ContactItemViewModel`,
//! `ContactGroup`, `ContactsViewModel.Place`).

use super::text::{organization, phone_uri};
use crate::format::{accessible_join, culture};
use crate::strings::{text, S};
use postaci_ews::model::{ContactInfo, MailboxAddress};

/// One of the user's contacts or a directory entry.
#[derive(Debug, Clone, PartialEq)]
pub struct ContactItem {
    pub contact: ContactInfo,
}

fn known(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

impl ContactItem {
    pub fn new(contact: ContactInfo) -> ContactItem {
        ContactItem { contact }
    }

    /// The name; else the address; else "(adsız)".
    pub fn display_name(&self) -> String {
        let name = self.contact.display_name.trim();
        if !name.is_empty() {
            return self.contact.display_name.clone();
        }
        self.email().map_or_else(|| text(S::Contacts_Unnamed).to_owned(), str::to_owned)
    }

    /// The heading the contact goes under: its name's first letter in capitals; "#" for a digit or sign.
    pub fn letter(&self) -> String {
        match self.display_name().trim_start().chars().next() {
            Some(c) if c.is_alphabetic() => culture().upper(c),
            _ => "#".to_owned(),
        }
    }

    /// Who the person is: title and company (in the directory, where everyone has the same company, title and
    /// department), else the address. A distribution list says so.
    pub fn second_line(&self) -> String {
        let c = &self.contact;
        if c.is_distribution_list {
            return text(S::Contacts_DistributionList).to_owned();
        }
        let place = if self.is_directory_entry() && known(&c.department).is_some() { known(&c.department) } else { known(&c.company) };
        let who = organization(known(&c.job_title), place);
        if who.is_empty() { self.email().unwrap_or_default().to_owned() } else { who }
    }

    /// "Department · Company", for the card.
    pub fn organization(&self) -> String {
        organization(known(&self.contact.department), known(&self.contact.company))
    }

    pub fn job_title(&self) -> &str {
        known(&self.contact.job_title).unwrap_or_default()
    }

    pub fn email(&self) -> Option<&str> {
        known(&self.contact.email)
    }

    pub fn has_email(&self) -> bool {
        self.email().is_some()
    }

    pub fn is_group(&self) -> bool {
        self.contact.is_distribution_list
    }

    pub fn is_directory_entry(&self) -> bool {
        self.contact.is_directory_entry()
    }

    /// What picks the initials color: the address, else the name.
    pub fn avatar_key(&self) -> String {
        self.email().map_or_else(|| self.display_name(), str::to_owned)
    }

    /// The address whose directory photo the contact shows.
    pub fn photo_address(&self) -> Option<String> {
        if self.is_group() { None } else { self.email().map(str::to_owned) }
    }

    /// The person to write to, meet or send files to; none without an address.
    pub fn mailbox(&self) -> Option<MailboxAddress> {
        self.email().map(|a| MailboxAddress { name: Some(self.display_name()), address: a.to_owned() })
    }

    pub fn accessible_name(&self) -> String {
        accessible_join(&[&self.display_name(), &self.second_line()])
    }

    pub fn business_phone(&self) -> &str {
        known(&self.contact.business_phone).unwrap_or_default()
    }

    pub fn mobile_phone(&self) -> &str {
        known(&self.contact.mobile_phone).unwrap_or_default()
    }

    pub fn business_phone_uri(&self) -> Option<String> {
        phone_uri(self.business_phone())
    }

    pub fn mobile_phone_uri(&self) -> Option<String> {
        phone_uri(self.mobile_phone())
    }

    /// The address or a phone: the card's contact lines show.
    pub fn has_contact_details(&self) -> bool {
        self.has_email() || !self.business_phone().is_empty() || !self.mobile_phone().is_empty()
    }
}

/// Contacts under one heading: a first letter ("#" for names that start otherwise), or none.
#[derive(Debug, Clone, PartialEq)]
pub struct ContactGroup {
    pub key: String,
    /// Places in the list, in its order.
    pub items: Vec<usize>,
}

impl ContactGroup {
    pub fn has_key(&self) -> bool {
        !self.key.is_empty()
    }
}

/// The list as shown: your contacts under their first letters, in the culture's order (as in Windows' People);
/// search results and the directory in one group without a heading.
pub fn groups(items: &[ContactItem], by_letter: bool) -> Vec<ContactGroup> {
    let mut groups: Vec<ContactGroup> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let key = if by_letter { item.letter() } else { String::new() };
        match groups.iter_mut().find(|g| g.key == key) {
            Some(group) => group.items.push(i),
            None => groups.push(ContactGroup { key, items: vec![i] }),
        }
    }
    let culture = culture();
    groups.sort_by(|a, b| culture.compare_text(&a.key, &b.key));
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_ews::model::ContactInfo;

    fn contact(name: &str) -> ContactItem {
        ContactItem { contact: ContactInfo { display_name: name.to_owned(), ..ContactInfo::default() } }
    }

    fn names(items: &[ContactItem], group: &ContactGroup) -> Vec<String> {
        group.items.iter().map(|&i| items[i].display_name()).collect()
    }

    #[test]
    fn your_contacts_go_under_their_first_letters() {
        let mut items: Vec<ContactItem> =
            ["Ayşe Kaya", "Can Demir", "cem Ak", "Elif Şahin", "3M Destek"].into_iter().map(contact).collect();
        let found = groups(&items, true);
        assert_eq!(found.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(), ["#", "A", "C", "E"]);
        let c = found.iter().find(|g| g.key == "C").unwrap();
        assert_eq!(names(&items, c), ["Can Demir", "cem Ak"]); // in the list's order
        assert!(found.iter().all(ContactGroup::has_key));
        items.remove(0);
        assert!(!groups(&items, true).iter().any(|g| g.key == "A")); // an emptied letter goes
        assert!(groups(&[], true).is_empty());
    }

    #[test]
    fn search_results_have_one_group_without_a_letter() {
        let items: Vec<ContactItem> = ["Can Demir", "Ayşe Kaya"].into_iter().map(contact).collect();
        let found = groups(&items, false);
        assert_eq!(found.len(), 1);
        assert!(!found[0].has_key());
        assert_eq!(names(&items, &found[0]), ["Can Demir", "Ayşe Kaya"]);
        assert!(groups(&[], false).is_empty());
    }

    #[test]
    fn turkish_letters_head_their_own_groups_in_alphabet_order() {
        let items: Vec<ContactItem> =
            ["Deniz", "Çağrı", "Can", "ilker", "Irmak", "Jale", "Şule", "Selin", "Tuna"].into_iter().map(contact).collect();
        let found = groups(&items, true);
        assert_eq!(found.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(), ["C", "Ç", "D", "I", "İ", "J", "S", "Ş", "T"]);
    }

    #[test]
    fn the_second_line_says_who_the_person_is() {
        let mine = ContactItem {
            contact: ContactInfo {
                item_id: Some(postaci_ews::model::ItemId { id: "c1".into(), change_key: None }),
                display_name: "Ayşe Kaya".into(),
                job_title: Some("Muhasebe Uzmanı".into()),
                company: Some("Kuzey".into()),
                department: Some("Finans".into()),
                ..ContactInfo::default()
            },
        };
        assert_eq!(mine.second_line(), "Muhasebe Uzmanı · Kuzey");
        let mut directory = mine.clone();
        directory.contact.item_id = None;
        assert!(directory.is_directory_entry());
        assert_eq!(directory.second_line(), "Muhasebe Uzmanı · Finans");
        let bare = ContactItem {
            contact: ContactInfo { display_name: "Can".into(), email: Some("can@x.com".into()), ..ContactInfo::default() },
        };
        assert_eq!(bare.second_line(), "can@x.com");
        let list = ContactItem { contact: ContactInfo { is_distribution_list: true, ..bare.contact.clone() } };
        assert_eq!(list.second_line(), "Dağıtım listesi");
        assert_eq!(list.photo_address(), None);
        assert_eq!(bare.photo_address().as_deref(), Some("can@x.com"));
    }

    #[test]
    fn a_contact_without_a_name_shows_its_address_or_unnamed() {
        let addressed =
            ContactItem { contact: ContactInfo { display_name: " ".into(), email: Some("a@x.com".into()), ..ContactInfo::default() } };
        assert_eq!(addressed.display_name(), "a@x.com");
        assert_eq!(addressed.avatar_key(), "a@x.com");
        assert_eq!(contact("").display_name(), "(adsız)");
        assert_eq!(contact("Can").avatar_key(), "Can");
    }
}
