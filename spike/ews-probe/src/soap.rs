//! EWS SOAP envelopes for the probe and the few response fields it reads.
//! The envelope matches the Windows client's (`EwsClient.BuildRequest`).

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerVersion {
    pub major: u32,
    pub minor: u32,
    pub build: u32,
    pub revision: u32,
    pub version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InboxCounts {
    pub total: u32,
    pub unread: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoapError {
    Fault { code: String, message: String },
    ResponseError { code: String, message: String },
    Malformed(String),
}

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

const SOAP_NS: &str = "http://schemas.xmlsoap.org/soap/envelope/";
const T_NS: &str = "http://schemas.microsoft.com/exchange/services/2006/types";
const M_NS: &str = "http://schemas.microsoft.com/exchange/services/2006/messages";

fn envelope(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><soap:Envelope xmlns:soap="{SOAP_NS}" xmlns:t="{T_NS}" xmlns:m="{M_NS}"><soap:Header><t:RequestServerVersion Version="Exchange2013_SP1"/></soap:Header><soap:Body>{body}</soap:Body></soap:Envelope>"#
    )
}

/// `GetFolder` for the Inbox with its default shape (which carries TotalCount and UnreadCount).
pub fn get_folder_inbox() -> String {
    envelope(
        r#"<m:GetFolder><m:FolderShape><t:BaseShape>Default</t:BaseShape></m:FolderShape><m:FolderIds><t:DistinguishedFolderId Id="inbox"/></m:FolderIds></m:GetFolder>"#,
    )
}

/// `FindItem` on the Inbox that returns one item id only; the probe reads just TotalItemsInView.
pub fn find_item_inbox_count() -> String {
    envelope(
        r#"<m:FindItem Traversal="Shallow"><m:ItemShape><t:BaseShape>IdOnly</t:BaseShape></m:ItemShape><m:IndexedPageItemView MaxEntriesReturned="1" Offset="0" BasePoint="Beginning"/><m:ParentFolderIds><t:DistinguishedFolderId Id="inbox"/></m:ParentFolderIds></m:FindItem>"#,
    )
}

/// One element with its attributes and its direct text, by local name.
#[derive(Debug, Default)]
struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    text: String,
}

impl Node {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

fn local(name: &[u8]) -> String {
    let s = String::from_utf8_lossy(name);
    s.rsplit(':').next().unwrap_or_default().to_string()
}

fn node(e: &BytesStart) -> Node {
    let attrs = e
        .attributes()
        .flatten()
        .map(|a| (local(a.key.as_ref()), a.unescape_value().map(|v| v.into_owned()).unwrap_or_default()))
        .collect();
    Node { name: local(e.name().as_ref()), attrs, text: String::new() }
}

/// Every element of the document in order, flattened (the probe's responses are small).
fn nodes(xml: &str) -> Result<Vec<Node>, SoapError> {
    let mut reader = Reader::from_str(xml);
    let mut out: Vec<Node> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                open.push(out.len());
                out.push(node(&e));
            }
            Ok(Event::Empty(e)) => out.push(node(&e)),
            Ok(Event::Text(t)) => {
                if let Some(&i) = open.last() {
                    out[i].text.push_str(&t.unescape().map_err(|e| SoapError::Malformed(e.to_string()))?);
                }
            }
            Ok(Event::End(_)) => {
                open.pop();
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(SoapError::Malformed(e.to_string())),
        }
    }
    Ok(out)
}

fn text_of(nodes: &[Node], name: &str) -> Option<String> {
    nodes.iter().find(|n| n.name == name).map(|n| n.text.trim().to_string())
}

/// A SOAP fault, or a response message whose ResponseClass is not Success.
fn check(nodes: &[Node]) -> Result<(), SoapError> {
    if nodes.iter().any(|n| n.name == "Fault") {
        let code = text_of(nodes, "ResponseCode")
            .or_else(|| text_of(nodes, "faultcode").map(|c| local(c.as_bytes())))
            .unwrap_or_default();
        let message = text_of(nodes, "faultstring").unwrap_or_default();
        return Err(SoapError::Fault { code, message });
    }
    if let Some(msg) = nodes.iter().find(|n| n.name.ends_with("ResponseMessage")) {
        if msg.attr("ResponseClass") != Some("Success") {
            return Err(SoapError::ResponseError {
                code: text_of(nodes, "ResponseCode").unwrap_or_default(),
                message: text_of(nodes, "MessageText").unwrap_or_default(),
            });
        }
    }
    Ok(())
}

fn number(nodes: &[Node], name: &str) -> Result<u32, SoapError> {
    text_of(nodes, name)
        .and_then(|t| t.parse().ok())
        .ok_or_else(|| SoapError::Malformed(format!("{name} yok")))
}

pub fn parse_server_version(xml: &str) -> Option<ServerVersion> {
    let nodes = nodes(xml).ok()?;
    let n = nodes.iter().find(|n| n.name == "ServerVersionInfo")?;
    let num = |k: &str| n.attr(k).and_then(|v| v.parse().ok()).unwrap_or(0);
    Some(ServerVersion {
        major: num("MajorVersion"),
        minor: num("MinorVersion"),
        build: num("MajorBuildNumber"),
        revision: num("MinorBuildNumber"),
        version: n.attr("Version").unwrap_or_default().to_string(),
    })
}

pub fn parse_get_folder(xml: &str) -> Result<InboxCounts, SoapError> {
    let nodes = nodes(xml)?;
    check(&nodes)?;
    Ok(InboxCounts { total: number(&nodes, "TotalCount")?, unread: number(&nodes, "UnreadCount")? })
}

pub fn parse_find_item_total(xml: &str) -> Result<u32, SoapError> {
    let nodes = nodes(xml)?;
    check(&nodes)?;
    nodes
        .iter()
        .find(|n| n.name == "RootFolder")
        .and_then(|n| n.attr("TotalItemsInView"))
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| SoapError::Malformed("TotalItemsInView yok".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_folder_envelope_matches_windows() {
        let x = get_folder_inbox();
        assert!(x.contains(r#"<t:RequestServerVersion Version="Exchange2013_SP1"/>"#));
        assert!(x.contains(r#"<t:DistinguishedFolderId Id="inbox"/>"#));
        assert!(x.contains("<t:BaseShape>Default</t:BaseShape>"));
    }

    #[test]
    fn find_item_asks_ids_only_one_item() {
        let x = find_item_inbox_count();
        assert!(x.contains("<t:BaseShape>IdOnly</t:BaseShape>"));
        assert!(x.contains(r#"MaxEntriesReturned="1""#));
        assert!(x.contains(r#"Traversal="Shallow""#));
    }

    #[test]
    fn parses_server_version() {
        let v = parse_server_version(include_str!("../tests/fixtures/getfolder-inbox.xml")).unwrap();
        assert_eq!((v.major, v.minor, v.build), (15, 2, 1544));
        assert_eq!(v.version, "V2017_07_11");
    }

    #[test]
    fn parses_inbox_counts() {
        let c = parse_get_folder(include_str!("../tests/fixtures/getfolder-inbox.xml")).unwrap();
        assert_eq!((c.total, c.unread), (1234, 56));
    }

    #[test]
    fn parses_total_items_in_view() {
        assert_eq!(parse_find_item_total(include_str!("../tests/fixtures/finditem.xml")).unwrap(), 1234);
    }

    #[test]
    fn server_busy_is_fault() {
        let e = parse_get_folder(include_str!("../tests/fixtures/fault-serverbusy.xml")).unwrap_err();
        assert!(matches!(e, SoapError::Fault { ref code, .. } if code == "ErrorServerBusy"));
    }
}
