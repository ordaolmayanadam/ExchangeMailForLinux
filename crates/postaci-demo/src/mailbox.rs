//! The made-up mailbox (C# `DemoMailbox`): people, folders and conversations of a logistics company, with times
//! relative to now. The calendar and the contacts come with their stages.

use crate::text;
use chrono::{DateTime, Duration, FixedOffset, Local, NaiveTime, TimeZone};
pub use postaci_core::strings::Lang;

#[derive(Debug, Clone, PartialEq)]
pub struct DemoPerson {
    pub name: String,
    pub address: String,
    pub job_title: String,
    pub department: String,
    pub phone: String,
    pub mobile: String,
    pub office: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DemoFolder {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DemoAttachment {
    pub id: String,
    pub name: String,
    pub content_type: String,
    pub size: i64,
    /// A picture the body shows (`cid:`), with the angle brackets Exchange gives it.
    pub content_id: Option<String>,
    /// What GetAttachment sends; a line of text when none.
    pub content: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DemoMessage {
    pub id: String,
    pub folder_id: String,
    pub conversation_id: String,
    pub subject: String,
    pub from: DemoPerson,
    pub to: Vec<DemoPerson>,
    pub cc: Vec<DemoPerson>,
    pub received: DateTime<FixedOffset>,
    pub is_read: bool,
    pub importance: String,
    pub item_class: String,
    /// Only the text this message added (the conversation view shows it without quotes).
    pub body_html: String,
    pub attachments: Vec<DemoAttachment>,
}

impl DemoMessage {
    pub fn preview(&self) -> String {
        text::plain_text(&self.body_html)
    }
}

/// A made-up mailbox of a logistics company, with times relative to `now`.
#[derive(Debug, Clone)]
pub struct DemoMailbox {
    turkish: bool,
    next_id: u64,
    pub now: DateTime<FixedOffset>,
    pub company: String,
    pub me: DemoPerson,
    pub people: Vec<DemoPerson>,
    /// Each person's manager, for the directory.
    pub managers: Vec<(DemoPerson, DemoPerson)>,
    /// Distribution lists and their members (copied on the operations thread).
    pub groups: Vec<(DemoPerson, Vec<DemoPerson>)>,
    pub folders: Vec<DemoFolder>,
    pub messages: Vec<DemoMessage>,
    /// People with an automatic reply on (MailTips): the reply and when it ends.
    pub auto_replies: Vec<(DemoPerson, String, DateTime<FixedOffset>)>,
}

/// Options of one demo message; the defaults are a read, normal note in a conversation of its own.
#[derive(Default)]
struct Extra {
    unread: bool,
    high: bool,
    attachments: Vec<DemoAttachment>,
    item_class: Option<&'static str>,
    cc: Vec<DemoPerson>,
    same_conversation: bool,
    html: Option<String>,
}

/// The warehouse plan the demo's picture shows.
const WAREHOUSE_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"320\" height=\"160\" viewBox=\"0 0 320 160\">\
<rect width=\"320\" height=\"160\" rx=\"12\" fill=\"#E8F1FB\"/><path d=\"M60 124V70l100-40 100 40v54z\" fill=\"#2E75B6\"/>\
<rect x=\"130\" y=\"86\" width=\"60\" height=\"38\" fill=\"#FFFFFF\"/>\
<text x=\"160\" y=\"148\" font-family=\"sans-serif\" font-size=\"14\" text-anchor=\"middle\" fill=\"#1F3B57\">Gebze</text></svg>";

impl DemoMessage {
    /// Files attached, not only pictures the body shows (Exchange's HasAttachments).
    pub fn has_files(&self) -> bool {
        self.attachments.iter().any(|a| a.content_id.is_none())
    }
}

impl DemoMailbox {
    pub fn new(lang: Lang, now: DateTime<Local>) -> DemoMailbox {
        let turkish = lang == Lang::Tr;
        let t = |tr: &str, en: &str| if turkish { tr.to_owned() } else { en.to_owned() };
        let domain = t("kuzeylojistik.example", "harbor.example");
        let office = t("İstanbul Merkez, Kat 4", "Head Office, 4th floor");
        let phone = |ext: &str| if turkish { format!("+90 212 555 {} {}", &ext[..2], &ext[2..]) } else { format!("+44 20 7946 0{}", &ext[1..]) };
        let mobile = |ext: &str| if turkish { format!("+90 532 555 {} {}", &ext[..2], &ext[2..]) } else { format!("+44 7700 900{}", &ext[1..]) };
        let p = |tr: &str, en: &str, title_tr: &str, title_en: &str, dept_tr: &str, dept_en: &str, ext: &str| {
            let name = t(tr, en);
            DemoPerson {
                address: address(&name, &domain),
                name,
                job_title: t(title_tr, title_en),
                department: t(dept_tr, dept_en),
                phone: phone(ext),
                mobile: mobile(ext),
                office: office.clone(),
            }
        };
        let me = p("Deniz Kaya", "Alex Morgan", "Lojistik Planlama Uzmanı", "Logistics Planner", "Planlama", "Planning", "1204");
        let elif = p("Elif Yıldız", "Emma Clarke", "Operasyon Müdürü", "Operations Manager", "Operasyon", "Operations", "1101");
        let mert = p("Mert Aydın", "Daniel Brooks", "Yazılım Geliştirici", "Software Developer", "Bilgi Teknolojileri", "IT", "1310");
        let zeynep = p("Zeynep Arslan", "Olivia Bennett", "İnsan Kaynakları Uzmanı", "HR Specialist", "İnsan Kaynakları", "Human Resources", "1150");
        let can = p("Can Öztürk", "James Turner", "Satış Müdürü", "Sales Manager", "Satış", "Sales", "1220");
        let ayse = p("Ayşe Demir", "Sophie Walker", "Finans Uzmanı", "Financial Analyst", "Finans", "Finance", "1180");
        let burak = p("Burak Şahin", "Liam Foster", "Depo Sorumlusu", "Warehouse Supervisor", "Depo", "Warehouse", "1405");
        let selin = p("Selin Koç", "Chloe Harris", "Pazarlama Uzmanı", "Marketing Specialist", "Pazarlama", "Marketing", "1240");
        let emre = p("Emre Çelik", "Noah Mitchell", "BT Destek Uzmanı", "IT Support Specialist", "Bilgi Teknolojileri", "IT", "1333");
        let ops_team = DemoPerson {
            name: t("Operasyon Ekibi", "Operations Team"),
            address: t("operasyon@", "operations@") + &domain,
            job_title: String::new(),
            department: String::new(),
            phone: String::new(),
            mobile: String::new(),
            office: String::new(),
        };
        let local = now.fixed_offset();
        let leave_ends = (local.date_naive() + chrono::Duration::days(4)).and_hms_opt(17, 0, 0).unwrap().and_local_timezone(*local.offset()).unwrap();
        let folder = |id: &str, parent: Option<&str>, name: String| DemoFolder { id: id.into(), parent_id: parent.map(Into::into), name };
        let mut mailbox = DemoMailbox {
            turkish,
            next_id: 0,
            now: now.fixed_offset(),
            company: t("Kuzey Lojistik", "Harbor Logistics"),
            people: vec![me.clone(), elif.clone(), mert.clone(), zeynep.clone(), can.clone(), ayse.clone(), burak.clone(), selin.clone(), emre.clone()],
            managers: vec![
                (me.clone(), elif.clone()),
                (burak.clone(), elif.clone()),
                (mert.clone(), emre.clone()),
                (selin.clone(), can.clone()),
                (ayse.clone(), elif.clone()),
                (zeynep.clone(), elif.clone()),
            ],
            groups: vec![(ops_team, vec![elif.clone(), me.clone(), burak.clone(), ayse.clone(), zeynep.clone()])],
            me,
            folders: vec![
                folder("root", None, "Top of Information Store".into()),
                folder("inbox", Some("root"), t("Gelen Kutusu", "Inbox")),
                folder("drafts", Some("root"), t("Taslaklar", "Drafts")),
                folder("sentitems", Some("root"), t("Gönderilmiş Öğeler", "Sent Items")),
                folder("deleteditems", Some("root"), t("Silinmiş Öğeler", "Deleted Items")),
                folder("junkemail", Some("root"), t("Gereksiz E-posta", "Junk Email")),
                folder("outbox", Some("root"), t("Giden Kutusu", "Outbox")),
                folder("projects", Some("root"), t("Projeler", "Projects")),
                folder("routes", Some("projects"), t("Rota Optimizasyonu", "Route Planning")),
                folder("invoices", Some("root"), t("Faturalar", "Invoices")),
                folder("newsletters", Some("root"), t("Bültenler", "Newsletters")),
            ],
            messages: Vec::new(),
            auto_replies: vec![(
                burak.clone(),
                t(
                    "<p>Merhaba, yıllık izindeyim. Acil depo işleri için Elif Yıldız'a yazabilirsiniz.</p>",
                    "<p>Hi, I'm on annual leave. For urgent warehouse matters please contact Emma Clarke.</p>",
                ),
                leave_ends,
            )],
        };
        mailbox.messages = mailbox.build_messages([elif, mert, zeynep, can, ayse, burak, selin, emre]);
        mailbox
    }

    pub fn folder(&self, id: &str) -> Option<&DemoFolder> {
        self.folders.iter().find(|f| f.id == id)
    }

    pub fn new_id(&mut self, kind: &str) -> String {
        self.next_id += 1;
        format!("demo-{kind}-{}", self.next_id)
    }

    /// A short unread message that arrives now (`--demo-incoming`): a colleague asks something; the `number`th
    /// arrival, so senders and subjects take turns.
    pub fn new_arrival(&mut self, number: usize) -> DemoMessage {
        const SUBJECTS: [(&str, &str); 5] = [
            ("Sevkiyat durumu hakkında", "About the shipment status"),
            ("Kısa bir soru", "A quick question"),
            ("Yarınki toplantı saati", "Time of tomorrow's meeting"),
            ("Depo sayımı sonuçları", "Warehouse count results"),
            ("Rota değişikliği", "Route change"),
        ];
        let from = self.people[1 + number % (self.people.len() - 1)].clone();
        let (tr, en) = SUBJECTS[number % SUBJECTS.len()];
        let body = text::html(
            &self.t("Merhaba,\n\nBugün uygun olduğunda bakabilir misin? Teşekkürler.", "Hi,\n\nCould you have a look when you have a moment today? Thanks."),
            Some(&from.name),
        );
        DemoMessage {
            id: self.new_id("message"),
            folder_id: "inbox".into(),
            conversation_id: self.new_id("conversation"),
            subject: format!("{} ({number})", self.t(tr, en)),
            from,
            to: vec![self.me.clone()],
            cc: Vec::new(),
            received: Local::now().fixed_offset(),
            is_read: false,
            importance: "Normal".into(),
            item_class: "IPM.Note".into(),
            body_html: body,
            attachments: Vec::new(),
        }
    }

    /// An "Arşiv"/"Archive" folder with `count` older messages, one every 37 minutes back from now (`--demo-large`, to
    /// measure scrolling a long list).
    pub fn add_archive(&mut self, count: usize) {
        const SUBJECTS: [(&str, &str); 6] = [
            ("Haftalık sevkiyat raporu", "Weekly shipment report"),
            ("Depo sayımı", "Warehouse count"),
            ("Fatura onayı", "Invoice approval"),
            ("Rota planı", "Route plan"),
            ("Toplantı notları", "Meeting notes"),
            ("Müşteri talebi", "Customer request"),
        ];
        self.folders.push(DemoFolder { id: "archive".into(), parent_id: Some("root".into()), name: self.t("Arşiv", "Archive") });
        let body = text::html(&self.t("Arşivlenmiş ileti.", "Archived message."), None);
        for n in 0..count {
            let from = self.people[1 + n % (self.people.len() - 1)].clone();
            let (tr, en) = SUBJECTS[n % SUBJECTS.len()];
            let message = DemoMessage {
                id: self.new_id("archive"),
                folder_id: "archive".into(),
                conversation_id: self.new_id("conversation"),
                subject: format!("{} #{}", self.t(tr, en), count - n),
                from,
                to: vec![self.me.clone()],
                cc: Vec::new(),
                received: self.now - Duration::minutes(37 * (n as i64 + 1)),
                is_read: n % 7 != 0,
                importance: "Normal".into(),
                item_class: "IPM.Note".into(),
                body_html: body.clone(),
                attachments: Vec::new(),
            };
            self.messages.push(message);
        }
    }

    fn t(&self, tr: &str, en: &str) -> String {
        if self.turkish { tr.to_owned() } else { en.to_owned() }
    }

    /// `days` ago at that time of day; today, that long ago.
    fn ago(&self, days: i64, hour: u32, minute: u32) -> DateTime<FixedOffset> {
        if days == 0 {
            return self.now - Duration::minutes(i64::from(hour * 60 + minute));
        }
        let day = self.now.date_naive() - Duration::days(days);
        let at = day.and_time(NaiveTime::from_hms_opt(hour, minute, 0).unwrap());
        self.now.offset().from_local_datetime(&at).unwrap()
    }

    fn file(&mut self, tr: &str, en: &str, content_type: &str, size: i64) -> DemoAttachment {
        DemoAttachment { id: self.new_id("attachment"), name: self.t(tr, en), content_type: content_type.into(), size, content_id: None, content: None }
    }

    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        list: &mut Vec<DemoMessage>,
        folder: &str,
        from: &DemoPerson,
        to: &[&DemoPerson],
        received: DateTime<FixedOffset>,
        subject: (&str, &str),
        body: (&str, &str),
        extra: Extra,
    ) {
        let conversation = match list.last() {
            Some(last) if extra.same_conversation => last.conversation_id.clone(),
            _ => self.new_id("conversation"),
        };
        let message = DemoMessage {
            id: self.new_id("message"),
            folder_id: folder.into(),
            conversation_id: conversation,
            subject: self.t(subject.0, subject.1),
            from: from.clone(),
            to: to.iter().map(|p| (*p).clone()).collect(),
            cc: extra.cc,
            received,
            is_read: !extra.unread,
            importance: if extra.high { "High" } else { "Normal" }.into(),
            item_class: extra.item_class.unwrap_or("IPM.Note").into(),
            body_html: extra.html.unwrap_or_else(|| text::html(&self.t(body.0, body.1), Some(&from.name))),
            attachments: extra.attachments,
        };
        list.push(message);
    }

    fn build_messages(&mut self, people: [DemoPerson; 8]) -> Vec<DemoMessage> {
        let [elif, mert, zeynep, can, ayse, burak, selin, emre] = people;
        let me = self.me.clone();
        let ops = self.groups[0].0.clone();
        let xlsx = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
        let mut list = Vec::new();
        let same = || Extra { same_conversation: true, ..Extra::default() };
        // A three-message thread: Elif asks, I answer, Elif follows up (newest in the inbox).
        let at = self.ago(1, 15, 20);
        self.add(&mut list, "inbox", &elif, &[&me, &burak], at,
            ("Haftalık operasyon toplantısı gündemi", "Weekly operations meeting agenda"),
            ("Merhaba,\n\nYarınki toplantıda sevkiyat performansını, depo doluluk oranını ve yeni rota planını konuşacağız. Eklemek istediğiniz bir başlık varsa bugün yazabilir misiniz?",
             "Hi both,\n\nTomorrow we will go through shipment performance, warehouse capacity and the new route plan. If there is anything you would like to add, please let me know today."),
            Extra { cc: vec![can.clone(), ops], ..Extra::default() });
        let at = self.ago(1, 16, 5);
        self.add(&mut list, "sentitems", &me, &[&elif], at,
            ("YNT: Haftalık operasyon toplantısı gündemi", "RE: Weekly operations meeting agenda"),
            ("Merhaba Elif,\n\nKasım kampanyası için ek araç ihtiyacını da gündeme ekleyebilir miyiz? Kısa bir tablo hazırladım, toplantıda paylaşırım.",
             "Hi Emma,\n\nCould we also add the extra vehicles we need for the November campaign? I have prepared a short table and will share it in the meeting."),
            same());
        let at = self.ago(0, 0, 25);
        self.add(&mut list, "inbox", &elif, &[&me], at,
            ("YNT: Haftalık operasyon toplantısı gündemi", "RE: Weekly operations meeting agenda"),
            ("Harika fikir, ekledim. Tabloyu toplantıdan önce ekibe de gönderirsen herkes hazırlıklı gelir.\n\nTeşekkürler!",
             "Great idea, added. If you send the table to the team before the meeting, everyone can come prepared.\n\nThanks!"),
            Extra { unread: true, ..same() });
        let at = self.ago(0, 1, 10);
        self.add(&mut list, "inbox", &mert, &[&me], at,
            ("Depo yönetim sistemi bu akşam güncelleniyor", "Warehouse management system update tonight"),
            ("Merhaba,\n\nDepo yönetim sistemi bu akşam 22:00 ile 23:30 arasında güncellenecek. Bu sürede barkod okuyucular çevrim dışı çalışacak; kayıtlar güncelleme bitince kendiliğinden aktarılacak.",
             "Hi,\n\nThe warehouse management system will be updated tonight between 10:00 and 11:30 pm. Barcode scanners will work offline during that time; records will sync automatically once the update is done."),
            Extra { unread: true, high: true, ..Extra::default() });
        let at = self.ago(0, 2, 40);
        self.add(&mut list, "inbox", &can, &[&me, &elif], at,
            ("Müşteri ziyareti: hazırlık toplantısı", "Client visit: preparation meeting"),
            ("Perşembe günkü müşteri ziyaretinden önce sunumu ve teslimat takvimini birlikte gözden geçirelim.",
             "Before Thursday's client visit, let's review the presentation and the delivery schedule together."),
            Extra { unread: true, item_class: Some("IPM.Schedule.Meeting.Request"), ..Extra::default() });
        let at = self.ago(1, 11, 5);
        self.add(&mut list, "inbox", &burak, &[&me], at,
            ("İptal edildi: Tedarikçi değerlendirmesi", "Canceled: Supplier review"),
            ("Tedarikçi değerlendirmesini önümüzdeki aya erteliyoruz; yeni tarih netleşince tekrar davet göndereceğim.",
             "We are moving the supplier review to next month; I will send a new invitation once the date is set."),
            Extra { item_class: Some("IPM.Schedule.Meeting.Canceled"), ..Extra::default() });
        let at = self.ago(1, 9, 40);
        self.add(&mut list, "inbox", &burak, &[&me], at,
            ("Kabul edildi: Haftalık özet", "Accepted: Weekly wrap-up"),
            ("Orada olacağım, haftanın sevkiyat rakamlarını da getiriyorum.", "I will be there, and I will bring this week's shipment figures."),
            Extra { item_class: Some("IPM.Schedule.Meeting.Resp.Pos"), ..Extra::default() });
        let at = self.ago(0, 3, 15);
        let report = self.file("Masraf_Raporu_Ekim.xlsx", "Expense_Report_October.xlsx", xlsx, 48_640);
        self.add(&mut list, "inbox", &ayse, &[&me], at,
            ("Ekim ayı masraf raporu", "October expense report"),
            ("Merhaba Deniz,\n\nEkim ayı masraf raporunu ekte bulabilirsin. Yakıt kalemindeki artışı kampanya dönemine bağladım; uygunsa onaylayıp bana geri gönderebilir misin?",
             "Hi Alex,\n\nPlease find the October expense report attached. I put the increase in fuel costs down to the campaign period; if it looks right, could you approve it and send it back?"),
            Extra { attachments: vec![report], ..Extra::default() });
        let at = self.ago(0, 5, 0);
        let programme = self.file("Oryantasyon_Programi.pdf", "Onboarding_Programme.pdf", "application/pdf", 312_400);
        let team = self.file("Ekip_Listesi.xlsx", "Team_List.xlsx", xlsx, 49_357);
        self.add(&mut list, "inbox", &zeynep, &[&me], at,
            ("Yeni çalışanlar için oryantasyon programı", "Onboarding programme for new starters"),
            ("Merhaba,\n\nKasım ayında aramıza katılacak arkadaşlar için oryantasyon programını ekledim. Planlama ekibinin tanıtımı için çarşamba 14:00 uygun mu?",
             "Hello,\n\nI have attached the onboarding programme for the colleagues joining us in November. Would Wednesday at 2 pm work for the planning team's introduction?"),
            Extra { attachments: vec![programme, team], ..Extra::default() });
        let at = self.ago(1, 16, 40);
        self.add(&mut list, "inbox", &burak, &[&me], at,
            ("İzmir sevkiyatında gecikme", "Delay on the Bristol shipment"),
            ("Merhaba,\n\nİzmir'e giden 3 numaralı sevkiyat yoğun trafik nedeniyle yaklaşık iki saat gecikecek. Müşteriye bilgi verdim.",
             "Hi,\n\nShipment no. 3 to Bristol will be about two hours late because of heavy traffic. I have let the customer know."),
            Extra::default());
        let at = self.ago(1, 16, 55);
        self.add(&mut list, "sentitems", &me, &[&burak], at,
            ("YNT: İzmir sevkiyatında gecikme", "RE: Delay on the Bristol shipment"),
            ("Teşekkürler Burak. Yarınki rotayı buna göre güncelliyorum.", "Thanks Liam. I'm updating tomorrow's route accordingly."),
            same());
        let at = self.ago(1, 11, 5);
        // Laid out like a real newsletter (white tables, dark banner) to show how the dark reading pane adapts it.
        let newsletter = text::newsletter_html(
            &self.t("Kuzey Lojistik Bülteni · Kasım", "Harbor Logistics News · November"),
            &self.t("Kasım bülteninin taslağı hazır. Bu sayıda kampanya dönemi hazırlıkları, yeni depo ekibi ve rota optimizasyonu pilotu var.\n\nPlanlama ekibinden kısa bir başarı hikâyesi eklemek isteriz; birkaç cümle yazabilir misin?",
                "The November newsletter draft is ready. This issue covers campaign preparations, the new warehouse team and the route optimisation pilot.\n\nWe would love a short success story from the planning team; could you write a few sentences?"),
            &self.t("Taslağı aç", "Open the draft"),
            &self.t("Bu bülten şirket içi dağıtım içindir.", "This newsletter is for internal distribution."),
        );
        self.add(&mut list, "newsletters", &selin, &[&me], at,
            ("Kasım bülteni taslağı", "November newsletter draft"),
            ("", ""),
            Extra { html: Some(newsletter), ..Extra::default() });
        let at = self.ago(2, 9, 30);
        self.add(&mut list, "inbox", &emre, &[&me], at,
            ("Parola yenileme hatırlatması", "Password renewal reminder"),
            ("Merhaba,\n\nŞirket hesabınızın parolasının süresi 7 gün içinde dolacak. Windows'ta Ctrl+Alt+Del → Parolayı değiştir ile yenileyebilirsiniz.",
             "Hello,\n\nYour company account password expires in 7 days. You can renew it in Windows with Ctrl+Alt+Del → Change a password."),
            Extra::default());
        // A picture of its own in the body and one from the web, which waits for "Resimleri göster" (from a domain
        // that never resolves, so the demo reaches no one).
        let at = self.ago(3, 9, 40);
        let picture = DemoAttachment {
            id: self.new_id("attachment"),
            name: "depo.svg".into(),
            content_type: "image/svg+xml".into(),
            size: WAREHOUSE_SVG.len() as i64,
            content_id: Some("<depo-plan@demo>".into()),
            content: Some(WAREHOUSE_SVG.as_bytes().to_vec()),
        };
        let words = self.t("Gebze'deki yeni depomuz bu sabah açıldı. Yerleşim planı ve açılıştan bir kare aşağıda.",
            "Our new warehouse in Gebze opened this morning. The layout plan and a shot from the opening are below.");
        let (plan, shot) = (self.t("Depo yerleşim planı", "Warehouse layout plan"), self.t("Açılış", "The opening"));
        let html = text::html(&words, Some(&mert.name)).replace(
            "</body>",
            &format!("<p><img src=\"cid:depo-plan@demo\" alt=\"{plan}\" width=\"320\" height=\"160\"></p>\
                      <p><img src=\"https://images.demo.invalid/acilis.jpg\" alt=\"{shot}\" width=\"320\" height=\"160\"></p></body>"),
        );
        self.add(&mut list, "inbox", &mert, &[&me], at,
            ("Yeni depo açıldı", "The new warehouse is open"),
            ("", ""),
            Extra { html: Some(html), attachments: vec![picture], ..Extra::default() });
        let at = self.ago(3, 14, 0);
        let deck = self.file("Rota_Sonuclari.pptx", "Route_Results.pptx", "application/vnd.openxmlformats-officedocument.presentationml.presentation", 1_204_224);
        self.add(&mut list, "routes", &elif, &[&me, &mert], at,
            ("Rota optimizasyonu sonuçları", "Route optimisation results"),
            ("Pilot bölgede yeni rota algoritmasıyla günlük kilometre %12 azaldı. Sonuçları ekteki sunumda özetledim.",
             "In the pilot region the new routing algorithm cut daily mileage by 12%. I have summarised the results in the attached deck."),
            Extra { attachments: vec![deck], ..Extra::default() });
        let at = self.ago(3, 15, 10);
        self.add(&mut list, "routes", &mert, &[&elif, &me], at,
            ("YNT: Rota optimizasyonu sonuçları", "RE: Route optimisation results"),
            ("Harika sonuç! Algoritmayı gelecek ay tüm bölgelere açabiliriz.", "Great result! We can roll the algorithm out to all regions next month."),
            same());
        let at = self.ago(4, 10, 20);
        // Written the way Outlook writes it (black text, colored signature) for the dark reading pane.
        let outlook = text::outlook_html(
            &self.t("Merhaba,\n\nMüjde: Ege bölgesi dağıtım teklifimiz onaylandı. Başlangıç tarihi 1 Aralık. Planlama tarafında neye ihtiyaç olduğunu konuşalım.",
                "Hi,\n\nGood news: our distribution proposal for the South West has been approved. It starts on 1 December. Let's talk about what planning needs."),
            &can.name,
            &can.job_title,
            &self.t("Sözleşme imzası 25 Kasım'a kadar tamamlanmalı.", "The contract must be signed by 25 November."),
        );
        self.add(&mut list, "inbox", &can, &[&me], at, ("Teklif onaylandı", "Proposal approved"), ("", ""), Extra { html: Some(outlook), ..Extra::default() });
        let at = self.ago(5, 13, 45);
        let invoices = self.file("Faturalar_Eylul.zip", "Invoices_September.zip", "application/zip", 2_457_600);
        self.add(&mut list, "invoices", &ayse, &[&me], at,
            ("Eylül faturaları", "September invoices"),
            ("Eylül ayı taşıma faturaları ekte. Muhasebe kayıtları tamamlandı.", "The September transport invoices are attached. The accounting entries are complete."),
            Extra { attachments: vec![invoices], ..Extra::default() });
        let at = self.ago(6, 16, 0);
        self.add(&mut list, "inbox", &ayse, &[&me, &elif], at,
            ("2027 bütçe planlaması", "2027 budget planning"),
            ("2027 bütçe çalışması için ekiplerin ihtiyaçlarını ay sonuna kadar toplamamız gerekiyor. Şablonu paylaşılan klasöre koydum.",
             "For the 2027 budget we need to collect each team's requirements by the end of the month. I have put the template in the shared folder."),
            Extra::default());
        let at = self.ago(8, 12, 30);
        self.add(&mut list, "inbox", &zeynep, &[&me], at,
            ("Yılbaşı etkinliği anketi", "End-of-year party survey"),
            ("Yılbaşı etkinliği için tarih ve mekân tercihlerinizi soruyoruz. Anket cuma gününe kadar açık.",
             "We would like your preferences for the end-of-year party date and venue. The survey is open until Friday."),
            Extra::default());
        let at = self.ago(2, 17, 15);
        self.add(&mut list, "sentitems", &me, &[&selin], at,
            ("Bülten için başarı hikâyesi", "Success story for the newsletter"),
            ("Merhaba Selin,\n\nRota optimizasyonu pilotunun sonuçlarını kısaca özetledim, uygun gördüğün gibi kısaltabilirsin.",
             "Hi Chloe,\n\nI have summarised the route optimisation pilot briefly; feel free to shorten it as you see fit."),
            Extra::default());
        let at = self.ago(0, 0, 50);
        self.add(&mut list, "drafts", &me, &[&can], at,
            ("Kasım kampanyası araç ihtiyacı", "Vehicles for the November campaign"),
            ("Merhaba Can,\n\nKampanya dönemi için tahmini ek araç ihtiyacı:", "Hi James,\n\nOur estimated extra vehicle needs for the campaign period:"),
            Extra::default());
        let spam = DemoPerson {
            name: self.t("Kampanya Merkezi", "Prize Centre"),
            address: "noreply@kampanya-firsat.example".into(),
            job_title: String::new(),
            department: String::new(),
            phone: String::new(),
            mobile: String::new(),
            office: String::new(),
        };
        let at = self.ago(2, 3, 12);
        self.add(&mut list, "junkemail", &spam, &[&me], at,
            ("Tebrikler! Ödül kazandınız", "Congratulations! You have won a prize"),
            ("Ödülünüzü almak için hemen tıklayın.", "Click now to claim your prize."),
            Extra::default());
        list
    }
}

/// "Ayşe Demir" at the domain: "ayse.demir@…", without Turkish letters.
fn address(name: &str, domain: &str) -> String {
    let ascii: String = name
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'ı' => 'i',
            'ğ' => 'g',
            'ü' => 'u',
            'ş' => 's',
            'ö' => 'o',
            'ç' => 'c',
            ' ' => '.',
            c => c,
        })
        .collect();
    format!("{ascii}@{domain}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 10, 28, 10, 0, 0).unwrap()
    }

    #[test]
    fn the_mailbox_speaks_the_language_it_is_made_in() {
        let tr = DemoMailbox::new(Lang::Tr, now());
        assert_eq!(tr.me.name, "Deniz Kaya");
        assert_eq!(tr.me.address, "deniz.kaya@kuzeylojistik.example");
        assert_eq!(tr.folder("inbox").unwrap().name, "Gelen Kutusu");
        assert!(tr.messages.iter().any(|m| m.subject == "Haftalık operasyon toplantısı gündemi"));
        let en = DemoMailbox::new(Lang::En, now());
        assert_eq!(en.me.address, "alex.morgan@harbor.example");
        assert_eq!(en.folder("routes").unwrap().name, "Route Planning");
        assert_eq!(en.people.iter().find(|p| p.name == "Emre Çelik"), None);
        // Turkish letters are left out of addresses.
        assert!(tr.people.iter().any(|p| p.address == "ayse.demir@kuzeylojistik.example"));
        assert!(tr.people.iter().any(|p| p.address == "emre.celik@kuzeylojistik.example"));
    }

    #[test]
    fn times_are_relative_to_now() {
        let mailbox = DemoMailbox::new(Lang::En, now());
        let newest = mailbox.messages.iter().map(|m| m.received).max().unwrap();
        assert_eq!(newest, now().fixed_offset() - chrono::Duration::minutes(25));
        // Earlier days at their own time of day.
        let reminder = mailbox.messages.iter().find(|m| m.subject == "Password renewal reminder").unwrap();
        assert_eq!(reminder.received.naive_local().to_string(), "2026-10-26 09:30:00");
    }

    #[test]
    fn a_conversation_spans_the_inbox_and_sent_items() {
        let mailbox = DemoMailbox::new(Lang::Tr, now());
        let agenda: Vec<_> = mailbox.messages.iter().filter(|m| m.subject.ends_with("Haftalık operasyon toplantısı gündemi")).collect();
        assert_eq!(agenda.len(), 3);
        assert!(agenda.iter().all(|m| m.conversation_id == agenda[0].conversation_id));
        assert_eq!(agenda.iter().filter(|m| m.folder_id == "sentitems").count(), 1);
        assert_eq!(agenda[0].cc.len(), 2); // with the operations list
    }

    #[test]
    fn new_arrivals_take_turns() {
        let mut mailbox = DemoMailbox::new(Lang::Tr, now());
        let first = mailbox.new_arrival(1);
        let second = mailbox.new_arrival(2);
        assert_eq!(first.subject, "Kısa bir soru (1)");
        assert_eq!(second.subject, "Yarınki toplantı saati (2)");
        assert_ne!(first.from, second.from);
        assert!(!first.is_read);
        assert_eq!(first.folder_id, "inbox");
        assert_ne!(first.id, second.id);
    }

    #[test]
    fn a_large_archive_holds_the_asked_number_of_messages_newest_first() {
        let mut m = DemoMailbox::new(Lang::En, now());
        let before = m.messages.len();
        m.add_archive(10_000);
        assert_eq!(m.folder("archive").map(|f| f.name.as_str()), Some("Archive"));
        let archive: Vec<&DemoMessage> = m.messages.iter().filter(|x| x.folder_id == "archive").collect();
        assert_eq!(archive.len(), 10_000);
        assert_eq!(m.messages.len(), before + 10_000);
        assert!(archive.windows(2).all(|w| w[0].received > w[1].received));
        assert!(archive.iter().any(|x| !x.is_read) && archive.iter().any(|x| x.is_read));
    }
}
