//! The availability timeline under "Uygunluğu göster" (C# `AvailabilityView`): a 24 px row per person between 07:00
//! and 20:00, the name in 170 px on the left with the initials on their color, the busy blocks drawn as the week's
//! (a light tint of the status and a 3 px strip), a faint row saying "Bilgi yok" for someone the server could not
//! answer for, the proposed time as one band across the rows with its times above, and the legend below.

use super::grid::status_class;
use dioxus::prelude::*;
use postaci_core::calendar::availability::{hour_lines, status_text, AvailabilityRow, Band, LEGEND};
use postaci_core::calendar::format::StatusKind;
use postaci_core::format::avatar::{color_index, initials};
use postaci_core::strings::{text, S};

/// A place on the timeline, in percent of the part right of the names.
fn across(percent: f64) -> String {
    format!("calc(var(--av-name) + (100% - var(--av-name)) * {percent} / 100)")
}

#[component]
pub fn AvailabilityView(rows: Vec<AvailabilityRow>, band: Option<Band>) -> Element {
    let lines = hour_lines();
    rsx! {
        div { id: "appt-av", class: "av",
            div { class: "av-rows",
                for row in rows {
                    div { key: "{row.address}", class: if row.error.is_some() { "av-row faint" } else { "av-row" },
                        div { class: "av-name", title: row.error.clone().unwrap_or_else(|| row.address.clone()),
                            span { class: "av-pic", "aria-hidden": "true",
                                style: {
                                    let n = color_index(&row.address.to_lowercase());
                                    format!("background:var(--avatar-fill-{n});color:var(--avatar-text-{n})")
                                },
                                {initials(&row.picture_name)}
                            }
                            span { class: "av-label", "{row.label}" }
                        }
                        div { class: "av-track",
                            for (i, x) in lines.iter().enumerate() {
                                span { key: "{i}", class: "av-line", style: "left:{x}%" }
                            }
                            for (i, b) in row.blocks.iter().enumerate() {
                                span { key: "{i}", class: "blk {status_class(b.status)}", style: "left:{b.left}%;width:{b.width}%", title: "{b.tooltip}" }
                            }
                            if row.error.is_some() {
                                span { class: "av-noinfo", {text(S::Availability_NoInfo)} }
                            }
                        }
                    }
                }
                if let Some(band) = band {
                    div { class: "av-band", style: "left:{across(band.left)};width:calc((100% - var(--av-name)) * {band.width} / 100)",
                        span { class: "av-band-label", "{band.label}" }
                    }
                }
            }
            div { class: "av-legend",
                for status in LEGEND {
                    span { key: "{status:?}", class: "av-key",
                        span { class: "blk {status_class(StatusKind::of(status, false))}" }
                        {status_text(status)}
                    }
                }
            }
        }
    }
}
