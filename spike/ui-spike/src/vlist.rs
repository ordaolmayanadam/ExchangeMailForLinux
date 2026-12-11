//! Sanal liste: yalnızca görünen satırlar (ve az bir pay) DOM'da.

use dioxus::prelude::*;
use std::ops::Range;

/// Mockup'taki `.it` satırının çizilmiş yüksekliği (77 px) + 1 px alt boşluk.
pub const ROW_H: f64 = 78.0;
const OVERSCAN: usize = 5;

/// Kaydırma konumuna göre DOM'da bulunacak satır aralığı.
pub fn visible_range(scroll_top: f64, viewport_h: f64, row_h: f64, len: usize, overscan: usize) -> Range<usize> {
    if len == 0 || row_h <= 0.0 {
        return 0..0;
    }
    let first = ((scroll_top.max(0.0) / row_h).floor() as usize).min(len - 1);
    let count = (viewport_h.max(0.0) / row_h).ceil() as usize;
    let start = first.saturating_sub(overscan);
    let end = (first + count + overscan).min(len);
    start..end
}

const NAMES: [&str; 8] = ["Ayşe Kaya", "Mehmet Demir", "Zeynep Arslan", "Can Yıldız", "Elif Şahin", "Burak Çelik", "Deniz Aydın", "Selin Koç"];

/// `len` uydurma satırlık sanal liste.
#[component]
pub fn VirtualList(len: usize) -> Element {
    let mut scroll_top = use_signal(|| 0.0f64);
    let mut viewport_h = use_signal(|| 760.0f64);
    let range = visible_range(scroll_top(), viewport_h(), ROW_H, len, OVERSCAN);
    let total = len as f64 * ROW_H;
    rsx! {
        div { class: "items",
            onmounted: move |e| async move {
                if let Ok(r) = e.get_client_rect().await {
                    viewport_h.set(r.size.height);
                }
            },
            onscroll: move |e| {
                scroll_top.set(e.scroll_top());
                viewport_h.set(e.client_height() as f64);
            },
            div { style: "height:{total}px;position:relative",
                for i in range {
                    div { key: "{i}", class: "it", style: "top:{i as f64 * ROW_H}px",
                        div { if i % 3 == 0 { span { class: "dot" } } }
                        div { class: "av", "{&NAMES[i % NAMES.len()][..1]}" }
                        div { class: "t",
                            b { "{NAMES[i % NAMES.len()]}" }
                            span { "Uydurma ileti #{i + 1}: haftalık durum toplantısı" }
                            i { "Bu satır sanal listenin denemesi için üretildi; gerçek veri değildir." }
                        }
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_at_top() {
        assert_eq!(visible_range(0.0, 760.0, 76.0, 10_000, 5), 0..15);
    }

    #[test]
    fn range_in_middle() {
        assert_eq!(visible_range(76.0 * 500.0, 760.0, 76.0, 10_000, 5), 495..515);
    }

    #[test]
    fn range_clamped_at_end() {
        assert_eq!(visible_range(76.0 * 9_995.0, 760.0, 76.0, 10_000, 5), 9_990..10_000);
    }
}
