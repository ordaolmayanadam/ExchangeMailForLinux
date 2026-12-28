//! The contact editor (C# `ContactDialog`): its fields, the initials preview, and what Kaydet checks.

use super::text::preview;
use super::view_model::split_name;
use crate::format::recipients::parse;
use crate::strings::{text, S};
use postaci_ews::model::{ContactInfo, MailboxAddress, NewContact};

/// The fields of the new or edit contact dialog.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContactForm {
    pub editing: bool,
    pub given_name: String,
    pub surname: String,
    pub email: String,
    pub company: String,
    pub job_title: String,
    pub department: String,
    pub business_phone: String,
    pub mobile_phone: String,
    /// What Kaydet refused, shown at the bottom.
    pub error: Option<String>,
}

fn blank(value: &str) -> bool {
    value.trim().is_empty()
}

impl ContactForm {
    /// "Yeni kişi": empty.
    pub fn new() -> ContactForm {
        ContactForm::default()
    }

    /// "Kişiyi düzenle": one of your contacts. Contacts created elsewhere may only have a display name; it is split at
    /// its first space.
    pub fn edit(existing: &ContactInfo) -> ContactForm {
        let value = |v: &Option<String>| v.clone().unwrap_or_default();
        let (mut given, mut surname) = (value(&existing.given_name), value(&existing.surname));
        if blank(&given) && blank(&surname) {
            (given, surname) = split_name(&existing.display_name);
        }
        ContactForm {
            editing: true,
            given_name: given,
            surname,
            email: value(&existing.email),
            company: value(&existing.company),
            job_title: value(&existing.job_title),
            department: value(&existing.department),
            business_phone: value(&existing.business_phone),
            mobile_phone: value(&existing.mobile_phone),
            error: None,
        }
    }

    /// "Kişilerime ekle" on a person card: a new contact with the person's name and address.
    pub fn for_person(person: &MailboxAddress) -> ContactForm {
        let name = person.name.as_deref().filter(|n| !n.contains('@')).unwrap_or_default();
        let (given_name, surname) = split_name(name);
        ContactForm { given_name, surname, email: person.address.trim().to_owned(), ..ContactForm::default() }
    }

    pub fn title(&self) -> &'static str {
        text(if self.editing { S::Contacts_Edit } else { S::Contacts_New })
    }

    /// The initials preview: the name they come from and what picks their color.
    pub fn preview(&self) -> (String, String) {
        preview(&self.given_name, &self.surname, &self.email)
    }

    /// Kaydet waits for a first or last name, the one thing a contact needs.
    pub fn can_save(&self) -> bool {
        !blank(&self.given_name) || !blank(&self.surname)
    }

    /// A name or address was typed: once there is a name, the warning asking for one goes.
    pub fn name_typed(&mut self) {
        if self.can_save() && self.error.as_deref() == Some(text(S::Contacts_NameRequired)) {
            self.error = None;
        }
    }

    /// Kaydet: the contact to save, or none with the reason in [`error`](Self::error).
    pub fn build(&mut self) -> Option<NewContact> {
        let error = if !self.can_save() {
            Some(S::Contacts_NameRequired)
        } else if !blank(&self.email) && parse(&self.email).0.len() != 1 {
            Some(S::Common_InvalidEmail)
        } else {
            None
        };
        self.error = error.map(|e| text(e).to_owned());
        if self.error.is_some() {
            return None;
        }
        Some(NewContact {
            given_name: self.given_name.clone(),
            surname: self.surname.clone(),
            email: self.email.clone(),
            company: self.company.clone(),
            job_title: self.job_title.clone(),
            department: self.department.clone(),
            business_phone: self.business_phone.clone(),
            mobile_phone: self.mobile_phone.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_ews::model::{ContactInfo, ItemId};

    fn existing(display: &str, given: Option<&str>, surname: Option<&str>) -> ContactInfo {
        ContactInfo {
            item_id: Some(ItemId { id: "C1".into(), change_key: None }),
            display_name: display.into(),
            given_name: given.map(str::to_owned),
            surname: surname.map(str::to_owned),
            email: Some("ayse@sirket.com".into()),
            company: Some("Kuzey".into()),
            mobile_phone: Some("0555".into()),
            ..ContactInfo::default()
        }
    }

    #[test]
    fn a_contact_with_only_a_display_name_is_split_at_the_first_space() {
        let mut form = ContactForm::edit(&existing("Ayşe Nur Kaya", None, Some(" ")));
        assert_eq!((form.given_name.as_str(), form.surname.as_str()), ("Ayşe", "Nur Kaya"));
        assert_eq!((form.email.as_str(), form.company.as_str(), form.mobile_phone.as_str()), ("ayse@sirket.com", "Kuzey", "0555"));
        let saved = form.build().unwrap();
        assert_eq!((saved.given_name.as_str(), saved.surname.as_str()), ("Ayşe", "Nur Kaya"));
        // A contact with its own first and last name keeps them.
        let form = ContactForm::edit(&existing("Kaya, Ayşe", Some("Ayşe"), Some("Kaya")));
        assert_eq!((form.given_name.as_str(), form.surname.as_str()), ("Ayşe", "Kaya"));
    }

    #[test]
    fn save_waits_for_a_first_or_last_name() {
        let mut form = ContactForm::new();
        assert!(!form.can_save());
        form.email = "ayse@sirket.com".into();
        assert!(!form.can_save());
        assert_eq!(form.build(), None);
        assert_eq!(form.error.as_deref(), Some("Ad veya soyad girin."));
        form.surname = "Kaya".into();
        form.name_typed();
        assert!(form.can_save());
        assert_eq!(form.error, None); // the warning goes once there is a name
        assert_eq!(form.preview(), ("Kaya".to_owned(), "ayse@sirket.com".to_owned()));
    }

    #[test]
    fn a_mistyped_address_is_refused() {
        for address in ["ayse at sirket", "ayse@sirket.com; can@sirket.com"] {
            let mut form = ContactForm::new();
            form.given_name = "Ayşe".into();
            form.email = address.into();
            assert_eq!(form.build(), None, "{address}");
            assert_eq!(form.error.as_deref(), Some(text(S::Common_InvalidEmail)));
        }
    }

    #[test]
    fn an_empty_address_is_allowed() {
        let mut form = ContactForm::new();
        form.given_name = "Ayşe".into();
        form.business_phone = "0312 000 00 00".into();
        let saved = form.build().unwrap();
        assert_eq!(saved.email, "");
        assert_eq!(saved.business_phone, "0312 000 00 00");
        assert_eq!(form.error, None);
    }

    #[test]
    fn the_title_says_new_or_edit() {
        assert_eq!(ContactForm::new().title(), text(S::Contacts_New));
        assert_eq!(ContactForm::edit(&existing("Ayşe", None, None)).title(), text(S::Contacts_Edit));
    }

    #[test]
    fn someone_on_a_card_fills_in_a_new_contact() {
        let person = |name: Option<&str>| MailboxAddress { name: name.map(str::to_owned), address: "ece.tan@baska.example".into() };
        let form = ContactForm::for_person(&person(Some("Ece Nur Tan")));
        assert_eq!((form.given_name.as_str(), form.surname.as_str(), form.email.as_str()), ("Ece", "Nur Tan", "ece.tan@baska.example"));
        assert!(!form.editing && form.can_save());
        // An address is no name: it waits for one.
        for unnamed in [person(None), person(Some("ece.tan@baska.example"))] {
            let form = ContactForm::for_person(&unnamed);
            assert!(form.given_name.is_empty() && form.surname.is_empty() && !form.can_save());
        }
    }
}
