//! Printing the open message (C# `MailPage.OnPrintClick`, `HtmlViewer.PrintAsync`): its body, with the header only
//! printing shows, in a window that never shows. Its frame prints itself: WebKitGTK then prints that frame alone, in
//! the desktop's print dialog (where it can also be saved as a PDF), and the window closes when the dialog does.

use dioxus::desktop::{window, LogicalSize, WindowBuilder, WindowCloseBehaviour};
use dioxus::prelude::*;

/// The frame's `sandbox`: still no script (the message's own cannot run), but the page may reach the frame to ask it
/// to print, and the frame may then open the print dialog.
pub const PRINT_SANDBOX: &str = "allow-same-origin allow-modals";

/// Opens the printout of `document` (the body as the core's `prepare` made it).
pub fn open(document: String) {
    let config = crate::window::web_config()
        .with_window(WindowBuilder::new().with_title(postaci_core::app_info::NAME).with_visible(false).with_inner_size(LogicalSize::new(800.0, 1000.0)))
        .with_menu(None)
        .with_disable_context_menu(true)
        .with_custom_head("<style>html,body{margin:0;height:100%}.printout{display:block;width:100%;height:100%;border:0}</style>".into())
        .with_close_behaviour(WindowCloseBehaviour::WindowCloses)
        // The body's pictures, as in the reading pane.
        .with_asynchronous_custom_protocol("postaci", |_id, request, responder| crate::mail::protocol::handle(request, responder))
        .with_navigation_handler(crate::mail::protocol::allow_navigation);
    let dom = VirtualDom::new_with_props(PrintApp, PrintAppProps { document });
    window().new_window(dom, config);
}

/// The printout's page: the frame alone. Once it has loaded (its pictures too, at most 5 s as in C#), it prints.
#[component]
pub fn PrintApp(document: String) -> Element {
    use_hook(|| {
        spawn(async {
            let mut printing = document::eval(
                "const f = document.getElementById('printout');
                 const until = Date.now() + 5000;
                 const loaded = () => {
                   const d = f.contentDocument;
                   return d && d.readyState === 'complete' && [...d.images].every(i => i.complete);
                 };
                 while (!loaded() && Date.now() < until) { await new Promise(r => setTimeout(r, 50)); }
                 try { f.contentWindow.print(); } catch (e) {}
                 dioxus.send(true);",
            );
            // The dialog is open until the call returns.
            let _ = printing.recv::<bool>().await;
            window().close();
        });
    });
    rsx! {
        iframe { id: "printout", class: "printout", title: postaci_core::app_info::NAME, "sandbox": PRINT_SANDBOX, "referrerpolicy": "no-referrer",
            "srcdoc": "{document}" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_printout_lets_no_script_run() {
        assert!(!PRINT_SANDBOX.contains("allow-scripts"));
        assert!(!PRINT_SANDBOX.contains("allow-top-navigation"));
        assert!(!PRINT_SANDBOX.contains("allow-forms"));
    }

    #[tokio::test]
    async fn the_printout_is_the_body_with_its_header_and_no_app_chrome() {
        let document = postaci_core::message_html::add_print_header("<html><body><p>Gövde</p></body></html>", "<div class=\"pc-print\">Rapor</div>");
        let mut dom = VirtualDom::new_with_props(PrintApp, PrintAppProps { document });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.starts_with("<iframe"), "{html}");
        assert!(html.contains("sandbox=\"allow-same-origin allow-modals\""), "{html}");
        assert!(html.contains("pc-print") && html.contains("Gövde"), "{html}");
        assert!(!html.contains("titlebar") && !html.contains("class=\"shell\""), "{html}");
    }
}
