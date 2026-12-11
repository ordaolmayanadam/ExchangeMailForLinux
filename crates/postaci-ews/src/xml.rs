//! A small XML element tree, so the Windows version's LINQ-to-XML code ports line for line:
//! build requests with [`t`]/[`m`], read responses with [`El::get`]/[`El::all`]/[`El::value`].
//! Elements are matched by namespace URI and local name, never by prefix.

use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use quick_xml::NsReader;

/// Namespaces used by EWS and Autodiscover.
pub mod ns {
    pub const SOAP: &str = "http://schemas.xmlsoap.org/soap/envelope/";
    pub const T: &str = "http://schemas.microsoft.com/exchange/services/2006/types";
    pub const M: &str = "http://schemas.microsoft.com/exchange/services/2006/messages";
    pub const ERRORS: &str = "http://schemas.microsoft.com/exchange/services/2006/errors";
    pub const AUTOD_REQ: &str = "http://schemas.microsoft.com/exchange/autodiscover/outlook/requestschema/2006";
    pub const AUTOD_RESP: &str = "http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a";
    /// The EWS version every request asks for, as the Windows version does.
    pub const SERVER_VERSION: &str = "Exchange2013_SP1";
}

#[derive(Clone, Debug, PartialEq)]
pub struct El {
    pub ns: String,
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    El(El),
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct XmlError(pub String);

impl std::fmt::Display for XmlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "XML: {}", self.0)
    }
}

impl std::error::Error for XmlError {}

/// An element in the EWS types namespace (`t:`).
pub fn t(name: &str) -> El {
    El::new(ns::T, name)
}

/// An element in the EWS messages namespace (`m:`).
pub fn m(name: &str) -> El {
    El::new(ns::M, name)
}

impl El {
    pub fn new(ns: &str, name: &str) -> El {
        El { ns: ns.to_owned(), name: name.to_owned(), attrs: Vec::new(), children: Vec::new() }
    }

    pub fn attr(mut self, key: &str, value: impl Into<String>) -> El {
        self.attrs.push((key.to_owned(), value.into()));
        self
    }

    pub fn opt_attr(self, key: &str, value: Option<impl Into<String>>) -> El {
        match value {
            Some(v) => self.attr(key, v),
            None => self,
        }
    }

    pub fn child(mut self, el: El) -> El {
        self.children.push(Node::El(el));
        self
    }

    pub fn opt(self, el: Option<El>) -> El {
        match el {
            Some(el) => self.child(el),
            None => self,
        }
    }

    pub fn children(mut self, els: impl IntoIterator<Item = El>) -> El {
        self.children.extend(els.into_iter().map(Node::El));
        self
    }

    pub fn text(mut self, text: impl Into<String>) -> El {
        self.children.push(Node::Text(text.into()));
        self
    }

    pub fn local(&self) -> &str {
        &self.name
    }

    pub fn is(&self, ns: &str, local: &str) -> bool {
        self.ns == ns && self.name == local
    }

    /// The first child element with this name.
    pub fn get(&self, ns: &str, local: &str) -> Option<&El> {
        self.elements().find(|e| e.is(ns, local))
    }

    /// Every child element with this name.
    pub fn all<'a>(&'a self, ns: &'a str, local: &'a str) -> impl Iterator<Item = &'a El> + 'a {
        self.elements().filter(move |e| e.is(ns, local))
    }

    /// The child elements.
    pub fn elements(&self) -> impl Iterator<Item = &El> {
        self.children.iter().filter_map(|n| match n {
            Node::El(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    /// Every element under this one, depth first, not including itself.
    pub fn descendants(&self) -> Vec<&El> {
        let mut out = Vec::new();
        fn walk<'a>(e: &'a El, out: &mut Vec<&'a El>) {
            for c in e.elements() {
                out.push(c);
                walk(c, out);
            }
        }
        walk(self, &mut out);
        out
    }

    /// The text of this element and everything under it, like `(string)XElement`.
    pub fn value(&self) -> String {
        let mut s = String::new();
        fn walk(e: &El, s: &mut String) {
            for n in &e.children {
                match n {
                    Node::Text(t) => s.push_str(t),
                    Node::El(c) => walk(c, s),
                }
            }
        }
        walk(self, &mut s);
        s
    }

    /// The text of the first child with this name, if there is one.
    pub fn child_value(&self, ns: &str, local: &str) -> Option<String> {
        self.get(ns, local).map(El::value)
    }

    pub fn attr_value(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// Parses a document and returns its root element. Text made only of white space between elements is
/// dropped, as `XDocument.Parse` does.
pub fn parse(xml: &[u8]) -> Result<El, XmlError> {
    let xml = xml.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(xml);
    let mut reader = NsReader::from_reader(xml);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<El> = Vec::new();
    let err = |e: &dyn std::fmt::Display| XmlError(e.to_string());

    let open = |reader: &NsReader<&[u8]>, e: &quick_xml::events::BytesStart| -> Result<El, XmlError> {
        let (res, local) = reader.resolve_element(e.name());
        let ns = match res {
            ResolveResult::Bound(n) => String::from_utf8_lossy(n.as_ref()).into_owned(),
            ResolveResult::Unbound => String::new(),
            ResolveResult::Unknown(p) => {
                return Err(XmlError(format!("unknown prefix {}", String::from_utf8_lossy(&p))));
            }
        };
        let mut el = El::new(&ns, &String::from_utf8_lossy(local.as_ref()));
        for a in e.attributes() {
            let a = a.map_err(|e| err(&e))?;
            let key = a.key;
            if key.as_ref() == b"xmlns" || key.as_ref().starts_with(b"xmlns:") {
                continue;
            }
            let value = a.unescape_value().map_err(|e| err(&e))?.into_owned();
            el.attrs.push((String::from_utf8_lossy(key.local_name().as_ref()).into_owned(), value));
        }
        Ok(el)
    };

    let mut root: Option<El> = None;
    loop {
        match reader.read_event().map_err(|e| err(&e))? {
            Event::Start(e) => {
                let el = open(&reader, &e)?;
                stack.push(el);
            }
            Event::Empty(e) => {
                let el = open(&reader, &e)?;
                match stack.last_mut() {
                    Some(parent) => parent.children.push(Node::El(el)),
                    None => root = Some(el),
                }
            }
            Event::End(_) => {
                let el = stack.pop().ok_or_else(|| XmlError("unbalanced end tag".into()))?;
                match stack.last_mut() {
                    Some(parent) => parent.children.push(Node::El(el)),
                    None => root = Some(el),
                }
            }
            Event::Text(t) => {
                let text = t.unescape().map_err(|e| err(&e))?;
                if let Some(parent) = stack.last_mut()
                    && !text.chars().all(char::is_whitespace)
                {
                    parent.children.push(Node::Text(text.into_owned()));
                }
            }
            Event::CData(c) => {
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(Node::Text(String::from_utf8_lossy(&c).into_owned()));
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !stack.is_empty() {
        return Err(XmlError("document ends inside an element".into()));
    }
    root.ok_or_else(|| XmlError("no root element".into()))
}

/// Writes the element without formatting. `soap`, `t` and `m` keep their usual prefixes; another namespace on the
/// root becomes the default namespace, the rest get generated prefixes. All are declared on the root.
pub fn to_xml(el: &El) -> String {
    let mut spaces: Vec<String> = Vec::new();
    fn collect(e: &El, spaces: &mut Vec<String>) {
        if !e.ns.is_empty() && !spaces.contains(&e.ns) {
            spaces.push(e.ns.clone());
        }
        for c in e.elements() {
            collect(c, spaces);
        }
    }
    collect(el, &mut spaces);
    let mut generated = 0;
    let prefixes: Vec<(String, String)> = spaces
        .into_iter()
        .map(|n| {
            let p = match n.as_str() {
                ns::SOAP => "soap".to_owned(),
                ns::T => "t".to_owned(),
                ns::M => "m".to_owned(),
                _ if n == el.ns => String::new(),
                _ => {
                    generated += 1;
                    format!("a{generated}")
                }
            };
            (n, p)
        })
        .collect();
    let mut out = String::new();
    write_el(el, &prefixes, true, &mut out);
    out
}

fn write_el(e: &El, prefixes: &[(String, String)], root: bool, out: &mut String) {
    let prefix = prefixes.iter().find(|(n, _)| *n == e.ns).map(|(_, p)| p.as_str()).unwrap_or("");
    let qname = if prefix.is_empty() { e.name.clone() } else { format!("{prefix}:{}", e.name) };
    out.push('<');
    out.push_str(&qname);
    if root {
        for (n, p) in prefixes {
            if p.is_empty() {
                out.push_str(&format!(" xmlns=\"{}\"", escape(n, true)));
            } else {
                out.push_str(&format!(" xmlns:{p}=\"{}\"", escape(n, true)));
            }
        }
    }
    for (k, v) in &e.attrs {
        out.push_str(&format!(" {k}=\"{}\"", escape(v, true)));
    }
    if e.children.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for c in &e.children {
        match c {
            Node::El(c) => write_el(c, prefixes, false, out),
            Node::Text(t) => out.push_str(&escape(t, false)),
        }
    }
    out.push_str("</");
    out.push_str(&qname);
    out.push('>');
}

/// Escapes markup and drops characters XML 1.0 does not allow (control characters other than tab, line feed and
/// carriage return; U+FFFE, U+FFFF), which pasted text can carry.
fn escape(s: &str, attribute: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\t' if attribute => out.push_str("&#9;"),
            '\n' if attribute => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' | '\n' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

/// A SOAP request envelope around `op`, as the Windows version's `BuildRequest` writes it: the version header, then
/// any further header elements (the time zone).
pub fn envelope(op: El, header: Vec<El>) -> String {
    let env = El::new(ns::SOAP, "Envelope")
        .child(
            El::new(ns::SOAP, "Header")
                .child(t("RequestServerVersion").attr("Version", ns::SERVER_VERSION))
                .children(header),
        )
        .child(El::new(ns::SOAP, "Body").child(op));
    to_xml(&env)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_reparses() {
        let x = to_xml(&m("GetFolder").child(t("FolderShape").child(t("BaseShape").text("Default"))));
        let e = parse(x.as_bytes()).unwrap();
        assert_eq!(e.get(ns::T, "FolderShape").unwrap().get(ns::T, "BaseShape").unwrap().value(), "Default");
    }

    #[test]
    fn matches_by_namespace_not_prefix() {
        let a = r#"<x:R xmlns:x="http://schemas.microsoft.com/exchange/services/2006/types"><x:S>1</x:S></x:R>"#;
        let b = r#"<R xmlns="http://schemas.microsoft.com/exchange/services/2006/types"><S>1</S></R>"#;
        assert_eq!(parse(a.as_bytes()).unwrap().get(ns::T, "S").unwrap().value(), "1");
        assert_eq!(parse(b.as_bytes()).unwrap().get(ns::T, "S").unwrap().value(), "1");
    }

    #[test]
    fn text_is_escaped_and_control_chars_dropped() {
        let x = to_xml(&t("Subject").text("Ş & <x> ]]> \u{1}son\t"));
        assert_eq!(parse(x.as_bytes()).unwrap().value(), "Ş & <x> ]]> son\t");
    }

    #[test]
    fn envelope_has_version_header() {
        let x = envelope(m("GetFolder"), vec![]);
        assert!(x.contains(r#"<t:RequestServerVersion Version="Exchange2013_SP1"/>"#));
    }
}
