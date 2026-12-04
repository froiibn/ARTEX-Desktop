//! Native, read-only report presentation. Stored/copied/exported Markdown is
//! never rewritten. Evidence links and images do not access external resources.
use eframe::egui;
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

fn presentation(source: &str) -> (String, CommonMarkCache) {
    let mut cache = CommonMarkCache::default();
    let mut images = Vec::new();
    let mut image: Option<(usize, String)> = None;
    let mut image_depth = 0;
    // Match the syntax of the pinned viewer. In particular, do not enable
    // metadata blocks only here: that could hide links/images from this pass.
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_DEFINITION_LIST;
    for (event, range) in Parser::new_ext(source, options).into_offset_iter() {
        match event {
            Event::Start(Tag::Link { dest_url, .. }) => {
                // Intercept every parsed destination, including references and
                // autolinks, instead of letting evidence launch OS URL handlers.
                cache.add_link_hook(dest_url.to_string());
            }
            Event::Start(Tag::Image { .. }) => {
                if image_depth == 0 {
                    image = Some((range.start, String::new()));
                }
                image_depth += 1;
            }
            Event::Text(text) | Event::Code(text) if image.is_some() => {
                image.as_mut().unwrap().1.push_str(&text);
            }
            Event::End(TagEnd::Image) => {
                image_depth -= 1;
                if image_depth == 0
                    && let Some((start, alt)) = image.take()
                {
                    let literal = format!("[이미지: {}]", alt);
                    // Escaping the replacement prevents an alt label becoming a
                    // second Markdown link/image after the viewer parses it.
                    let escaped = literal
                        .chars()
                        .flat_map(|c| {
                            if "\\`*_{}[]<>()!#+-.|~".contains(c) {
                                vec!['\\', c]
                            } else {
                                vec![c]
                            }
                        })
                        .collect::<String>();
                    images.push((start..range.end, escaped));
                }
            }
            _ => {}
        }
    }
    let mut display = source.to_owned();
    for (range, alt) in images.into_iter().rev() {
        display.replace_range(range, &alt);
    }
    (display, cache)
}

pub(crate) fn show(ui: &mut egui::Ui, source: &str) {
    let (display, mut cache) = presentation(source);
    // Image/file/HTTP features are disabled in Cargo as a second boundary.
    // Default HTML handling is literal text; never install an HTML renderer.
    let width = ui.available_width();
    // Wide tables keep a local horizontal scrollbar instead of widening the
    // finding inspector or the parent page. Paragraphs keep the viewport width.
    egui::ScrollArea::horizontal()
        .id_salt(ui.id().with("report-markdown-x"))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_width(width);
            CommonMarkViewer::new()
                .explicit_image_uri_scheme(true)
                .show(ui, &mut cache, &display);
        });
}

pub(crate) fn report(ui: &mut egui::Ui, source: &str) {
    if ui.button("Markdown 복사").clicked() {
        ui.ctx().copy_text(source.to_owned());
    }
    show(ui, source);
    ui.collapsing("Markdown 원문", |ui| {
        ui.add(
            egui::Label::new(egui::RichText::new(source).monospace())
                .selectable(true)
                .wrap(),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renders_markdown_styles_tables_and_fences_without_rewriting_the_source() {
        let source = "# 확인 결과\n\n**중요** 및 `sample`\n\n- 첫째\n- 둘째\n\n| 항목 | 결과 |\n|---|---|\n| HTTPS | 확인 |\n\n````text\n## 증거 원문\n```\n````\n";
        let saved = source.to_owned();
        let ctx = egui::Context::default();
        crate::app::configure(&ctx);
        let mut output = None;
        for _ in 0..3 {
            output = Some(ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(700.0, 900.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| show(ui, source));
                },
            ));
        }
        let painted = output
            .unwrap()
            .shapes
            .into_iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = s.shape {
                    Some(t.galley.text().to_owned())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        let text = painted.join("\n");
        for expected in [
            "확인 결과",
            "중요",
            "sample",
            "첫째",
            "둘째",
            "HTTPS",
            "## 증거 원문",
        ] {
            assert!(
                text.contains(expected),
                "Missing rendered content: {expected}: {painted:?}"
            );
        }
        assert!(
            !text.contains("**중요**")
                && !text.contains("| HTTPS |")
                && !painted.contains(&"# 확인 결과".into())
        );
        assert_eq!(source, saved);
    }
    #[test]
    fn links_are_intercepted_and_nested_images_cannot_load_resources_or_inject_markup() {
        let source = "---\nkey: ![front](file:///header)\n[meta](file:///open)\n---\n\n[증거](javascript:alert) ![outer ![inner](file:///private)](https://remote/image) ![\\[link\\]\\(https://invalid\\)](file:///other)\n\n<img src=\"https://remote/html\">";
        let (display, cache) = presentation(source);
        assert!(cache.get_link_hook("javascript:alert").is_some());
        assert!(cache.get_link_hook("file:///open").is_some());
        assert!(!display.contains("file:///header"));
        assert!(
            !Parser::new_ext(&display, Options::all())
                .any(|e| matches!(e, Event::Start(Tag::Image { .. })))
        );
        assert!(!display.contains("file:///private") && !display.contains("https://remote/image"));
        assert!(
            display.contains("<img src=\"https://remote/html\">"),
            "HTML remains literal evidence"
        );
    }
    #[test]
    fn finding_details_show_the_report_as_markdown_instead_of_a_metadata_string() {
        let mut data = artex_core::default_data("findings").unwrap();
        data["report"] = artex_core::body(
            "# FINDING_RENDERED\n\n**IMPORTANT_RENDERED**\n\n| Key | Value |\n|---|---|\n| Host | saved | ",
        );
        let record = artex_core::Record {
            header: artex_core::Header {
                id: artex_core::new_id("finding"),
                collection: "findings".into(),
                version: "1".into(),
                commit_seq: "1".into(),
                created_at: artex_core::now(),
                updated_at: artex_core::now(),
                legacy_key: serde_json::Value::Null,
            },
            data,
        };
        let before = record.clone();
        let ctx = egui::Context::default();
        crate::app::configure(&ctx);
        let mut output = None;
        for _ in 0..3 {
            output = Some(ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| crate::panes::details(ui, &record));
            }));
        }
        let labels = output
            .unwrap()
            .shapes
            .into_iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = s.shape {
                    Some(t.galley.text().to_owned())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        let text = labels.join("\n");
        assert!(text.contains("FINDING_RENDERED") && text.contains("IMPORTANT_RENDERED"));
        assert!(!text.contains("# FINDING_RENDERED") && !text.contains("**IMPORTANT_RENDERED**"));
        assert_eq!(record, before);
    }
}
