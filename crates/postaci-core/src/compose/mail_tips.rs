//! The recipient warnings a new message shows (C# `MailTipsText`, from Exchange's MailTips): problems first (unknown
//! address, no right to send, full mailbox, too large), then automatic replies, outside recipients, large lists,
//! moderation and the company's own tips. At most [`MAX_LINES`] lines, then "+N more".

use crate::format::mail_format::{day_month, file_size};
use crate::message_html::html_to_plain_text;
use crate::strings::{fmt, S};
use chrono::TimeZone;
use postaci_ews::model::{AutomaticReply, MailboxAddress, RecipientMailTips};

pub const MAX_LINES: usize = 5;

/// Lists at least this large get a warning (Exchange's default "large audience" size).
pub const LARGE_AUDIENCE: i32 = 25;

const MAX_REPLY_LENGTH: usize = 160;

pub fn lines<Tz: TimeZone>(tips: &[RecipientMailTips], recipients: &[MailboxAddress], message_bytes: i64, zone: &Tz) -> Vec<String> {
    let name = |address: &str| -> String {
        recipients
            .iter()
            .find(|r| r.address.eq_ignore_ascii_case(address) || r.address.to_lowercase() == address.to_lowercase())
            .and_then(|r| r.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| address.to_owned())
    };

    let mut lines: Vec<(u8, String)> = Vec::new();
    for tip in tips {
        let who = name(&tip.address);
        let who = who.as_str();
        if tip.invalid_recipient {
            lines.push((0, fmt(S::MailTips_Invalid, &[&who])));
        }
        if tip.delivery_restricted {
            lines.push((1, fmt(S::MailTips_Restricted, &[&who])));
        }
        if tip.mailbox_full {
            lines.push((2, fmt(S::MailTips_MailboxFull, &[&who])));
        }
        if let Some(max) = tip.max_message_size.filter(|&m| m > 0 && message_bytes > m) {
            lines.push((3, fmt(S::MailTips_TooLarge, &[&who, &file_size(max as u64)])));
        }
        if let Some(reply) = &tip.out_of_office {
            lines.push((4, auto_reply(who, reply, zone)));
        }
        if let Some(outside) = tip.external_member_count.filter(|&n| n > 0) {
            let line = if tip.total_member_count.is_some_and(|t| t > 1) {
                fmt(S::MailTips_ExternalInList, &[&who, &outside])
            } else {
                fmt(S::MailTips_ExternalOne, &[&who])
            };
            lines.push((5, line));
        }
        if let Some(total) = tip.total_member_count.filter(|&t| t >= LARGE_AUDIENCE) {
            lines.push((6, fmt(S::MailTips_LargeAudience, &[&who, &total])));
        }
        if tip.is_moderated {
            lines.push((7, fmt(S::MailTips_Moderated, &[&who])));
        }
        if let Some(custom) = &tip.custom_tip {
            lines.push((8, fmt(S::MailTips_Custom, &[&who, &html_to_plain_text(custom).trim()])));
        }
    }

    lines.sort_by_key(|l| l.0); // stable: same rank keeps the recipients' order
    let mut ordered: Vec<String> = lines.into_iter().map(|l| l.1).collect();
    if ordered.len() > MAX_LINES {
        let more = ordered.len() - MAX_LINES;
        ordered.truncate(MAX_LINES);
        ordered.push(fmt(S::MailTips_More, &[&more]));
    }
    ordered
}

fn auto_reply<Tz: TimeZone>(who: &str, reply: &AutomaticReply, zone: &Tz) -> String {
    let mut text = html_to_plain_text(&reply.message).split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > MAX_REPLY_LENGTH {
        text = format!("{}…", text.chars().take(MAX_REPLY_LENGTH).collect::<String>().trim_end());
    }
    match &reply.end {
        Some(end) => fmt(S::MailTips_AutoReplyUntil, &[&who, &day_month(end.with_timezone(zone).date_naive()), &text]),
        None => fmt(S::MailTips_AutoReply, &[&who, &text]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, TimeZone};
    use postaci_ews::model::AutomaticReply;

    fn tip(address: &str) -> RecipientMailTips {
        RecipientMailTips {
            address: address.into(),
            out_of_office: None,
            mailbox_full: false,
            custom_tip: None,
            total_member_count: None,
            external_member_count: None,
            max_message_size: None,
            delivery_restricted: false,
            is_moderated: false,
            invalid_recipient: false,
        }
    }

    fn names() -> Vec<MailboxAddress> {
        vec![
            MailboxAddress { name: Some("Elif Kaya".into()), address: "elif@sirket.com".into() },
            MailboxAddress { name: Some("Satış-Tüm".into()), address: "satis-tum@sirket.com".into() },
        ]
    }

    fn istanbul() -> FixedOffset {
        FixedOffset::east_opt(3 * 3600).unwrap()
    }

    #[test]
    fn says_what_matters_with_names() {
        let end = FixedOffset::east_opt(0).unwrap().with_ymd_and_hms(2026, 12, 5, 17, 0, 0).unwrap();
        let lines = lines(
            &[
                RecipientMailTips {
                    out_of_office: Some(AutomaticReply { message: "<p>Yıllık izindeyim.</p>".into(), start: None, end: Some(end) }),
                    ..tip("elif@sirket.com")
                },
                RecipientMailTips { total_member_count: Some(340), external_member_count: Some(3), ..tip("satis-tum@sirket.com") },
                RecipientMailTips { total_member_count: Some(1), external_member_count: Some(1), ..tip("ali@ornekfirma.example") },
            ],
            &names(),
            0,
            &istanbul(),
        );
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(lines[0].starts_with("Elif Kaya otomatik yanıt veriyor"), "{}", lines[0]);
        assert!(lines[0].contains("5 Aralık"), "{}", lines[0]);
        assert!(lines[0].contains("Yıllık izindeyim.") && !lines[0].contains("<p>"));
        assert!(lines.contains(&"Satış-Tüm 340 kişiye gidiyor.".to_string()));
        assert!(lines.contains(&"Satış-Tüm listesinde 3 kurum dışı kişi var.".to_string()));
        assert!(lines.contains(&"ali@ornekfirma.example kurum dışında.".to_string()));
    }

    #[test]
    fn small_lists_and_quiet_recipients_say_nothing() {
        let quiet = [
            RecipientMailTips { total_member_count: Some(24), external_member_count: Some(0), ..tip("ekip@sirket.com") },
            tip("can@sirket.com"),
        ];
        assert!(lines(&quiet, &names(), 0, &istanbul()).is_empty());
    }

    #[test]
    fn size_limit_only_when_exceeded() {
        let limited = [RecipientMailTips { max_message_size: Some(10_000_000), ..tip("elif@sirket.com") }];
        assert!(lines(&limited, &names(), 9_000_000, &istanbul()).is_empty());
        let over = lines(&limited, &names(), 11_000_000, &istanbul());
        assert_eq!(over.len(), 1);
        assert!(over[0].contains("çok büyük"), "{}", over[0]);
    }

    #[test]
    fn problems_come_first_and_the_list_is_capped() {
        let lines = lines(
            &[
                RecipientMailTips { invalid_recipient: true, ..tip("a@sirket.com") },
                RecipientMailTips { mailbox_full: true, ..tip("b@sirket.com") },
                RecipientMailTips { delivery_restricted: true, ..tip("c@sirket.com") },
                RecipientMailTips { is_moderated: true, ..tip("d@sirket.com") },
                RecipientMailTips { custom_tip: Some("Not".into()), ..tip("e@sirket.com") },
                RecipientMailTips { total_member_count: Some(1), external_member_count: Some(1), ..tip("f@sirket.com") },
                RecipientMailTips { total_member_count: Some(1), external_member_count: Some(1), ..tip("g@sirket.com") },
            ],
            &[],
            0,
            &istanbul(),
        );
        assert_eq!(lines.len(), 6);
        assert_eq!(lines[0], "a@sirket.com adresi bulunamadı.");
        assert_eq!(lines[5], "+2 uyarı daha");
    }

    #[test]
    fn long_automatic_replies_are_shortened() {
        let long = [RecipientMailTips {
            out_of_office: Some(AutomaticReply { message: "x".repeat(500), start: None, end: None }),
            ..tip("elif@sirket.com")
        }];
        let lines = lines(&long, &names(), 0, &istanbul());
        assert_eq!(lines.len(), 1);
        assert!(lines[0].chars().count() < 260, "{}", lines[0]);
        assert!(lines[0].contains('…'));
    }
}
