//! The demo's message bodies (C# `DemoText`): plain paragraphs, one written the way Outlook writes it, and a newsletter
//! in tables, so the reading pane (and its dark scheme) has real HTML to show.

use postaci_core::message_html::encode;

fn paragraphs(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split("\n\n").map(|p| encode(p).replace('\n', "<br>"))
}

/// Paragraphs separated by blank lines become an HTML body, with the sender's first name as signature.
pub fn html(text: &str, signer: Option<&str>) -> String {
    let body: String = paragraphs(text).map(|p| format!("<p>{p}</p>")).collect();
    let signature = signer.map_or(String::new(), |s| format!("<p>{}</p>", encode(s.split(' ').next().unwrap_or(s))));
    format!("<html><body style=\"font-family:'Segoe UI',sans-serif;font-size:14px\">{body}{signature}</body></html>")
}

/// A body the way Outlook writes it: Word styles, black text and a colored signature, so the dark reading pane has
/// real colors to adapt.
pub fn outlook_html(text: &str, signer: &str, title: &str, note: &str) -> String {
    let body: String = paragraphs(text)
        .map(|p| format!("<p class=MsoNormal><span style='color:black'>{p}</span></p><p class=MsoNormal>&nbsp;</p>"))
        .collect();
    format!(
        "<html><head><style><!-- p.MsoNormal{{margin:0cm;font-size:11.0pt;font-family:\"Calibri\",sans-serif}} \
         a:link{{color:#0563C1;text-decoration:underline}} span.EmailStyle17{{mso-style-type:personal-compose;color:windowtext}} --></style></head>\
         <body lang=TR link=\"#0563C1\" vlink=\"#954F72\" style='word-wrap:break-word'><div class=WordSection1>{body}\
         <table style='background:#FFF2CC;border-collapse:collapse'><tr><td style='border-left:solid #C00000 3.0pt;padding:6.0pt 9.0pt'>\
         <p class=MsoNormal><b><span style='color:#C00000'>{}</span></b></p></td></tr></table><p class=MsoNormal>&nbsp;</p>\
         <p class=MsoNormal><b><span style='color:#1F497D'>{}</span></b><br>\
         <span style='font-size:9.0pt;color:#7F7F7F'>{}</span></p></div></body></html>",
        encode(note),
        encode(signer),
        encode(title)
    )
}

/// A newsletter laid out in tables with white backgrounds of its own and a dark banner.
pub fn newsletter_html(heading: &str, text: &str, link: &str, footer: &str) -> String {
    let body: String = text.split("\n\n").map(|p| format!("<p style=\"margin:0 0 12px\">{}</p>", encode(p))).collect();
    format!(
        "<html><body style=\"margin:0;background-color:#EEF1F5\"><table width=\"100%\" bgcolor=\"#EEF1F5\" cellpadding=\"0\" cellspacing=\"0\"><tr><td align=\"center\" style=\"padding:16px\">\
         <table width=\"560\" bgcolor=\"#FFFFFF\" cellpadding=\"0\" cellspacing=\"0\" style=\"border:1px solid #DDE3EA;font-family:'Segoe UI',Arial,sans-serif\">\
         <tr><td bgcolor=\"#1F3864\" style=\"padding:20px 24px;color:#FFFFFF;font-size:22px;font-weight:600\">{}</td></tr>\
         <tr><td style=\"padding:20px 24px;color:#333333;font-size:14px;line-height:1.5\">{body}\
         <a href=\"https://example.com/\" style=\"color:#2E75B6;font-weight:600\">{}</a></td></tr>\
         <tr><td bgcolor=\"#F7F9FB\" style=\"padding:12px 24px;color:#8A94A6;font-size:12px\">{}</td></tr>\
         </table></td></tr></table></body></html>",
        encode(heading),
        encode(link),
        encode(footer)
    )
}

/// The body's text on one line (the list's preview).
pub fn plain_text(html: &str) -> String {
    let mut text = String::new();
    let mut rest = html;
    // Styles go whole.
    while let Some(start) = rest.find("<style") {
        text.push_str(&rest[..start]);
        rest = rest[start..].find("</style>").map_or("", |end| &rest[start + end + "</style>".len()..]);
    }
    text.push_str(rest);
    let text = text.replace("</p>", " ").replace("</td>", " ");
    let mut stripped = String::new();
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            c if !in_tag => stripped.push(c),
            _ => {}
        }
    }
    let decoded = stripped
        .replace("&nbsp;", "\u{a0}")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    decoded.split(char::is_whitespace).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_become_a_body_signed_with_the_first_name() {
        let html = html("Merhaba,\n\nYarın <geliyorum> & sonra\nbakarız.", Some("Elif Yıldız"));
        assert_eq!(
            html,
            "<html><body style=\"font-family:'Segoe UI',sans-serif;font-size:14px\"><p>Merhaba,</p><p>Yarın &lt;geliyorum&gt; &amp; sonra<br>bakarız.</p><p>Elif</p></body></html>"
        );
        assert!(!self::html("a", None).contains("<p>Elif"));
    }

    #[test]
    fn the_preview_is_the_text_on_one_line() {
        assert_eq!(plain_text(&html("Merhaba,\n\nYarın & sonra.", Some("Elif Yıldız"))), "Merhaba, Yarın & sonra. Elif");
        let outlook = outlook_html("Merhaba,\n\nTeklif onaylandı.", "Can Öztürk", "Satış Müdürü", "Sözleşme imzası");
        assert_eq!(plain_text(&outlook), "Merhaba, Teklif onaylandı. Sözleşme imzası Can ÖztürkSatış Müdürü"); // as Windows: the <br> leaves no space
        let news = newsletter_html("Bülten", "Taslak hazır.", "Taslağı aç", "Şirket içi.");
        assert_eq!(plain_text(&news), "Bülten Taslak hazır. Taslağı aç Şirket içi.");
    }

    #[test]
    fn outlook_and_newsletter_bodies_carry_colors_of_their_own() {
        let outlook = outlook_html("a", "Can Öztürk", "Satış Müdürü", "not");
        assert!(outlook.contains("color:black") && outlook.contains("#1F497D") && outlook.contains("p.MsoNormal"));
        let news = newsletter_html("Başlık", "a", "b", "c");
        assert!(news.contains("bgcolor=\"#FFFFFF\"") && news.contains("bgcolor=\"#1F3864\""));
    }
}
