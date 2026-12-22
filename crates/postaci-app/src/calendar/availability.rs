//! The availability timeline under "Uygunluğu göster" (C# `AvailabilityView`): a 24 px row per person between 07:00
//! and 20:00, the name in 170 px on the left with the initials on their color, the busy blocks drawn as the week's
//! (a light tint of the status and a 3 px strip), a faint row saying "Bilgi yok" for someone the server could not
//! answer for, the proposed time as one band across the rows with its times above, and the legend below.

use super::grid::status_class;
use dioxus::prelude::*;
use postaci_core::calendar::availability::{hour_labels, hour_lines, status_text, AvailabilityRow, Band, LEGEND};
use postaci_core::calendar::format::StatusKind;
use postaci_core::format::avatar::{color_index, initials};
use postaci_core::strings::{text, S};

/// A place on the timeline, in percent of the part right of the names.
fn across(percent: f64) -> String {
    format!("calc(var(--avl-name) + (100% - var(--avl-name)) * {percent} / 100)")
}

/// `stale`: the rows are left from an earlier read and the latest one failed (the hint says so): they are drawn faint,
/// without the band, which would put the new times on another day's or other attendees' rows.
#[component]
pub fn AvailabilityView(rows: Vec<AvailabilityRow>, band: Option<Band>, #[props(default)] stale: bool) -> Element {
    let lines = hour_lines();
    let band = band.filter(|_| !stale);
    rsx! {
        div { id: "appt-av", class: "avl",
            div { class: if stale { "avl-rows stale" } else { "avl-rows" },
                div { class: "avl-hours", "aria-hidden": "true",
                    for (label, x) in hour_labels() {
                        span { key: "{label}", class: "avl-hour", style: "left:{x}%", "{label}" }
                    }
                }
                for row in rows {
                    div { key: "{row.address}", class: if row.error.is_some() { "avl-row faint" } else { "avl-row" },
                        div { class: "avl-name", title: row.error.clone().unwrap_or_else(|| row.address.clone()),
                            span { class: "avl-pic", "aria-hidden": "true",
                                style: {
                                    let n = color_index(&row.address.to_lowercase());
                                    format!("background:var(--avatar-fill-{n});color:var(--avatar-text-{n})")
                                },
                                {initials(&row.picture_name)}
                            }
                            span { class: "avl-label", "{row.label}" }
                        }
                        div { class: "avl-track",
                            for (i, x) in lines.iter().enumerate() {
                                span { key: "{i}", class: "avl-line", style: "left:{x}%" }
                            }
                            for (i, b) in row.blocks.iter().enumerate() {
                                span { key: "{i}", class: "blk {status_class(b.status)}", style: "left:{b.left}%;width:{b.width}%", title: "{b.tooltip}" }
                            }
                            if row.error.is_some() {
                                span { class: "avl-noinfo", {text(S::Availability_NoInfo)} }
                            }
                        }
                    }
                }
                if let Some(band) = band {
                    div { class: "avl-band", style: "left:{across(band.left)};width:calc((100% - var(--avl-name)) * {band.width} / 100)",
                        span { class: "avl-band-label", "{band.label}" }
                    }
                }
            }
            div { class: "avl-legend",
                for status in LEGEND {
                    span { key: "{status:?}", class: "avl-key",
                        span { class: "blk {status_class(StatusKind::of(status, false))}" }
                        {status_text(status)}
                    }
                }
            }
        }
    }
}
