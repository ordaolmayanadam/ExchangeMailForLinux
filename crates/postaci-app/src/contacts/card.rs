//! The person card (C# `PersonCard`): directory details, today's free/busy, the automatic reply, the person's latest
//! messages, the manager chain above the person (top first, each level further in), direct reports, and a distribution
//! list's members; for someone outside the company what your contacts have. It floats
//! under the name it opened from ([`CardLayer`]); embedded in the Contacts page it leaves out what the page shows
//! itself (photo, name, addresses, buttons).

use crate::bind::use_model;
use crate::calendar::grid::status_class;
use crate::calendar::list::attendance_class;
use crate::icons::Icon;
use crate::mail::row::{photo_url, Avatar};
use crate::pages::Shared;
use dioxus::prelude::*;
use postaci_core::calendar::format::StatusKind;
use postaci_core::clock::Zone;
use postaci_core::contacts::card::{CardOptions, PersonCardState, PersonCardViewModel, RECENT_MAIL};
use postaci_core::contacts::day_strip::{DayStrip, FIRST_HOUR, LAST_HOUR};
use postaci_core::contacts::text::phone_uri;
use postaci_core::format::avatar::{color_index, initials};
use postaci_core::format::compare_text;
use postaci_core::format::mail_format::list_date;
use postaci_core::mail::main::MainViewModel;
use postaci_core::session::{DirectoryPhotos, MailSession};
use postaci_core::strings::{fmt, text, S};
use postaci_ews::model::{DirectoryPerson, MailSummary, MailboxAddress};
use std::sync::Arc;
use std::time::Duration;

/// How far each level of the chain steps in.
const INDENT_STEP: usize = 14;
/// A name's hover area reaches this far past its picture.
const LINK_PADDING: i64 = 4;
/// How long the copy button shows its check mark.
const COPIED_FOR: Duration = Duration::from_secs(2);

/// What the card's buttons do; without them the card shows none (the compose window, the event dialog).
#[derive(Clone, Copy, PartialEq)]
pub struct CardActions {
    pub mail: EventHandler<MailboxAddress>,
    pub send_file: EventHandler<MailboxAddress>,
    pub schedule: EventHandler<MailboxAddress>,
    /// "Kişilerime ekle" for someone in neither the directory nor your contacts.
    pub add_contact: EventHandler<MailboxAddress>,
    /// One of the person's messages (by its id), or without one all of them.
    pub open_mail: EventHandler<(MailboxAddress, Option<String>)>,
}

#[component]
pub fn PersonCard(
    card: Shared<PersonCardViewModel>,
    photos: Option<Shared<DirectoryPhotos>>,
    actions: Option<CardActions>,
    /// Part of the Contacts page: no header, contact lines or buttons; the messages open all the same.
    #[props(default)]
    embedded: bool,
    /// A name in the chain, the reports or the members.
    on_open: EventHandler<MailboxAddress>,
) -> Element {
    let s = use_model(card.state());
    let person = s.person.as_ref();
    let failed = s.error_message.is_some();
    let listed = !s.is_loading && !failed && person.is_some();
    let address_known = person.and_then(|p| p.email.clone()).or_else(|| s.address.as_ref().map(|a| a.address.clone()));
    // Today's place is held with a faint bar while it loads, so nothing below moves when it comes.
    let expects_status = (s.is_loading || s.is_loading_today) && !failed && address_known.is_some_and(|a| a.contains('@'));
    let is_list = listed && person.is_some_and(|p| p.is_distribution_list);
    let is_person = listed && !is_list;
    let chain_loading = is_person && s.is_loading_managers;
    let shows_chain = is_person && (chain_loading || !s.managers.is_empty());
    let mut reports: Vec<MailboxAddress> =
        if is_person && !chain_loading { person.map(|p| p.direct_reports.clone()).unwrap_or_default() } else { Vec::new() };
    reports.sort_by(|a, b| compare_text(a.display(), b.display()));
    let reply = (listed && s.automatic_reply.is_some()).then(|| (s.automatic_reply_title(), s.automatic_reply_text()));
    let now = card.session().clock.now();
    // The strip holds its place too, unless the day is over.
    let strip = if expects_status { DayStrip::of(&[], now.fixed_offset()).map(|s| DayStrip { now: None, ..s }) } else { s.today_strip.clone().filter(|_| listed) };
    let open_mail = actions
        .filter(|_| !s.is_loading && !failed && !is_list && (s.is_loading_recent_mail || !s.recent_mail.is_empty()))
        .and_then(|a| s.address.clone().map(|person| (a.open_mail, person)));
    let today = s.today.as_ref().filter(|_| listed).map(|(kind, status)| (format!("att-dot {}", attendance_class(*kind)), status.clone()));

    rsx! {
        div { class: if embedded { "person-card embedded" } else { "person-card" },
            if !embedded {
                CardHeader { state: s.clone(), photos }
            }
            if expects_status {
                div { class: "pc-part", Placeholder { width: 150, height: 18, indent: 28 } }
            } else if let Some((dot, status)) = today {
                div { class: "pc-line",
                    span { class: "pc-icon", Icon { name: "calendar-days", size: 16 } }
                    span { class: "att-pill", "aria-label": "{status}",
                        span { class: "{dot}" }
                        "{status}"
                    }
                }
            }
            if let Some(strip) = strip {
                Strip { strip, zone: now.timezone() }
            }
            if !embedded {
                CardDetails { state: s.clone(), actions }
            }
            if let Some((title, message)) = reply {
                div { class: "info-bar pc-reply", role: "note",
                    Icon { name: "info", size: 16 }
                    div { b { "{title}" } p { "{message}" } }
                }
            }
            if let Some((open, person)) = open_mail {
                div { class: "pc-part pc-mail",
                    h3 { class: "pc-section", {text(S::Person_RecentMail)} }
                    div { class: "pc-names",
                        if s.is_loading_recent_mail {
                            for i in 0..RECENT_MAIL {
                                div { key: "{i}", class: "pc-mail-wait", Placeholder { width: 280 - i * 50, height: 12, indent: 0 } }
                            }
                        } else {
                            for mail in s.recent_mail.iter() {
                                MailRow { key: "{mail.item_id.id}", mail: mail.clone(), date: list_date(&mail.received, &now, false),
                                    on_open: { let person = person.clone(); move |id: String| open.call((person.clone(), Some(id))) } }
                            }
                        }
                    }
                    if !s.is_loading_recent_mail {
                        button { class: "link small", onclick: move |_| open.call((person.clone(), None)), {text(S::Person_ShowAllMail)} }
                    }
                }
            }
            if shows_chain {
                div { class: "pc-part",
                    h3 { class: "pc-section", {text(S::Person_Organization)} }
                    div { class: "pc-chain",
                        if chain_loading {
                            Placeholder { width: 200, height: 16, indent: 0 }
                            Placeholder { width: 150, height: 16, indent: INDENT_STEP }
                        } else {
                            for (level, manager) in s.managers.iter().enumerate() {
                                NameLink { key: "{level}", text: chain_text(manager), target: mailbox_of(manager), indent: level * INDENT_STEP,
                                    group: false, on_open }
                            }
                            if let Some(p) = person {
                                SelfRow { person: p.clone(), indent: s.managers.len() * INDENT_STEP }
                            }
                        }
                    }
                }
            }
            if !reports.is_empty() {
                div { class: "pc-part",
                    h3 { class: "pc-section", {fmt(S::Person_DirectReports, &[&reports.len()])} }
                    div { class: "pc-names",
                        for (i, report) in reports.iter().enumerate() {
                            NameLink { key: "{i}", text: report.display().to_owned(), target: report.clone(), indent: 0, group: false, on_open }
                        }
                    }
                }
            }
            if is_list {
                div { class: "pc-part",
                    if s.is_loading_members {
                        for i in 0..3 {
                            Placeholder { key: "{i}", width: 180 - i * 30, height: 16, indent: 0 }
                        }
                    } else if let Some(list) = &s.members {
                        h3 { class: "pc-section", {fmt(S::Person_Members, &[&list.total_count])} }
                        div { class: "pc-names",
                            for (i, member) in s.shown_members().into_iter().enumerate() {
                                NameLink { key: "{i}", text: member.address.display().to_owned(), target: member.address.clone(), indent: 0,
                                    group: member.is_group, on_open }
                            }
                        }
                        if let Some(more) = s.more_members() {
                            p { class: "pc-secondary", "{more}" }
                        }
                    }
                }
            }
        }
    }
}

/// Today from 8 to 18: the busy times in the calendar's colors, and a line where now is.
#[component]
fn Strip(strip: DayStrip, zone: Zone) -> Element {
    let label = strip.describe(zone);
    let hours = [FIRST_HOUR, (FIRST_HOUR + LAST_HOUR) / 2, LAST_HOUR];
    rsx! {
        div { class: "pc-strip", role: "img", "aria-label": (!label.is_empty()).then_some(label), "aria-hidden": strip.blocks.is_empty().then_some("true"),
            div { class: "pc-strip-track",
                span { class: "pc-strip-noon" }
                for (i, b) in strip.blocks.iter().enumerate() {
                    span { key: "{i}", class: "blk {status_class(StatusKind::of(b.interval.status, false))}", title: b.describe(zone),
                        style: "left:{percent(b.from)}%;width:{percent(b.to - b.from)}%" }
                }
                if let Some(now) = strip.now {
                    span { class: "pc-strip-now", style: "left:{percent(now)}%" }
                }
            }
            div { class: "pc-strip-hours", "aria-hidden": "true",
                for h in hours { span { key: "{h}", "{h:02}" } }
            }
        }
    }
}

/// A part of the strip in percent, to a hundredth.
fn percent(part: f64) -> f64 {
    (part * 10_000.0).round() / 100.0
}

/// One of the person's messages: the subject, then when it came.
#[component]
fn MailRow(mail: MailSummary, date: String, on_open: EventHandler<String>) -> Element {
    let subject = if mail.subject.trim().is_empty() { text(S::Common_NoSubject).to_owned() } else { mail.subject.clone() };
    let id = mail.item_id.id.clone();
    rsx! {
        button { class: "pc-mail-row", title: "{subject}", onclick: move |_| on_open.call(id.clone()),
            span { class: "pc-link-name", "{subject}" }
            span { class: "pc-secondary", "{date}" }
        }
    }
}

/// "Elif Yıldız · Operasyon Müdürü": a manager's line in the chain.
fn chain_text(p: &DirectoryPerson) -> String {
    match &p.job_title {
        Some(title) => format!("{} · {title}", p.display_name),
        None => p.display_name.clone(),
    }
}

fn mailbox_of(p: &DirectoryPerson) -> MailboxAddress {
    MailboxAddress { name: Some(p.display_name.clone()), address: p.email.clone().unwrap_or_default() }
}

/// The photo (56 px), the name, the title, and department and company on one line.
#[component]
fn CardHeader(state: std::rc::Rc<PersonCardState>, photos: Option<Shared<DirectoryPhotos>>) -> Element {
    let person = state.person.as_ref();
    let address = state.address.as_ref();
    let name = person.map(|p| p.display_name.clone()).or_else(|| address.map(|a| a.display().to_owned())).unwrap_or_default();
    let email = person.and_then(|p| p.email.clone()).or_else(|| address.map(|a| a.address.clone())).filter(|e| !e.is_empty());
    let key = email.clone().unwrap_or_else(|| name.clone());
    let (title, organization) = (state.title(), state.organization());
    rsx! {
        div { class: "pc-head",
            if let Some(photo) = person.and_then(|p| p.photo.as_ref()) {
                span { class: "av", style: "width:56px;height:56px", "aria-hidden": "true", img { src: "{photo_url(photo)}", alt: "" } }
            } else {
                Avatar { name: name.clone(), color_key: key, address: email, photos, size: 56 }
            }
            div { class: "pc-names-head",
                b { class: "pc-name", "{name}" }
                if !title.is_empty() { span { class: "pc-title", "{title}" } }
                if !organization.is_empty() { span { class: "pc-secondary", "{organization}" } }
            }
        }
    }
}

/// The address (with its copy button beside it), office and phones (links that call), then the buttons; while
/// loading their faint bars, and outside the directory a line saying whether your contacts have the person.
#[component]
fn CardDetails(state: std::rc::Rc<PersonCardState>, actions: Option<CardActions>) -> Element {
    if state.is_loading {
        return rsx! {
            div { class: "pc-part",
                Placeholder { width: 220, height: 14, indent: 28 }
                Placeholder { width: 160, height: 14, indent: 28 }
                Placeholder { width: 260, height: 30, indent: 0 }
            }
        };
    }
    if let Some(error) = &state.error_message {
        return rsx! { p { class: "pc-error", "{error}" } };
    }
    let person = state.person.as_ref();
    let address = state.address.as_ref();
    let email = person.and_then(|p| p.email.clone()).or_else(|| address.map(|a| a.address.clone())).unwrap_or_default();
    let can_write = email.contains('@');
    let email_label = format!("{}, {email}", text(S::Common_Email));
    let target = MailboxAddress {
        name: person.map(|p| p.display_name.clone()).or_else(|| address.and_then(|a| a.name.clone())),
        address: email.clone(),
    };
    let office = person.and_then(|p| p.office.clone()).filter(|o| !o.trim().is_empty());
    let contact = state.contact.as_ref().filter(|_| person.is_none());
    let business = person.and_then(|p| p.business_phone.clone()).or_else(|| contact.and_then(|c| c.business_phone.clone())).filter(|n| !n.trim().is_empty());
    let mobile = person.and_then(|p| p.mobile_phone.clone()).or_else(|| contact.and_then(|c| c.mobile_phone.clone())).filter(|n| !n.trim().is_empty());
    let buttons = actions.filter(|_| can_write);
    rsx! {
        div { class: "pc-part",
            div { class: "pc-lines",
                if can_write {
                    div { class: "pc-line",
                        span { class: "pc-icon", Icon { name: "mail", size: 16 } }
                        span { class: "pc-value", "aria-label": "{email_label}", "{email}" }
                        CopyButton { value: email.clone() }
                    }
                } else if !email.trim().is_empty() {
                    div { class: "pc-line", span { class: "pc-icon", Icon { name: "mail", size: 16 } } span { class: "pc-value", "{email}" } }
                }
                if let Some(office) = office {
                    div { class: "pc-line", span { class: "pc-icon", Icon { name: "building", size: 16 } } span { class: "pc-value", "{office}" } }
                }
                if let Some(number) = business {
                    PhoneLine { icon: "phone", number, label: text(S::Contacts_BusinessPhone) }
                }
                if let Some(number) = mobile {
                    PhoneLine { icon: "smartphone", number, label: text(S::Contacts_MobilePhone) }
                }
            }
            if let Some(actions) = buttons {
                div { class: "pc-actions",
                    button { class: "btn accent", "aria-label": text(S::Contacts_SendEmail),
                        onclick: { let t = target.clone(); move |_| actions.mail.call(t.clone()) },
                        Icon { name: "mail", size: 14 } span { {text(S::Contacts_SendEmail)} } }
                    button { class: "btn", "aria-label": text(S::Person_SendFile),
                        onclick: { let t = target.clone(); move |_| actions.send_file.call(t.clone()) },
                        Icon { name: "paperclip", size: 14 } span { {text(S::Person_SendFile)} } }
                    button { class: "btn", "aria-label": text(S::Person_ScheduleMeeting),
                        onclick: { let t = target.clone(); move |_| actions.schedule.call(t.clone()) },
                        Icon { name: "calendar-days", size: 14 } span { {text(S::Person_ScheduleMeeting)} } }
                }
            }
            if contact.is_some() {
                p { class: "pc-secondary", {text(S::Person_InContacts)} }
            } else if person.is_none() {
                div { class: "pc-outside",
                    span { class: "pc-secondary", {text(S::Person_NotInDirectory)} }
                    if let Some(actions) = buttons {
                        button { class: "link small", onclick: move |_| actions.add_contact.call(target.clone()),
                            Icon { name: "user-plus", size: 14 } span { {text(S::Contacts_AddToMine)} } }
                    }
                }
            }
        }
    }
}

/// A phone number as a link that calls it, as on the Contacts page.
#[component]
pub fn PhoneLine(icon: &'static str, number: String, label: &'static str) -> Element {
    rsx! {
        div { class: "pc-line",
            span { class: "pc-icon", Icon { name: icon, size: 16 } }
            if let Some(uri) = phone_uri(&number) {
                a { class: "pc-value pc-phone", href: "{uri}", "aria-label": "{label}, {number}", "{number}" }
            } else {
                span { class: "pc-value", "{number}" }
            }
        }
    }
}

/// The person themself at the foot of the chain: picture, name in bold and title.
#[component]
fn SelfRow(person: DirectoryPerson, indent: usize) -> Element {
    rsx! {
        div { class: "pc-self", style: "margin-left:{indent}px",
            SmallPicture { name: person.display_name.clone(), key_text: person.email.clone().unwrap_or_else(|| person.display_name.clone()), group: false }
            div { class: "pc-self-text",
                b { "{person.display_name}" }
                if let Some(title) = &person.job_title { span { class: "pc-secondary", "{title}" } }
            }
        }
    }
}

/// A name that opens that person's card, after their initials in their color (or the group picture).
#[component]
fn NameLink(text: String, target: MailboxAddress, indent: usize, group: bool, on_open: EventHandler<MailboxAddress>) -> Element {
    let margin = indent as i64 - LINK_PADDING;
    let key = if target.address.trim().is_empty() { text.clone() } else { target.address.clone() };
    rsx! {
        button { class: "pc-link", style: "margin-left:{margin}px", title: "{text}",
            onclick: { let t = target.clone(); move |_| on_open.call(t.clone()) },
            SmallPicture { name: target.display().to_owned(), key_text: key, group }
            span { class: "pc-link-name", "{text}" }
        }
    }
}

/// 20 px initials (or the group picture) beside a name; the name is what screen readers hear.
#[component]
fn SmallPicture(name: String, key_text: String, group: bool) -> Element {
    let n = color_index(&key_text.to_lowercase());
    rsx! {
        span { class: "av pc-av", "aria-hidden": "true", style: "background:var(--avatar-fill-{n});color:var(--avatar-text-{n})",
            if group { Icon { name: "users", size: 12 } } else { {initials(&name)} }
        }
    }
}

/// A faint rounded bar standing for a line still loading.
#[component]
fn Placeholder(width: usize, height: usize, indent: usize) -> Element {
    rsx! { span { class: "ph-bar pc-ph", style: "width:{width}px;height:{height}px;margin-left:{indent}px" } }
}

/// Copies the address; for two seconds the icon is a check mark and the tooltip says it was copied.
#[component]
pub fn CopyButton(value: String) -> Element {
    let mut clicks = use_signal(|| 0u32);
    let mut copied = use_signal(|| false);
    let label = if copied() { text(S::Person_AddressCopied) } else { text(S::Person_CopyAddress) };
    let icon = if copied() { "check" } else { "copy" };
    rsx! {
        button { class: "btn ghost icon pc-copy", title: label, "aria-label": label,
            onclick: move |_| {
                copy_to_clipboard(value.clone());
                let n = clicks() + 1;
                clicks.set(n);
                copied.set(true);
                spawn(async move {
                    tokio::time::sleep(COPIED_FOR).await;
                    if clicks() == n {
                        copied.set(false);
                    }
                });
            },
            Icon { name: icon, size: 16 }
        }
    }
}

/// The page's clipboard; WebKitGTK may refuse it outside a secure context, then a hidden text box is copied.
const COPY_JS: &str = "const value = await dioxus.recv();
try { await navigator.clipboard.writeText(value); }
catch (_) {
  const back = document.activeElement;
  const area = document.createElement('textarea');
  area.value = value; area.setAttribute('readonly', ''); area.style.position = 'fixed'; area.style.opacity = '0';
  document.body.appendChild(area); area.select(); document.execCommand('copy'); area.remove();
  if (back) back.focus();
}";

pub fn copy_to_clipboard(value: String) {
    let eval = document::eval(COPY_JS);
    let _ = eval.send(value);
}

/// A card to show: whose, under which element, and whether with its buttons.
#[derive(Debug, Clone, PartialEq)]
pub struct CardRequest {
    pub address: MailboxAddress,
    pub anchor_id: String,
    pub actions: bool,
}

/// Where names open their card: one floating card per window (the shell's, the compose window's).
#[derive(Clone, Copy)]
pub struct CardHost(pub Signal<Option<CardRequest>>);

impl CardHost {
    pub fn open(&self, address: MailboxAddress, anchor_id: impl Into<String>, actions: bool) {
        let mut request = self.0;
        request.set(Some(CardRequest { address, anchor_id: anchor_id.into(), actions }));
    }

    /// Closes the card; the focus goes back to the name it opened from.
    pub fn close(&self) {
        let mut request = self.0;
        let anchor = request.peek().as_ref().map(|r| r.anchor_id.clone());
        request.set(None);
        if let Some(id) = anchor {
            document::eval(&format!("document.getElementById({id:?})?.focus();"));
        }
    }
}

pub fn use_card_host() -> Option<CardHost> {
    try_use_context::<CardHost>()
}

/// How long a card waits, hidden, for its parts before it shows all the same.
const CARD_WAIT_MS: u32 = 700;

/// Puts the card under its name, left-aligned, kept inside the window (above the name when there is no room
/// below), and again whenever its size changes as its parts come in. It shows once its parts are in (`data-ready`)
/// or after [`CARD_WAIT_MS`]; the side of the name it takes is chosen once, so a card that grows does not jump.
fn place_js(anchor_id: &str) -> String {
    format!(
        "const anchor = document.getElementById({anchor_id:?});
const card = document.getElementById('person-card');
if (card) {{
  const until = Date.now() + {CARD_WAIT_MS};
  card.__side = null;
  const place = () => {{
    if (!card.isConnected) return;
    if (card.style.visibility !== 'visible' && card.dataset.ready !== '1' && Date.now() < until) return;
    const r = anchor && anchor.isConnected ? anchor.getBoundingClientRect() : {{ left: 8, top: 8, bottom: 8 }};
    const w = card.offsetWidth, h = card.offsetHeight, gap = 4, edge = 8;
    const left = Math.max(edge, Math.min(r.left, innerWidth - w - edge));
    if (!card.__side) card.__side = r.bottom + gap + h > innerHeight - edge && r.top - gap - h >= edge ? 'above' : 'below';
    let top = card.__side === 'above' ? r.top - gap - h : r.bottom + gap;
    top = Math.max(edge, Math.min(top, innerHeight - h - edge));
    card.style.left = left + 'px'; card.style.top = top + 'px'; card.style.visibility = 'visible';
  }};
  place();
  if (card.__placer) card.__placer.disconnect();
  card.__placer = new ResizeObserver(place);
  card.__placer.observe(card);
  if (card.__ready) card.__ready.disconnect();
  card.__ready = new MutationObserver(place);
  card.__ready.observe(card, {{ attributes: true, attributeFilter: ['data-ready'] }});
  clearTimeout(card.__timer);
  card.__timer = setTimeout(place, {CARD_WAIT_MS});
  card.focus();
}}"
    )
}

/// The floating card of a window: shown while its [`CardHost`] has a request. A click outside or Esc closes it; a
/// name in it opens that person's card in its place.
#[component]
pub fn CardLayer(
    session: Shared<MailSession>,
    photos: Option<Shared<DirectoryPhotos>>,
    actions: Option<CardActions>,
    /// The mail page, whose folders the person's latest messages come from; without it a card shows none.
    #[props(default)]
    mail: Option<Shared<MainViewModel>>,
) -> Element {
    let host = use_card_host().expect("a CardLayer sits under a CardHost");
    let card = use_hook(|| Shared(Arc::new(PersonCardViewModel::new(session.0.clone()))));
    let loads = card.clone();
    let options = move |with_actions: bool| match mail.as_ref().filter(|_| with_actions) {
        Some(mail) => CardOptions {
            mail_folders: mail.person_mail_folders(),
            except_message: mail.state().read(|s| s.current.as_ref().map(|c| c.detail.item_id.id.clone())),
            ..CardOptions::default()
        },
        None => CardOptions::default(),
    };
    let followed = options.clone();
    use_effect(move || {
        if let Some(request) = host.0() {
            let card = loads.clone();
            let options = options(request.actions);
            spawn(async move { card.load_with(request.address, options).await });
            document::eval(&place_js(&request.anchor_id));
        } else {
            loads.clear();
        }
    });
    let state = use_model(card.state());
    let Some(request) = host.0() else { return rsx! {} };
    // The card is drawn before its load starts, still holding the last person: it is ready once it is the one asked
    // for (a name followed inside the card keeps the card shown meanwhile).
    let settled = state.is_settled() && state.address.as_ref() == Some(&request.address);
    // Each button closes the card first.
    let shown = actions.filter(|_| request.actions).map(|a| CardActions {
        mail: EventHandler::new(move |p| {
            host.close();
            a.mail.call(p);
        }),
        send_file: EventHandler::new(move |p| {
            host.close();
            a.send_file.call(p);
        }),
        schedule: EventHandler::new(move |p| {
            host.close();
            a.schedule.call(p);
        }),
        add_contact: EventHandler::new(move |p| {
            host.close();
            a.add_contact.call(p);
        }),
        open_mail: EventHandler::new(move |m| {
            host.close();
            a.open_mail.call(m);
        }),
    });
    rsx! {
        div { class: "card-scrim", onclick: move |_| host.close() }
        div { id: "person-card", class: "card-float", role: "dialog", tabindex: "-1", "aria-label": "{request.address.display()}",
            "data-ready": if settled { "1" } else { "0" },
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    host.close();
                }
            },
            PersonCard { card: card.clone(), photos, actions: shown,
                on_open: { let card = card.clone(); move |a: MailboxAddress| {
                    // The name pressed goes with the old person's parts: the card keeps the focus, so Esc and Tab
                    // still work in it.
                    document::eval("document.getElementById('person-card')?.focus();");
                    let (card, options) = (card.clone(), followed(request.actions));
                    spawn(async move { card.load_with(a, options).await });
                } } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{place_js, CARD_WAIT_MS};

    /// The card follows one name only: opening it from another name (focus tabbed out of the card, another name
    /// pressed) stops the size watcher that kept it under the first, else both move it as its parts load.
    #[test]
    fn the_card_shows_once_settled_or_after_a_moment_and_keeps_its_side() {
        let js = place_js("card-from");
        assert!(js.contains("card.dataset.ready !== '1'"), "it waits for the parts");
        assert!(js.contains(&format!("Date.now() + {CARD_WAIT_MS}")) && js.contains(&format!("setTimeout(place, {CARD_WAIT_MS})")), "a moment at most");
        assert!(js.contains("new MutationObserver(place)"), "shown when it settles");
        assert!(js.contains("if (!card.__side)"), "above or below the name is chosen once");
    }

    #[test]
    fn a_new_placement_stops_the_last_one() {
        let js = place_js("card-from");
        let stop = js.find("card.__placer.disconnect()").expect("the last watcher is stopped");
        let start = js.find("new ResizeObserver(place)").unwrap();
        assert!(stop < start);
        assert!(js.contains("card.__placer = new ResizeObserver(place)"));
    }
}
