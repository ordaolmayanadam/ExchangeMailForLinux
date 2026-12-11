//! Aşama 0 arayüz denemesi: kendi başlık çubuğu, Buzul panelleri, sanal liste, betiksiz gövde.
//! Atılabilir kod; sonraki aşamalara yalnızca rapordaki kararlar taşınır.

mod body;
mod metrics;
mod titlebar;
mod vlist;

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use titlebar::{ResizeEdges, TitleBar};

const BUZUL_CSS: &str = include_str!("../assets/buzul.css");
const ORNEK_ILETI: &str = include_str!("../assets/ornek-ileti.html");

/// Komut satırı: `--liste` / `--govde` açılış sekmesi, `--koyu`, `--duz`, `--kaydir` (listeyi kendiliğinden kaydırır; kare/sn ölçümü için).
fn arg(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

fn main() {
    metrics::mark_start();
    let cfg = Config::new()
        .with_window(
            WindowBuilder::new()
                .with_title("Postacı")
                .with_decorations(false)
                .with_inner_size(LogicalSize::new(1440.0, 880.0)),
        )
        .with_menu(None)
        .with_disable_context_menu(true)
        .with_custom_head(format!("<style>{BUZUL_CSS}</style>"))
        // Gövdedeki cid: resimleri. Windows (WebView2) bu biçimi eşlemez; deneme Linux içindir.
        .with_custom_protocol("postaci", |_id, req| {
            println!("postaci_request={}", req.uri());
            dioxus::desktop::wry::http::Response::builder()
                .header("Content-Type", "image/svg+xml")
                .body(std::borrow::Cow::Borrowed(body::TEST_IMAGE_SVG.as_bytes()))
                .unwrap()
        });
    dioxus::LaunchBuilder::desktop().with_cfg(cfg).launch(App);
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Buzul,
    Liste,
    Govde,
}

#[component]
fn App() -> Element {
    let mut tab = use_signal(|| if arg("--liste") { Tab::Liste } else if arg("--govde") { Tab::Govde } else { Tab::Buzul });
    let mut solid = use_signal(|| arg("--duz"));
    let mut dark = use_signal(|| arg("--koyu"));
    let mut fps = use_signal(|| None::<u32>);
    let mut startup = use_signal(|| None::<u128>);
    let mut rss = use_signal(metrics::rss_mb);

    // Belleği saniyede bir yenile.
    use_future(move || async move {
        loop {
            tokio_sleep_1s().await;
            rss.set(metrics::rss_mb());
        }
    });

    // Kare/sn: uygulama sayfasında requestAnimationFrame sayacı (gövde çerçevesinin içinde değil).
    use_future(move || async move {
        let auto = if arg("--kaydir") { "true" } else { "false" };
        let js = FPS_JS.replace("__AUTO__", auto);
        let mut ev = document::eval(&js);
        while let Ok(v) = ev.recv::<u32>().await {
            println!("fps={v}");
            fps.set(Some(v));
        }
    });

    let mode = if dark() { "dark" } else { "light" };
    let win_class = if solid() { "win solid" } else { "win" };

    rsx! {
        div { class: "{win_class}", "data-m": "{mode}",
            onmounted: move |_| {
                if startup().is_none() {
                    let ms = metrics::since_start_ms();
                    println!("startup_ms={ms}");
                    startup.set(Some(ms));
                }
            },
            TitleBar { title: "Postacı",
                button { class: "tog", "aria-pressed": "{!solid()}", onclick: move |_| solid.set(false), "Saydam" }
                button { class: "tog", "aria-pressed": "{solid()}", onclick: move |_| solid.set(true), "Düz" }
                span { style: "width:8px" }
                button { class: "tog", "aria-pressed": "{!dark()}", onclick: move |_| dark.set(false), "Açık" }
                button { class: "tog", "aria-pressed": "{dark()}", onclick: move |_| dark.set(true), "Koyu" }
                span { style: "width:8px" }
            }
            div { class: "tabs",
                for (t, label) in [(Tab::Buzul, "Buzul"), (Tab::Liste, "Liste"), (Tab::Govde, "Gövde")] {
                    button { key: "{label}", class: if tab() == t { "on" } else { "" }, onclick: move |_| tab.set(t), "{label}" }
                }
            }
            div { class: "main",
                match tab() {
                    Tab::Buzul => rsx! { BuzulPage {} },
                    Tab::Liste => rsx! { div { class: "page one", div { class: "pane", div { class: "lh", h2 { "Gelen Kutusu" } span { style: "color:var(--muted);font-size:13px", "10.000 ileti" } } vlist::VirtualList { len: 10_000 } } } },
                    Tab::Govde => rsx! { div { class: "page one", div { class: "pane", div { class: "lh", h2 { "Örnek ileti" } } body::MessageBody { html: ORNEK_ILETI } } } },
                }
            }
            div { class: "status",
                span { "açılış: " {startup().map(|v| format!("{v} ms")).unwrap_or_else(|| "…".into())} }
                span { "bellek (bu süreç): {rss():.0} MB" }
                span { "kare/sn: " {fps().map(|v| v.to_string()).unwrap_or_else(|| "…".into())} }
            }
            ResizeEdges {}
        }
    }
}

/// Mockup'taki posta sayfasının boş iskeleti: klasörler zemin üstünde, liste ve okuma bölmesi cam panel.
#[component]
fn BuzulPage() -> Element {
    rsx! {
        div { class: "page",
            div { class: "pane folders",
                div { class: "fi on", "Gelen Kutusu" span { class: "n", "12" } }
                div { class: "fi", "Taslaklar" }
                div { class: "fi", "Gönderilmiş Öğeler" }
                div { class: "fi", "Silinmiş Öğeler" }
                div { class: "fi", "Arşiv" }
            }
            div {}
            div { class: "pane",
                div { class: "lh", h2 { "Gelen Kutusu" } }
                for i in 0..8 {
                    div { key: "{i}",
                        div { class: "ph w80" }
                        div { class: "ph w60" }
                    }
                }
            }
            div {}
            div { class: "pane",
                div { class: "lh", h2 { "Okuma bölmesi" } }
                div { class: "ph w40" }
                div { class: "ph w80" }
                div { class: "ph w60" }
            }
        }
    }
}

async fn tokio_sleep_1s() {
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
}

const FPS_JS: &str = r#"
const AUTO = __AUTO__;
let n = 0, t = performance.now(), dir = 1;
function f(now) {
  n++;
  if (AUTO) {
    const el = document.querySelector('.items');
    if (el) {
      el.scrollTop += 40 * dir;
      if (el.scrollTop + el.clientHeight >= el.scrollHeight - 1) dir = -1;
      if (el.scrollTop <= 0) dir = 1;
    }
  }
  if (now - t >= 1000) { dioxus.send(Math.round(n * 1000 / (now - t))); n = 0; t = now; }
  requestAnimationFrame(f);
}
requestAnimationFrame(f);
"#;
