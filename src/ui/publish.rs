//! Publish composer at the bottom of the window.

use eframe::egui::{self, Align, Color32, Frame, Layout, Margin, RichText, Stroke, Ui};
use rust_i18n::t;

use crate::app::MqttUiApp;
use crate::config::{MAX_PUBLISH_FAVORITES, PublishHistoryEntry, record_publish_entry};
use crate::util::{format_bytes, single_line, truncate_chars, truncate_to_width};

use super::theme::palette;
use super::widgets::badge;

pub struct PublishDraft {
    pub topic: String,
    pub payload: String,
    pub qos: u8,
    pub retain: bool,
    pub open: bool,
}

impl Default for PublishDraft {
    fn default() -> Self {
        Self {
            topic: String::new(),
            payload: "{\n  \"hello\": \"mqtt\"\n}".to_owned(),
            qos: 0,
            retain: false,
            open: true,
        }
    }
}

impl PublishDraft {
    /// Returns the draft as a persistable entry if a topic is set.
    pub(crate) fn publish_entry(&self) -> Option<PublishHistoryEntry> {
        if self.topic.trim().is_empty() {
            return None;
        }
        Some(PublishHistoryEntry {
            topic: self.topic.clone(),
            payload: self.payload.clone(),
            qos: self.qos,
            retain: self.retain,
        })
    }
}

impl MqttUiApp {
    pub(crate) fn show_publish_panel(&mut self, ui: &mut Ui) {
        let pal = palette(ui.visuals().dark_mode);
        let connected = self.connected_target();
        let target_name = connected.and_then(|id| {
            self.config
                .profiles
                .iter()
                .find(|profile| profile.id == id)
                .map(|profile| profile.display_name().to_owned())
        });
        let open = self.publish.open;
        let mut do_publish = false;

        // A separate id for the collapsed state keeps the stored height of the
        // expanded panel intact when it is toggled closed.
        let panel_id = if open {
            "publish-panel"
        } else {
            "publish-panel-collapsed"
        };
        let mut panel = egui::Panel::bottom(panel_id).frame(
            Frame::new()
                .fill(pal.panel)
                .stroke(Stroke::new(1.0, pal.border))
                .inner_margin(Margin::symmetric(14, 8)),
        );
        panel = if open {
            panel
                .resizable(true)
                .default_size(255.0)
                .min_size(175.0)
                .max_size(560.0)
        } else {
            panel.exact_size(44.0)
        };

        panel.show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if open { "▾" } else { "▸" })
                                .size(12.0)
                                .color(pal.muted),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    self.publish.open = !open;
                    self.config.settings.publish_open = self.publish.open;
                    self.config_dirty = true;
                }
                ui.label(
                    RichText::new(t!("publish.title").to_string())
                        .size(13.5)
                        .strong()
                        .color(pal.text),
                );

                if let Some(name) = &target_name {
                    badge(ui, &format!("→ {name}"), pal.success);
                } else {
                    badge(ui, &t!("common.no_connection"), pal.danger);
                }

                if !open && !self.publish.topic.trim().is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "{}  ·  {}",
                            truncate_chars(&self.publish.topic, 50),
                            format_bytes(self.publish.payload.len() as u64)
                        ))
                        .monospace()
                        .size(10.5)
                        .color(pal.muted),
                    );
                }
            });

            if !open {
                return;
            }

            ui.separator();

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(t!("publish.topic").to_string())
                        .size(10.5)
                        .color(pal.muted),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.publish.topic)
                        .hint_text(t!("publish.topic_hint"))
                        .desired_width((ui.available_width() - 44.0).max(120.0)),
                );
                if ui
                    .add_enabled(
                        !self.publish.topic.trim().is_empty(),
                        egui::Button::new(RichText::new("★").size(15.0))
                            .min_size(egui::vec2(30.0, 0.0)),
                    )
                    .on_hover_text(t!("publish.add_favorite_tooltip"))
                    .clicked()
                {
                    record_publish_entry(
                        &mut self.config.publish_favorites,
                        PublishHistoryEntry {
                            topic: self.publish.topic.clone(),
                            payload: self.publish.payload.clone(),
                            qos: self.publish.qos,
                            retain: self.publish.retain,
                        },
                        MAX_PUBLISH_FAVORITES,
                    );
                    self.config_dirty = true;
                }
            });

            ui.add_space(3.0);
            let lint_color = pal.danger;
            let mut payload_layouter = |ui: &Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
                let font_id = egui::TextStyle::Monospace.resolve(ui.style());
                let text_color = ui.visuals().text_color();
                let line_height = ui.fonts_mut(|fonts| fonts.row_height(&font_id))
                    + ui.spacing().extra_text_line_spacing;
                let format = egui::TextFormat {
                    font_id,
                    color: text_color,
                    line_height: Some(line_height),
                    ..Default::default()
                };
                let text = text.as_str();
                let mut job = egui::text::LayoutJob::default();
                match json_error_span(text) {
                    Some((start, end)) => {
                        let mut error_format = format.clone();
                        error_format.underline = Stroke::new(2.0, lint_color);
                        job.append(&text[..start], 0.0, format.clone());
                        job.append(&text[start..end], 0.0, error_format);
                        job.append(&text[end..], 0.0, format);
                    }
                    None => job.append(text, 0.0, format),
                }
                job.keep_trailing_whitespace = true;
                job.wrap.max_width = wrap_width;
                job.halign = ui.layout().align2().x();
                ui.fonts_mut(|fonts| fonts.layout_job(job))
            };
            ui.add(
                egui::TextEdit::multiline(&mut self.publish.payload)
                    .code_editor()
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .hint_text("{ \"temperature\": 21.5 }")
                    .layouter(&mut payload_layouter),
            );

            ui.add_space(4.0);
            let payload_len = self.publish.payload.len();
            let json_valid =
                serde_json::from_str::<serde_json::Value>(&self.publish.payload).is_ok();

            ui.horizontal(|ui| {
                // Reserve the width of a five-digit content length so the
                // following JSON/TEXT badge does not move while typing.
                let content_length = t!("publish.content_length", bytes = payload_len).to_string();
                let reserved_text = t!("publish.content_length", bytes = 99_999).to_string();
                let mut font_id = ui.style().text_styles[&egui::TextStyle::Body].clone();
                font_id.size = 10.5;
                let reserved_width = ui.ctx().fonts_mut(|fonts| {
                    fonts
                        .layout_no_wrap(reserved_text, font_id, pal.muted)
                        .size()
                        .x
                });
                ui.allocate_ui_with_layout(
                    egui::vec2(reserved_width + 4.0, ui.spacing().interact_size.y),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(RichText::new(content_length).size(10.5).color(pal.muted));
                    },
                );
                badge(
                    ui,
                    if json_valid { "JSON" } else { "TEXT" },
                    if json_valid { pal.success } else { pal.muted },
                );

                if ui
                    .add_enabled(json_valid, egui::Button::new(t!("publish.format")))
                    .on_hover_text(t!("publish.format_tooltip"))
                    .clicked()
                    && let Ok(value) =
                        serde_json::from_str::<serde_json::Value>(&self.publish.payload)
                    && let Ok(pretty) = serde_json::to_string_pretty(&value)
                {
                    self.publish.payload = pretty;
                }

                let no_entries_text = t!("publish.no_entries").to_string();
                let mut load_index = None;
                let mut delete_index = None;
                egui::ComboBox::from_id_salt("publish-history")
                    .width(150.0)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .selected_text(t!("publish.history"))
                    .show_ui(ui, |ui| {
                        (load_index, delete_index) = entry_list_actions(
                            ui,
                            "publish-history",
                            &self.config.publish_history,
                            &no_entries_text,
                        );
                    });
                if let Some(index) = delete_index
                    && index < self.config.publish_history.len()
                {
                    self.config.publish_history.remove(index);
                    self.config_dirty = true;
                }
                if let Some(index) = load_index
                    && let Some(entry) = self.config.publish_history.get(index).cloned()
                {
                    self.publish.topic = entry.topic;
                    self.publish.payload = entry.payload;
                    self.publish.qos = entry.qos;
                    self.publish.retain = entry.retain;
                }

                if ui
                    .add_enabled(
                        !self.config.publish_history.is_empty(),
                        egui::Button::new("×").small(),
                    )
                    .on_hover_text(t!("publish.clear_history_tooltip"))
                    .clicked()
                {
                    self.config.publish_history.clear();
                    self.config_dirty = true;
                }

                let mut favorite_load = None;
                let mut favorite_delete = None;
                egui::ComboBox::from_id_salt("publish-favorites")
                    .width(150.0)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .selected_text(t!("publish.favorites"))
                    .show_ui(ui, |ui| {
                        (favorite_load, favorite_delete) = entry_list_actions(
                            ui,
                            "publish-favorites",
                            &self.config.publish_favorites,
                            &no_entries_text,
                        );
                    });
                if let Some(index) = favorite_delete
                    && index < self.config.publish_favorites.len()
                {
                    self.config.publish_favorites.remove(index);
                    self.config_dirty = true;
                }
                if let Some(index) = favorite_load
                    && let Some(entry) = self.config.publish_favorites.get(index).cloned()
                {
                    self.publish.topic = entry.topic;
                    self.publish.payload = entry.payload;
                    self.publish.qos = entry.qos;
                    self.publish.retain = entry.retain;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let enabled = connected.is_some() && !self.publish.topic.trim().is_empty();
                    let button = egui::Button::new(
                        RichText::new(t!("publish.button").to_string())
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(pal.accent)
                    .stroke(Stroke::new(1.0, pal.accent))
                    .min_size(egui::vec2(130.0, 27.0));
                    if ui.add_enabled(enabled, button).clicked() {
                        do_publish = true;
                    }

                    ui.checkbox(&mut self.publish.retain, "Retain")
                        .on_hover_text(t!("publish.retain_tooltip"));

                    let mut qos = self.publish.qos;
                    egui::ComboBox::from_id_salt("publish-qos")
                        .width(78.0)
                        .selected_text(format!("QoS {qos}"))
                        .show_ui(ui, |ui| {
                            for value in 0..=2u8 {
                                ui.selectable_value(&mut qos, value, format!("QoS {value}"));
                            }
                        });
                    self.publish.qos = qos;
                });
            });
        });

        if do_publish {
            self.publish_now();
        }
    }
}

/// Renders the entries of one publish dropdown and returns the indices of the
/// entry to load and the entry to delete, if any.
fn entry_list_actions(
    ui: &mut Ui,
    id_salt: &str,
    entries: &[PublishHistoryEntry],
    no_entries: &str,
) -> (Option<usize>, Option<usize>) {
    let pal = palette(ui.visuals().dark_mode);
    // Collapse line breaks so each entry is rendered on a single line: topic
    // followed by the complete payload.
    let labels: Vec<String> = entries
        .iter()
        .map(|entry| {
            format!(
                "{} {}",
                single_line(&entry.topic),
                single_line(&entry.payload)
            )
        })
        .collect();

    let font_id = egui::TextStyle::Button.resolve(ui.style());
    let padding = 8.0;
    let spacing = ui.spacing().item_spacing.x;
    let delete_width = 24.0;
    let row_height = ui.spacing().interact_size.y.max(22.0);
    let max_label_width = labels
        .iter()
        .map(|label| text_width(ui, &font_id, label))
        .fold(0.0_f32, f32::max);
    // Keep the popup inside the window. Longer payloads are shortened with an
    // ellipsis but still loaded in full.
    let max_row_width = (ui.ctx().content_rect().width() - 80.0).max(280.0);
    let row_width = (max_label_width + 2.0 * padding + spacing + delete_width)
        .min(max_row_width)
        .max(240.0);
    let label_width = (row_width - spacing - delete_width).max(80.0);

    let mut load_index = None;
    let mut delete_index = None;
    if entries.is_empty() {
        ui.label(RichText::new(no_entries).color(pal.muted));
    }
    for (index, (entry, label)) in entries.iter().zip(labels).enumerate() {
        let retain = if entry.retain {
            t!("common.yes").to_string()
        } else {
            t!("common.no").to_string()
        };
        // Show the stored message with its original line breaks in the tooltip.
        let message = if entry.payload.is_empty() {
            t!("common.empty").to_string()
        } else {
            entry.payload.clone()
        };
        let display = truncate_to_width(&label, label_width - 2.0 * padding, |text| {
            text_width(ui, &font_id, text)
        });
        // One fixed-size row: label on the left, delete button pinned to the
        // right edge.
        let (row_rect, _) = ui.allocate_exact_size(
            egui::vec2(label_width + spacing + delete_width, row_height),
            egui::Sense::hover(),
        );
        let label_rect = egui::Rect::from_min_max(
            row_rect.min,
            egui::pos2(row_rect.right() - spacing - delete_width, row_rect.bottom()),
        );
        let delete_rect = egui::Rect::from_min_max(
            egui::pos2(row_rect.right() - delete_width, row_rect.top()),
            row_rect.max,
        );

        let load = ui
            .interact(
                label_rect,
                ui.scope_id().with((id_salt, "load", index)),
                egui::Sense::click(),
            )
            .on_hover_text(t!(
                "publish.history_tooltip",
                topic = entry.topic,
                message = message,
                qos = entry.qos,
                retain = retain
            ));
        let delete = ui
            .interact(
                delete_rect,
                ui.scope_id().with((id_salt, "delete", index)),
                egui::Sense::click(),
            )
            .on_hover_text(t!("common.delete"));
        if load.hovered() || delete.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let visuals = ui.style().interact(&load);
        ui.painter().rect(
            label_rect,
            visuals.corner_radius,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            egui::pos2(label_rect.left() + padding, label_rect.center().y),
            egui::Align2::LEFT_CENTER,
            &display,
            font_id.clone(),
            visuals.fg_stroke.color,
        );

        let delete_visuals = ui.style().interact(&delete);
        ui.painter().rect(
            delete_rect.shrink(2.0),
            delete_visuals.corner_radius,
            delete_visuals.weak_bg_fill,
            delete_visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            delete_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            font_id.clone(),
            if delete.hovered() {
                pal.danger
            } else {
                pal.muted
            },
        );

        if load.clicked() {
            load_index = Some(index);
            ui.close();
        }
        if delete.clicked() {
            delete_index = Some(index);
        }
    }

    (load_index, delete_index)
}

fn text_width(ui: &Ui, font_id: &egui::FontId, text: &str) -> f32 {
    ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(text.to_owned(), font_id.clone(), Color32::PLACEHOLDER)
            .size()
            .x
    })
}

/// Returns the byte range of the character where JSON parsing fails, or
/// `None` when the payload is valid JSON or does not look like a JSON object
/// or array.
fn json_error_span(text: &str) -> Option<(usize, usize)> {
    let first = text.trim_start();
    if !(first.starts_with('{') || first.starts_with('[')) {
        return None;
    }
    let error = serde_json::from_str::<serde_json::Value>(text).err()?;

    let mut line_start = 0;
    for _ in 1..error.line() {
        line_start += text[line_start..].find('\n')? + 1;
    }
    // serde_json reports a one-based byte column; errors at the end of the
    // input point one past the last byte.
    let mut offset = (line_start + error.column().saturating_sub(1)).min(text.len());
    while offset < text.len() && !text.is_char_boundary(offset) {
        offset += 1;
    }
    if offset >= text.len() {
        offset = text.char_indices().last().map(|(index, _)| index)?;
    }
    // Step back to a visible character if the error sits on whitespace.
    let mut start = offset;
    while text[start..]
        .chars()
        .next()
        .is_some_and(char::is_whitespace)
    {
        match text[..start].char_indices().last() {
            Some((index, _)) => start = index,
            None => return None,
        }
    }
    let end = start + text[start..].chars().next()?.len_utf8();
    Some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_drafts_with_a_topic_are_persisted() {
        let mut draft = PublishDraft::default();
        assert!(draft.publish_entry().is_none());

        draft.topic = "   ".to_owned();
        assert!(draft.publish_entry().is_none());

        draft.topic = "demo/topic".to_owned();
        draft.qos = 1;
        draft.retain = true;
        let entry = draft.publish_entry().unwrap();
        assert_eq!(entry.topic, "demo/topic");
        assert_eq!(entry.payload, draft.payload);
        assert_eq!(entry.qos, 1);
        assert!(entry.retain);
    }

    #[test]
    fn json_errors_are_located_in_the_payload() {
        assert_eq!(json_error_span("{\"a\":}"), Some((5, 6)));
        assert_eq!(json_error_span("{\"a\": 1"), Some((6, 7)));
        assert_eq!(json_error_span("{\"a\" 1}"), Some((5, 6)));
        assert_eq!(json_error_span("[1, 2,]"), Some((6, 7)));
        assert_eq!(json_error_span("{\n  \"a\": ,\n}"), Some((9, 10)));
        assert_eq!(json_error_span("{\"\u{e4}\":}"), Some((6, 7)));
        assert_eq!(json_error_span("{\"a\": 1}\n"), None);
        assert_eq!(json_error_span("hello world"), None);
        assert_eq!(json_error_span(""), None);
    }
}
