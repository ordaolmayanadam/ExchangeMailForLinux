//! Canned EWS answers for the mail page's tests (the Windows tests' constants), and a way to wait for the page.

use crate::clock::Clock;
use crate::mail::list::MailState;
use crate::mail::main::MainViewModel;
use crate::preferences::UserPreferences;
use crate::session::MailSession;
use crate::settings::AccountSettings;
use chrono::{FixedOffset, TimeZone};
use postaci_ews::fake::{FakeEwsServer, ok_body};
use std::sync::Arc;
use std::time::Duration;

pub const ME: &str = "ben@sirket.com";

/// Ids of the well-known folders, as `GetFolder` gives them.
pub fn well_known() -> String {
    let folder = |id: &str| {
        format!(
            r#"<m:GetFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Folders><t:Folder><t:FolderId Id="{id}" /></t:Folder></m:Folders></m:GetFolderResponseMessage>"#
        )
    };
    format!(
        "<m:GetFolderResponse><m:ResponseMessages>{}</m:ResponseMessages></m:GetFolderResponse>",
        ["ROOT", "INBOX", "DRAFTS", "SENT", "DELETED", "JUNK", "OUTBOX"].map(folder).concat()
    )
}

/// `FindFolder` with these folders: (id, parent, name, unread).
pub fn folders(list: &[(&str, &str, &str, i32)]) -> String {
    let rows: String = list
        .iter()
        .map(|(id, parent, name, unread)| {
            format!(
                r#"<t:Folder><t:FolderId Id="{id}" /><t:ParentFolderId Id="{parent}" /><t:FolderClass>IPF.Note</t:FolderClass><t:DisplayName>{name}</t:DisplayName><t:TotalCount>10</t:TotalCount><t:UnreadCount>{unread}</t:UnreadCount></t:Folder>"#
            )
        })
        .collect();
    ok_body("FindFolder", &format!(r#"<m:RootFolder IncludesLastItemInRange="true"><t:Folders>{rows}</t:Folders></m:RootFolder>"#))
}

/// The inbox alone, with one unread message.
pub fn inbox_only() -> String {
    folders(&[("INBOX", "ROOT", "Gelen Kutusu", 1)])
}

/// The inbox, Sent Items, Deleted Items and Projeler with Rotalar inside.
pub fn some_folders() -> String {
    folders(&[
        ("INBOX", "ROOT", "Gelen Kutusu", 1),
        ("SENT", "ROOT", "Gönderilmiş Öğeler", 0),
        ("DELETED", "ROOT", "Silinmiş Öğeler", 0),
        ("projects", "ROOT", "Projeler", 0),
        ("routes", "projects", "Rotalar", 0),
    ])
}

/// `FindItem` with these messages (id, read), all received on 2026-10-20 at 08:00 UTC; one page.
pub fn items(list: &[(&str, bool)]) -> String {
    items_page(list, true)
}

pub fn items_page(list: &[(&str, bool)], is_last: bool) -> String {
    let rows: String = list
        .iter()
        .map(|(id, read)| {
            format!(
                r#"<t:Message><t:ItemId Id="{id}" ChangeKey="ck" /><t:Subject>{id}</t:Subject><t:From><t:Mailbox><t:Name>Ali {id}</t:Name><t:EmailAddress>{id}@sirket.com</t:EmailAddress></t:Mailbox></t:From><t:DateTimeReceived>2026-10-20T08:00:00Z</t:DateTimeReceived><t:IsRead>{read}</t:IsRead></t:Message>"#
            )
        })
        .collect();
    let n = list.len();
    ok_body(
        "FindItem",
        &format!(
            r#"<m:RootFolder IndexedPagingOffset="{n}" TotalItemsInView="{}" IncludesLastItemInRange="{is_last}"><t:Items>{rows}</t:Items></m:RootFolder>"#,
            if is_last { n } else { n + 50 }
        ),
    )
}

/// `GetItem` of one message with an HTML body.
pub fn detail(id: &str) -> String {
    ok_body(
        "GetItem",
        &format!(
            r#"<m:Items><t:Message><t:ItemId Id="{id}" ChangeKey="ck2" /><t:Subject>{id}</t:Subject><t:Body BodyType="HTML">&lt;p&gt;x&lt;/p&gt;</t:Body><t:IsRead>true</t:IsRead></t:Message></m:Items>"#
        ),
    )
}

/// `UpdateItem` giving these ids a new change key.
pub fn marked(ids: &[&str]) -> String {
    let items: String = ids.iter().map(|id| format!(r#"<t:Message><t:ItemId Id="{id}" ChangeKey="ck3" /></t:Message>"#)).collect();
    ok_body("UpdateItem", &format!("<m:Items>{items}</m:Items>"))
}

pub const CONVERSATIONS: &str = r#"<m:FindConversationResponse ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
  <m:Conversations>
    <t:Conversation>
      <t:ConversationId Id="C1" />
      <t:ConversationTopic>Bütçe</t:ConversationTopic>
      <t:UniqueRecipients><t:String>Ben</t:String></t:UniqueRecipients>
      <t:UniqueSenders><t:String>Ali Veli</t:String><t:String>Ayşe Kaya</t:String></t:UniqueSenders>
      <t:LastDeliveryTime>2026-10-20T09:00:00Z</t:LastDeliveryTime>
      <t:HasAttachments>true</t:HasAttachments>
      <t:MessageCount>2</t:MessageCount>
      <t:GlobalMessageCount>3</t:GlobalMessageCount>
      <t:UnreadCount>1</t:UnreadCount>
      <t:Importance>High</t:Importance>
      <t:ItemIds><t:ItemId Id="I1" ChangeKey="k1" /><t:ItemId Id="I2" ChangeKey="k2" /></t:ItemIds>
    </t:Conversation>
    <t:Conversation>
      <t:ConversationId Id="C2" />
      <t:ConversationTopic>Tek ileti</t:ConversationTopic>
      <t:UniqueSenders><t:String>Mehmet</t:String></t:UniqueSenders>
      <t:LastDeliveryTime>2026-10-19T09:00:00Z</t:LastDeliveryTime>
      <t:MessageCount>1</t:MessageCount>
      <t:GlobalMessageCount>1</t:GlobalMessageCount>
      <t:UnreadCount>0</t:UnreadCount>
      <t:ItemIds><t:ItemId Id="I3" ChangeKey="k3" /></t:ItemIds>
    </t:Conversation>
  </m:Conversations>
  <m:TotalConversationsInView>2</m:TotalConversationsInView>
  <m:IndexedOffset>2</m:IndexedOffset>
</m:FindConversationResponse>"#;

pub const THREAD: &str = r#"<m:GetConversationItemsResponse><m:ResponseMessages>
  <m:GetConversationItemsResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>
    <m:Conversation><t:ConversationId Id="C1" /><t:ConversationNodes>
      <t:ConversationNode><t:Items><t:Message>
        <t:ItemId Id="I1" ChangeKey="k1" /><t:Subject>Bütçe</t:Subject>
        <t:From><t:Mailbox><t:Name>Ali Veli</t:Name><t:EmailAddress>ali@sirket.com</t:EmailAddress></t:Mailbox></t:From>
        <t:DateTimeReceived>2026-10-20T07:00:00Z</t:DateTimeReceived>
        <t:UniqueBody BodyType="HTML">&lt;html&gt;&lt;body&gt;&lt;p&gt;İlk taslak ekte.&lt;/p&gt;&lt;/body&gt;&lt;/html&gt;</t:UniqueBody>
      </t:Message></t:Items></t:ConversationNode>
      <t:ConversationNode><t:Items><t:Message>
        <t:ItemId Id="I2" ChangeKey="k2" /><t:Subject>YNT: Bütçe</t:Subject>
        <t:From><t:Mailbox><t:Name>Ayşe Kaya</t:Name><t:EmailAddress>ayse@sirket.com</t:EmailAddress></t:Mailbox></t:From>
        <t:DateTimeReceived>2026-10-20T08:00:00Z</t:DateTimeReceived>
        <t:UniqueBody BodyType="HTML">&lt;p&gt;Rakamlar &lt;b&gt;uygun&lt;/b&gt;.&lt;/p&gt;</t:UniqueBody>
      </t:Message></t:Items></t:ConversationNode>
      <t:ConversationNode><t:Items><t:Message>
        <t:ItemId Id="S1" ChangeKey="s1" /><t:Subject>YNT: Bütçe</t:Subject>
        <t:From><t:Mailbox><t:Name>Ben</t:Name><t:EmailAddress>ben@sirket.com</t:EmailAddress></t:Mailbox></t:From>
        <t:DateTimeReceived>2026-10-20T09:00:00Z</t:DateTimeReceived>
        <t:UniqueBody BodyType="Text">Teşekkürler &lt;script&gt;</t:UniqueBody>
      </t:Message></t:Items></t:ConversationNode>
    </t:ConversationNodes></m:Conversation>
  </m:GetConversationItemsResponseMessage>
</m:ResponseMessages></m:GetConversationItemsResponse>"#;

/// The batch `GetItem` that supplies each conversation row's newest message (preview and sender).
pub fn summaries() -> String {
    let one = |id: &str, from: &str, received: &str, preview: &str, read: bool| {
        let address = from.split(' ').next().unwrap().to_lowercase();
        format!(
            r#"<m:GetItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:Message><t:ItemId Id="{id}" ChangeKey="c" /><t:Subject>Konu</t:Subject><t:From><t:Mailbox><t:Name>{from}</t:Name><t:EmailAddress>{address}@sirket.com</t:EmailAddress></t:Mailbox></t:From><t:DateTimeReceived>{received}</t:DateTimeReceived><t:IsRead>{read}</t:IsRead><t:Preview>{preview}</t:Preview></t:Message></m:Items></m:GetItemResponseMessage>"#
        )
    };
    format!(
        "<m:GetItemResponse><m:ResponseMessages>{}{}{}</m:ResponseMessages></m:GetItemResponse>",
        one("I1", "Ali Veli", "2026-10-20T07:00:00Z", "İlk taslak ekte.", false),
        one("I2", "Ayşe Kaya", "2026-10-20T08:00:00Z", "Rakamlar uygun.", false),
        one("I3", "Mehmet", "2026-10-19T09:00:00Z", "Tek iletinin önizlemesi", true),
    )
}

/// No one found: the account's name stays the address.
pub fn no_person() -> String {
    r#"<m:ResolveNamesResponse><m:ResponseMessages><m:ResolveNamesResponseMessage ResponseClass="Warning"><m:MessageText>No results were found.</m:MessageText><m:ResponseCode>ErrorNameResolutionNoResults</m:ResponseCode></m:ResolveNamesResponseMessage></m:ResponseMessages></m:ResolveNamesResponse>"#.to_owned()
}

/// The clock of the tests: 2026-10-20, 14:00 in Istanbul.
pub fn clock() -> Clock {
    Clock::fixed(FixedOffset::east_opt(3 * 3600).unwrap().with_ymd_and_hms(2026, 10, 20, 14, 0, 0).unwrap())
}

/// The mail page over `server`, not yet initialized.
pub fn page(server: &FakeEwsServer, preferences: UserPreferences) -> MainViewModel {
    server.on("ResolveNames", &no_person());
    let account = AccountSettings { email: ME.into(), ..AccountSettings::default() };
    MainViewModel::new(Arc::new(MailSession::new(server.client(), account, preferences, clock())))
}

/// Waits (on the paused clock) until the page's state satisfies `done`; fails after a minute of test time.
pub async fn until(vm: &MainViewModel, done: impl Fn(&MailState) -> bool) {
    let mut changes = vm.state().subscribe();
    let wait = async {
        loop {
            if vm.state().read(&done) {
                return;
            }
            if changes.changed().await.is_err() {
                return;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(60), wait).await.expect("the page never got there");
    assert!(vm.state().read(&done));
}

/// Lets spawned work run until nothing is left to do now (on the paused clock, timers do not fire).
pub async fn settle() {
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
}

/// The ids of the listed rows, in order.
pub fn ids(vm: &MainViewModel) -> Vec<String> {
    vm.state().read(|s| s.messages.iter().map(|m| m.id.id.clone()).collect())
}

/// The key of the row at `index`.
pub fn key(vm: &MainViewModel, index: usize) -> String {
    vm.state().read(|s| s.messages[index].key())
}

/// The `Id`s of the request's elements named `local` (ItemId, ConversationId…), in order.
pub fn requested_ids(request: &postaci_ews::xml::El, local: &str) -> Vec<String> {
    request.descendants().into_iter().filter(|d| d.local() == local).filter_map(|d| d.attr_value("Id").map(str::to_owned)).collect()
}

/// The `FieldURI`s a request asks for.
pub fn fields(request: &postaci_ews::xml::El) -> Vec<String> {
    request.descendants().into_iter().filter(|d| d.local() == "FieldURI").filter_map(|d| d.attr_value("FieldURI").map(str::to_owned)).collect()
}

/// Queues `n` `GetItem` answers that give whichever message was asked for.
pub fn answer_details(server: &FakeEwsServer, n: usize) {
    for _ in 0..n {
        server.on_fn("GetItem", |request| detail(&requested_ids(request, "ItemId")[0]));
    }
}

/// How many requests of `op` were sent.
pub fn sent(server: &FakeEwsServer, op: &str) -> usize {
    server.operations().iter().filter(|o| *o == op).count()
}
