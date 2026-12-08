//! Neutral desktop tokens shared by every native pane, including the embedded
//! fonts: `fonts()` is the app's base definition and `apply` adds the title weight.
//! All symbols below are drawn shapes, independent of pictogram font coverage.
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Frame, InnerResponse, Margin, Painter, Rect,
    Response, Sense, Shape, Stroke, StrokeKind, Style, TextStyle, Theme, Ui, Vec2,
};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub window: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub border: Color32,
    /// Outline of editable controls (inputs, outlined buttons). Stronger than
    /// `border`, which only separates passive regions and cards.
    pub control: Color32,
    /// Fill of text inputs: a well darker than every surface it can sit on.
    pub input: Color32,
    /// Idle scroll handle. Text-colored handles outweighed the content.
    pub scroll: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub selection_text: Color32,
    pub primary: Color32,
    pub primary_text: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub success: Color32,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            // Approved dark-gray concept: structural colors are achromatic;
            // only semantic success/warning/error carry hue. Primary actions
            // have their own fill/text so selected rows retain white text.
            // Lightness steps: input 26 < panel 29 < window 36 < surface 50.
            // Cards and wells must stay distinguishable from the window without
            // relying on their 1px outline alone.
            window: Color32::from_gray(36),
            panel: Color32::from_gray(29),
            surface: Color32::from_gray(50),
            text: Color32::from_rgb(238, 238, 236),
            muted: Color32::from_gray(168),
            border: Color32::from_gray(65),
            control: Color32::from_gray(84),
            input: Color32::from_gray(26),
            scroll: Color32::from_gray(84),
            accent: Color32::from_gray(222),
            selection: Color32::from_gray(70),
            selection_text: Color32::from_rgb(238, 238, 236),
            primary: Color32::from_rgb(222, 222, 219),
            primary_text: Color32::from_gray(32),
            warning: Color32::from_rgb(237, 189, 105),
            error: Color32::from_rgb(249, 139, 139),
            success: Color32::from_rgb(122, 198, 151),
        }
    } else {
        Palette {
            window: Color32::from_rgb(245, 247, 250),
            panel: Color32::from_rgb(235, 240, 246),
            surface: Color32::from_rgb(255, 255, 255),
            text: Color32::from_rgb(32, 41, 54),
            muted: Color32::from_rgb(82, 96, 114),
            border: Color32::from_rgb(187, 198, 214),
            control: Color32::from_rgb(146, 160, 180),
            input: Color32::WHITE,
            scroll: Color32::from_rgb(176, 187, 203),
            accent: Color32::from_rgb(31, 91, 163),
            selection: Color32::from_rgb(36, 94, 167),
            selection_text: Color32::WHITE,
            primary: Color32::from_rgb(36, 94, 167),
            primary_text: Color32::WHITE,
            warning: Color32::from_rgb(135, 78, 10),
            error: Color32::from_rgb(179, 42, 42),
            success: Color32::from_rgb(30, 105, 58),
        }
    }
}

// Type scale in logical points. Body/Button/Small stay in `configure`; these
// are the only title sizes, so screens cannot drift into one-off values.
/// Title of the screen's subject: project, target.
pub const TEXT_PAGE: f32 = 26.0;
/// Title of a document inside a page, such as a published report.
pub const TEXT_TITLE: f32 = 22.0;
/// `TextStyle::Heading`: legacy screen headings and the chat title.
pub const TEXT_HEADING: f32 = 20.0;
/// Card, list and report-section headers.
pub const TEXT_SECTION: f32 = 18.0;
/// Summary counters.
pub const TEXT_STAT: f32 = 24.0;

/// Named family holding the weight-600 face. egui cannot synthesize weight and
/// `RichText::strong` only recolors, so titles need a real second face.
const STRONG_FAMILY: &str = "artex-strong";
const STRONG_FACE: &str = "korean-strong";

fn strong_family() -> FontFamily {
    FontFamily::Name(STRONG_FAMILY.into())
}

/// Base font definitions of the app: Korean coverage first in the proportional
/// family and as a monospace fallback. The strong family lists the same
/// fallbacks, so symbols and emoji in a title resolve as they do in body
/// text; `apply` puts the weight-600 face in front of them.
pub fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "korean".into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansKR-Regular.ttf"))
            .into(),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "korean".into());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .push("korean".into());
    let fallbacks = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.insert(strong_family(), fallbacks);
    fonts
}

/// Title text in the weight-600 face. A context that never ran `apply` has no
/// such family and egui panics on an unbound name, so those fall back to the
/// regular face instead of failing to draw.
pub fn strong_text(ui: &Ui, text: impl Into<String>, size: f32) -> egui::RichText {
    let family = strong_family();
    let bound = ui.fonts(|fonts| fonts.definitions().families.contains_key(&family));
    egui::RichText::new(text)
        .font(FontId::new(
            size,
            if bound { family } else { FontFamily::Proportional },
        ))
        .strong()
}

/// Emphasis in the weight-600 face at the text's own size and color.
/// `RichText::strong` alone only switches to `strong_text_color`, which equals
/// the body color in both palettes, so emphasized labels looked like body text.
pub fn strong(ui: &Ui, text: impl Into<egui::RichText>) -> egui::RichText {
    let family = strong_family();
    let text = text.into().strong();
    if ui.fonts(|fonts| fonts.definitions().families.contains_key(&family)) {
        text.family(family)
    } else {
        text
    }
}

/// Drop-in for `Ui::strong` with a visible weight difference.
pub fn strong_label(ui: &mut Ui, text: impl Into<egui::RichText>) -> Response {
    let text = strong(ui, text);
    ui.label(text)
}

/// Field caption above a value: small and muted, so the value below it is
/// what the eye lands on.
pub fn caption(ui: &mut Ui, text: impl Into<String>) -> Response {
    let color = muted(ui);
    ui.label(egui::RichText::new(text).small().color(color))
}

/// Read-only field on one line: muted label in a fixed column, value beside
/// it. The fixed column lines consecutive rows up; values wrap inside the pane.
pub fn key_value(ui: &mut Ui, label: &str, value: impl Into<egui::WidgetText>) {
    const LABEL: f32 = 112.0;
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(LABEL, 0.0),
            egui::Layout::left_to_right(egui::Align::Min),
            |ui| {
                ui.set_min_width(LABEL);
                ui.weak(label);
            },
        );
        ui.add(egui::Label::new(value).wrap());
    });
}

/// Counters in equal cells that wrap onto further rows in a narrow pane.
pub fn stat_row(ui: &mut Ui, stats: &[(&str, String)]) {
    const CELL: f32 = 148.0;
    // Explicit rows: a wrapping layout centers each cell on the growing row
    // height, which staggers the cells instead of aligning their tops.
    let gap = ui.spacing().item_spacing.x;
    let per_row = (((ui.available_width() + gap) / (CELL + gap)).floor() as usize).clamp(1, stats.len().max(1));
    for row in stats.chunks(per_row) {
        ui.horizontal_top(|ui| {
            for (label, value) in row {
                ui.allocate_ui_with_layout(
                    egui::vec2(CELL, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(CELL);
                        ui.weak(*label);
                        ui.label(strong_text(ui, value.as_str(), TEXT_STAT));
                    },
                );
            }
        });
    }
}

/// Single-line input as tall as the buttons and combo boxes beside it. egui's
/// default 2px vertical margin left inputs about 8px shorter than a button in
/// the same row. Presentation only: buffer, id and events stay the caller's.
pub fn line_edit<'t>(ui: &Ui, text: &'t mut dyn egui::TextBuffer) -> egui::TextEdit<'t> {
    let pad = ((ui.spacing().interact_size.y - ui.text_style_height(&TextStyle::Body)) / 2.0)
        .floor()
        .max(2.0);
    egui::TextEdit::singleline(text).margin(egui::vec2(LINE_EDIT_MARGIN_X, pad))
}
/// Side margin of [`line_edit`]. A caller that sizes the input to share a row
/// with another control subtracts it twice from the width it asks for.
pub const LINE_EDIT_MARGIN_X: f32 = 8.0;

/// Placeholder for a pane with nothing selected or nothing to list: centered
/// in the pane width and set down from the top edge, so an empty pane does not
/// read as a stray line of body text. `title` keeps the caller's exact wording.
pub fn empty_state(ui: &mut Ui, icon: Icon, title: &str, hint: &str) {
    let muted = muted(ui);
    // Bounded: inside a scroll area the available height can be the whole
    // viewport, and the message must stay near the top third.
    ui.add_space((ui.available_height() * 0.22).clamp(16.0, 120.0));
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
        paint_icon(ui.painter(), rect, icon, muted.gamma_multiply(0.7));
        ui.add_space(4.0);
        ui.label(title);
        if !hint.is_empty() {
            ui.label(egui::RichText::new(hint).small().color(muted));
        }
    });
}

/// Configure both egui themes, so system-theme changes remain consistent.
/// Does not replace FontDefinitions, pixels-per-point, or renderer options;
/// it only adds the title face that `TextStyle::Heading` refers to.
pub fn apply(ctx: &egui::Context) {
    // Queued once per face name and bound at the next pass. Owning it here
    // keeps the Heading style valid in every context that applied this theme,
    // whether or not the caller installed `fonts()`.
    ctx.add_font(egui::epaint::text::FontInsert::new(
        STRONG_FACE,
        egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansKR-SemiBold.ttf")),
        vec![egui::epaint::text::InsertFontFamily {
            family: strong_family(),
            priority: egui::epaint::text::FontPriority::Highest,
        }],
    ));
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |style| configure(style, theme == Theme::Dark));
    }
}

fn configure(style: &mut Style, dark: bool) {
    let p = palette(dark);
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(p.muted);
    visuals.panel_fill = p.panel;
    visuals.window_fill = p.window;
    // egui paints the scroll track with extreme_bg_color. Keep it between the
    // panel and window fills so only the handle reads as a control.
    visuals.extreme_bg_color = if dark {
        Color32::from_gray(32)
    } else {
        Color32::from_rgb(238, 242, 248)
    };
    visuals.text_edit_bg_color = Some(p.input);
    visuals.faint_bg_color = if dark {
        p.surface
    } else {
        Color32::from_rgb(239, 244, 250)
    };
    visuals.code_bg_color = visuals.faint_bg_color;
    visuals.hyperlink_color = p.accent;
    visuals.warn_fg_color = p.warning;
    visuals.error_fg_color = p.error;
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 5],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 72 } else { 28 }),
    };
    visuals.text_cursor.stroke = Stroke::new(1.5_f32, p.accent);
    visuals.interact_cursor = None;
    visuals.collapsing_header_frame = false;
    visuals.indent_has_left_vline = true;
    visuals.disabled_alpha = 0.48;
    let hover = if dark {
        // Must remain visibly lighter than `surface` for buttons on cards.
        Color32::from_gray(62)
    } else {
        Color32::from_rgb(217, 232, 251)
    };
    // Selection text and input focus share egui's stroke. Keep it readable
    // on selected rows; primary actions have separate fill/foreground tokens.
    visuals.selection.bg_fill = if dark { p.selection } else { hover };
    visuals.selection.stroke = Stroke::new(1.5_f32, p.accent);
    for (widget, fill, border, text) in [
        (
            &mut visuals.widgets.noninteractive,
            p.panel,
            p.border,
            p.text,
        ),
        (&mut visuals.widgets.inactive, p.panel, p.border, p.text),
        (&mut visuals.widgets.hovered, hover, p.accent, p.text),
        // strong_text_color() also reads this foreground. Ordinary active
        // widgets must stay readable on neutral surfaces; selected widgets
        // obtain their selection treatment from visuals.selection instead.
        (&mut visuals.widgets.active, hover, p.accent, p.text),
        (&mut visuals.widgets.open, hover, p.accent, p.text),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0_f32, border);
        widget.fg_stroke = Stroke::new(1.0_f32, text);
        widget.corner_radius = CornerRadius::same(8);
        widget.expansion = 0.0;
    }
    // The hierarchy comes from surfaces and spacing. Only actual interaction
    // draws an accent outline; idle controls no longer repeat a box per widget.
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border.gamma_multiply(0.4));
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.accent);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
    // Scroll handles read bg_fill once foreground_color is off (below). Buttons
    // and combo boxes paint weak_bg_fill, so their idle look is unchanged;
    // checkboxes set their own fill in outlined_checkbox.
    visuals.widgets.inactive.bg_fill = p.scroll;
    visuals.widgets.hovered.bg_fill = mix(p.scroll, p.text, 0.25);
    visuals.widgets.active.bg_fill = mix(p.scroll, p.text, 0.4);
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(10.0, 9.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size = egui::vec2(32.0, 32.0);
    style.spacing.window_margin = Margin::same(16);
    style.spacing.menu_margin = Margin::symmetric(10, 8);
    style.spacing.icon_width = 16.0;
    style.spacing.icon_width_inner = 10.0;
    style.spacing.icon_spacing = 6.0;
    style.spacing.indent = 18.0;
    // Solid (non-floating) bars keep the allocated content width unchanged;
    // only the handle's weight is reduced.
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.handle_min_length = 28.0;
    style.spacing.scroll.foreground_color = false;
    style.spacing.scroll.floating = false;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(TEXT_HEADING, strong_family()),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(13.0, FontFamily::Monospace),
    );
}

/// Opaque blend of two palette colors; `t` is the share of `tint`.
fn mix(base: Color32, tint: Color32, t: f32) -> Color32 {
    let channel = |a: u8, b: u8| (f32::from(a) * (1.0 - t) + f32::from(b) * t).round() as u8;
    Color32::from_rgb(
        channel(base.r(), tint.r()),
        channel(base.g(), tint.g()),
        channel(base.b(), tint.b()),
    )
}

pub fn accent(ui: &Ui) -> Color32 {
    palette(ui.visuals().dark_mode).accent
}
pub fn muted(ui: &Ui) -> Color32 {
    palette(ui.visuals().dark_mode).muted
}

// Logical-pixel geometry from the approved 16:10 desktop reference. These
// values describe presentation only, never data limits or execution budgets.
pub const REFERENCE_SIDEBAR: f32 = 246.0;
pub const REFERENCE_LIST: f32 = 280.0;
pub const REFERENCE_PADDING: i8 = 24;
pub const REFERENCE_ROW: f32 = 34.0;
pub fn reference_content(ui: &mut Ui) {
    let p=palette(ui.visuals().dark_mode);
    let style = ui.style_mut();
    style.visuals.widgets.inactive.weak_bg_fill=p.surface;
    // TextEdit, ComboBox and Button all read this stroke. The control token
    // keeps input wells and outlined buttons legible on cards, where the
    // passive `border` nearly matched the surface.
    style.visuals.widgets.inactive.bg_stroke=Stroke::new(1.0_f32,p.control);
    style.text_styles.insert(TextStyle::Body, FontId::proportional(15.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(15.0));
    style.spacing.item_spacing = egui::vec2(12.0, 8.0);
    style.spacing.interact_size.y = 34.0;
}
/// Heading and trailing actions share a row, matching the reference panels.
pub fn panel_header<R>(ui: &mut Ui, title: &str, icon: Icon, actions: impl FnOnce(&mut Ui) -> R) -> R {
    let result = ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        paint_icon(ui.painter(), rect.shrink(1.0), icon, accent(ui));
        ui.label(strong_text(ui, title, TEXT_SECTION));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions).inner
    }).inner;
    ui.add_space(10.0);
    result
}
pub fn outlined_input(ui: &mut Ui, text: &mut String, hint: &str) -> Response {
    let p = palette(ui.visuals().dark_mode);
    ui.scope(|ui| {
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.control);
        ui.add(egui::TextEdit::singleline(text).hint_text(hint)
            .margin(egui::vec2(10.0, 8.0)).desired_width(f32::INFINITY))
    }).inner
}

/// One shared label/input geometry keeps forms readable without forcing a wide window.
pub fn field_row<R>(ui: &mut Ui, label: &str, contents: impl FnOnce(&mut Ui) -> R) -> R {
    field_row_hint(ui, label, None, contents)
}
/// `field_row` whose label shows `hint` on hover. Schema-driven forms pass the
/// stored field key here when the label is a display name, so the name used by
/// records and contracts stays reachable. Layout is identical to `field_row`.
pub fn field_row_hint<R>(
    ui: &mut Ui,
    label: &str,
    hint: Option<&str>,
    contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let hinted = |response: Response| {
        if let Some(hint) = hint {
            response.on_hover_text(hint);
        }
    };
    let width = ui.available_width().max(1.0);
    if width < 360.0 {
        ui.vertical(|ui| {
            ui.set_width(width);
            if !label.is_empty() {
                hinted(ui.label(label));
            }
            contents(ui)
        })
        .inner
    } else {
        let label_width = (width * 0.27).clamp(100.0, 156.0);
        ui.horizontal(|ui| {
            // Same reserved column as before, but labels start at its left
            // edge: centered labels gave every row a different start position.
            ui.allocate_ui_with_layout(
                egui::vec2(label_width, 28.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_size(egui::vec2(label_width, 28.0));
                    hinted(ui.add(egui::Label::new(label).wrap()));
                },
            );
            ui.vertical(|ui| {
                ui.set_width((width - label_width - ui.spacing().item_spacing.x).max(1.0));
                contents(ui)
            })
            .inner
        })
        .inner
    }
}

/// Toolbars wrap naturally; unlike shrink-to-content child layouts they own the pane width.
pub fn toolbar<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    toolbar_frame(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(contents).inner
    })
}
pub fn text_field(ui: &mut Ui, label: &str, value: &mut String) -> Response {
    field_row(ui, label, |ui| {
        ui.add(line_edit(ui, value).desired_width(f32::INFINITY))
    })
}

pub fn toolbar_frame(style: &Style) -> Frame {
    Frame::new()
        .fill(style.visuals.panel_fill)
        .inner_margin(Margin::symmetric(14, 7))
}
pub fn status_frame(style: &Style) -> Frame {
    Frame::new()
        .fill(style.visuals.panel_fill)
        .inner_margin(Margin::symmetric(14, 6))
}
pub fn surface_frame(style: &Style) -> Frame {
    Frame::new()
        .fill(palette(style.visuals.dark_mode).surface)
        .corner_radius(10)
        .inner_margin(16)
        .stroke(Stroke::new(1.0_f32, palette(style.visuals.dark_mode).border))
}
#[cfg(test)]
pub fn surface<R>(
    ui: &mut Ui,
    title: &str,
    contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    group(ui, title, contents)
}
pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    let p = palette(ui.visuals().dark_mode);
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for visual in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            visual.bg_fill = p.primary;
            visual.weak_bg_fill = p.primary;
            visual.fg_stroke = Stroke::new(1.0_f32, p.primary_text);
            visual.bg_stroke = Stroke::NONE;
        }
        widgets.hovered.bg_fill = p.primary.gamma_multiply(1.08);
        widgets.hovered.weak_bg_fill = widgets.hovered.bg_fill;
        widgets.active.bg_stroke = Stroke::new(1.5_f32, p.primary_text);
        ui.add(egui::Button::new(label))
    })
    .inner
}
/// Keep list selection discoverable without framing every idle control.
pub fn list_checkbox(ui: &mut Ui, checked: &mut bool) -> Response {
    outlined_checkbox(ui, checked, None)
}
/// Option labels must remain clickable while their idle checkbox stays visible.
/// Every labeled option goes through here: the stock `ui.checkbox` inherits the
/// frameless 8px-radius button visuals and renders an unchecked box as a faint
/// disc that reads as a radio button.
pub fn labeled_checkbox(
    ui: &mut Ui,
    checked: &mut bool,
    label: impl Into<egui::WidgetText>,
) -> Response {
    outlined_checkbox(ui, checked, Some(label.into()))
}
/// Widget form of `labeled_checkbox`, for `Ui::add_enabled` and similar call
/// sites that take a widget value instead of calling into the `Ui`.
pub fn checkbox<'a>(
    checked: &'a mut bool,
    label: impl Into<egui::WidgetText>,
) -> impl egui::Widget + 'a {
    let label = label.into();
    move |ui: &mut Ui| outlined_checkbox(ui, checked, Some(label))
}
fn outlined_checkbox(ui: &mut Ui, checked: &mut bool, label: Option<egui::WidgetText>) -> Response {
    let p = palette(ui.visuals().dark_mode);
    ui.scope(|ui| {
        // egui paints an unchecked checkbox solely from bg_fill/bg_stroke.
        // Our frameless idle widgets share the panel fill, so their checkbox
        // disappeared until hover. Scope this outline to the selection control
        // instead of restoring boxes to buttons, panels and other widgets.
        let widgets = &mut ui.visuals_mut().widgets;
        for visual in [&mut widgets.inactive, &mut widgets.noninteractive] {
            visual.bg_fill = p.surface;
            visual.bg_stroke = Stroke::new(1.25_f32, p.muted);
            visual.corner_radius = CornerRadius::same(3);
        }
        for visual in [&mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
            // The global hovered/active bg_fill belongs to scroll handles.
            visual.bg_fill = p.surface;
            visual.bg_stroke = Stroke::new(1.5_f32, p.accent);
            visual.corner_radius = CornerRadius::same(3);
        }
        if *checked {
            for visual in [
                &mut widgets.inactive,
                &mut widgets.noninteractive,
                &mut widgets.hovered,
                &mut widgets.active,
                &mut widgets.open,
            ] {
                visual.bg_fill = p.selection;
                visual.fg_stroke = Stroke::new(1.5_f32, p.selection_text);
            }
        }
        ui.add(match label {
            Some(label) => egui::Checkbox::new(checked,label),
            None => egui::Checkbox::without_text(checked),
        })
    })
    .inner
}
pub fn secondary_button(ui: &mut Ui, label: &str) -> Response {
    let p = palette(ui.visuals().dark_mode);
    ui.add(
        egui::Button::new(label)
            .frame(true)
            .fill(p.surface)
            .stroke(Stroke::new(1.0_f32, p.control))
            .corner_radius(8),
    )
}

#[cfg(test)]
#[path = "theme_checkbox_tests.rs"]
mod checkbox_tests;
#[cfg(test)]
pub fn quiet_button(ui: &mut Ui, label: &str) -> Response {
    ui.scope(|ui| {
        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        ui.add(egui::Button::new(label))
    })
    .inner
}
#[derive(Clone, Copy, Debug)]
pub enum BadgeTone {
    Neutral,
    Info,
    Success,
    Warning,
    Error,
}
pub fn badge(ui: &mut Ui, label: &str, tone: BadgeTone) -> Response {
    let p = palette(ui.visuals().dark_mode);
    let color = match tone {
        BadgeTone::Neutral => p.muted,
        BadgeTone::Info => p.accent,
        BadgeTone::Success => p.success,
        BadgeTone::Warning => p.warning,
        BadgeTone::Error => p.error,
    };
    let mix = |base: u8, tint: u8| (f32::from(base) * 0.87 + f32::from(tint) * 0.13).round() as u8;
    let fill = Color32::from_rgb(
        mix(p.panel.r(), color.r()),
        mix(p.panel.g(), color.g()),
        mix(p.panel.b(), color.b()),
    );
    Frame::new()
        .fill(fill)
        .corner_radius(9)
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(label).small().color(color))
        })
        .inner
}
pub fn group<R>(ui: &mut Ui, title: &str, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    surface_frame(ui.style()).show(ui, |ui| {
        if !title.is_empty() {
            strong_label(ui, title);
            ui.add_space(7.0);
        }
        contents(ui)
    })
}
pub fn tab(ui: &mut Ui, label: &str, selected: bool) -> Response {
    // Unselected tabs recede, so the 2px underline is not the only cue.
    let text = egui::RichText::new(label);
    let text = if selected { text } else { text.color(muted(ui)) };
    let response = ui.add(egui::Button::new(text).selected(selected).frame(false));
    if selected {
        let rect = response.rect;
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(2.0_f32, accent(ui)),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_widgets_and_selected_input_text_remain_readable_in_both_themes() {
        for theme in [Theme::Light, Theme::Dark] {
            let ctx = egui::Context::default();
            ctx.set_theme(theme);
            apply(&ctx);
            let mut draft = "Retained selection".to_owned();
            let mut input_rect = Rect::NOTHING;
            let mut selected_rect = Rect::NOTHING;
            for pass in 0..2 {
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(640.0, 480.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            selected_rect = ui.selectable_label(true, "Selected item").rect;
                            let mut edit = egui::TextEdit::singleline(&mut draft)
                                .id_salt("contrast-selected-input")
                                .show(ui);
                            input_rect = edit.response.rect;
                            if pass == 0 {
                                edit.response.request_focus();
                                edit.state.cursor.set_char_range(Some(
                                    egui::text::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        egui::text::CCursor::new(draft.chars().count()),
                                    ),
                                ));
                                edit.state.store(ctx, edit.response.id);
                            } else {
                                assert!(edit.response.has_focus());
                                assert!(edit.cursor_range.is_some_and(|range| !range.is_empty()));
                            }
                        });
                    },
                );
                if pass == 1 {
                    assert!(
                        output.shapes.iter().any(|clipped| {
                            matches!(&clipped.shape, Shape::Rect(rect)
                                if rect.fill == ctx.style().visuals.selection.bg_fill
                                    && selected_rect.intersects(rect.rect))
                        }),
                        "{theme:?}: selected widget did not paint its selection"
                    );
                    assert_rendered_text_contrast(&ctx, &output, "Selected item");
                    // TextEdit inserts selection triangles into the galley,
                    // not a separate Rect shape. Check those actual triangles
                    // and recolored glyph vertices on their real background.
                    let text = output
                        .shapes
                        .iter()
                        .find_map(|clipped| match &clipped.shape {
                            Shape::Text(text) if text.galley.text() == "Retained selection" => {
                                Some(text)
                            }
                            _ => None,
                        })
                        .expect("selected input produced no text shape");
                    let mut selected_glyphs = 0;
                    for row in &text.galley.rows {
                        let visuals = &row.row.visuals;
                        let mesh = &visuals.mesh;
                        let triangles =
                            &mesh.indices[visuals.glyph_index_start..visuals.glyph_index_start + 6];
                        assert!(
                            triangles.iter().all(|index| !visuals
                                .glyph_vertex_range
                                .contains(&(*index as usize))),
                            "selection background triangles were not painted before glyphs"
                        );
                        let fill = mesh.vertices[triangles[0] as usize].color;
                        assert!(
                            triangles
                                .iter()
                                .all(|index| mesh.vertices[*index as usize].color == fill)
                        );
                        for vertex in &mesh.vertices[visuals.glyph_vertex_range.clone()] {
                            let foreground = luminance(vertex.color);
                            let background = luminance(fill);
                            let ratio = (foreground.max(background) + 0.05)
                                / (foreground.min(background) + 0.05);
                            assert!(
                                ratio >= 4.5,
                                "{theme:?}: selected input glyph contrast {ratio:.2}"
                            );
                            selected_glyphs += 1;
                        }
                    }
                    assert!(selected_glyphs > 0);
                    assert!(input_rect.is_positive());
                }
            }
            assert_eq!(draft, "Retained selection");
        }
    }

    #[test]
    fn soft_surfaces_keep_keyboard_focus_visible_and_action_badge_text_readable() {
        for theme in [Theme::Light, Theme::Dark] {
            let ctx = egui::Context::default();
            ctx.set_theme(theme);
            apply(&ctx);
            let mut draft = "Retained input".to_owned();
            let mut input_rect = Rect::NOTHING;
            let mut focused = false;
            for pass in 0..2 {
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(640.0, 480.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            surface(ui, "Editor", |ui| {
                                let response = ui.add(
                                    egui::TextEdit::singleline(&mut draft)
                                        .id_salt("soft-focus-input"),
                                );
                                input_rect = response.rect;
                                focused = response.has_focus();
                                if pass == 0 {
                                    response.request_focus();
                                }
                                ui.horizontal(|ui| {
                                    let _ = primary_button(ui, "Send");
                                    let _ = quiet_button(ui, "Cancel");
                                    badge(ui, "Complete", BadgeTone::Success);
                                    badge(ui, "Idle", BadgeTone::Neutral);
                                    badge(ui, "Active", BadgeTone::Info);
                                    badge(ui, "Waiting", BadgeTone::Warning);
                                    badge(ui, "Failed", BadgeTone::Error);
                                });
                            });
                        });
                    },
                );
                if pass == 1 {
                    assert!(focused, "{theme:?}: keyboard focus was lost");
                    assert!(
                        output.shapes.iter().any(|clipped| {
                            if let Shape::Rect(rect) = &clipped.shape {
                                let outside = luminance(ctx.style().visuals.window_fill);
                                let ring = luminance(rect.stroke.color);
                                rect.rect.contains(input_rect.center())
                                    && rect.stroke.width >= 1.5
                                    && (outside.max(ring) + 0.05) / (outside.min(ring) + 0.05)
                                        >= 3.0
                            } else {
                                false
                            }
                        }),
                        "{theme:?}: focused input has no distinguishable focus ring"
                    );
                    for label in [
                        "Editor", "Send", "Cancel", "Complete", "Idle", "Active", "Waiting",
                        "Failed",
                    ] {
                        assert_rendered_text_contrast(&ctx, &output, label);
                    }
                    assert!(
                        Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 480.0))
                            .contains_rect(input_rect)
                    );
                }
            }
            assert_eq!(draft, "Retained input");
        }
    }

    #[test]
    fn responsive_fields_and_wrapped_toolbar_stay_inside_the_central_pane() {
        for width in [300.0, 420.0, 820.0] {
            let ctx = egui::Context::default();
            apply(&ctx);
            let mut draft = "Preserved editor input".to_owned();
            let mut input_rect = Rect::NOTHING;
            let mut buttons = Vec::new();
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width + 16.0, 500.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        // The same row geometry is shared by saved models and source-action forms.
                        field_row(ui, "Profile name", |ui| {
                            input_rect = ui
                                .add(
                                    egui::TextEdit::singleline(&mut draft)
                                        .desired_width(f32::INFINITY),
                                )
                                .rect;
                        });
                        toolbar(ui, |ui| {
                            for text in ["Save", "Reload", "Test connection"] {
                                buttons.push(ui.button(text).rect);
                            }
                        });
                        let right = ui.max_rect().right();
                        assert!(
                            input_rect.right() <= right + 1.0,
                            "Input exceeded {width}px central pane"
                        );
                        assert!(
                            buttons.iter().all(|r| r.right() <= right + 1.0),
                            "Toolbar exceeded {width}px central pane"
                        );
                    });
                },
            );
            assert_eq!(draft, "Preserved editor input");
            assert!(input_rect.width() > 120.0);
            assert!(
                (buttons[0].center().y - buttons[1].center().y).abs() < 1.0,
                "Buttons should share one row at {width}px"
            );
        }
    }

    /// Inputs were about 8px shorter than the buttons beside them. Checked in
    /// the base style and in `reference_content`, which use different sizes.
    #[test]
    fn single_line_inputs_are_as_tall_as_buttons_in_both_style_regimes() {
        for reference in [false, true] {
            let ctx = egui::Context::default();
            apply(&ctx);
            let mut draft = "kept".to_owned();
            let (mut input, mut button) = (Rect::NOTHING, Rect::NOTHING);
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if reference {
                        reference_content(ui);
                    }
                    ui.horizontal(|ui| {
                        input = ui.add(line_edit(ui, &mut draft).desired_width(120.0)).rect;
                        button = ui.button("Save").rect;
                    });
                });
            });
            assert!(
                (input.height() - button.height()).abs() <= 2.0,
                "reference={reference}: input {} vs button {}",
                input.height(),
                button.height()
            );
            assert_eq!(draft, "kept");
        }
    }

    /// A context that never ran `apply` has no title face. Emphasis must fall
    /// back to the regular face there instead of panicking on an unbound family.
    #[test]
    fn emphasis_helpers_draw_without_the_title_face() {
        let ctx = egui::Context::default();
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                strong_label(ui, "Emphasis");
                ui.label(strong_text(ui, "Title", TEXT_SECTION));
                stat_row(ui, &[("Count", "3".to_owned())]);
                empty_state(ui, Icon::Archive, "Nothing selected", "");
            });
        });
        let texts = painted_texts(&output);
        for expected in ["Emphasis", "Title", "Count", "3", "Nothing selected"] {
            assert!(texts.iter().any(|(text, _)| text == expected), "{expected} was not drawn");
        }
    }

    /// Counters keep one top edge per row and wrap instead of leaving the pane.
    #[test]
    fn stat_cells_align_in_a_row_and_wrap_inside_a_narrow_pane() {
        let stats = [
            ("First", "1".to_owned()),
            ("Second", "2".to_owned()),
            ("Third", "3".to_owned()),
        ];
        for width in [220.0, 900.0] {
            let ctx = egui::Context::default();
            apply(&ctx);
            let mut right = 0.0;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 400.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        right = ui.max_rect().right();
                        stat_row(ui, &stats);
                    });
                },
            );
            let texts = painted_texts(&output);
            let at = |label: &str| texts.iter().find(|(text, _)| text == label).unwrap().1;
            assert!(texts.iter().all(|(_, rect)| rect.right() <= right + 1.0), "{width}: a cell left the pane");
            if width > 600.0 {
                assert!((at("First").top() - at("Third").top()).abs() < 0.5, "cells must share a top edge");
                assert!(at("Second").left() > at("First").right());
            } else {
                assert!(at("Second").top() > at("First").bottom(), "narrow pane must wrap cells");
            }
        }
    }

    /// Form labels share the left edge of their reserved column.
    #[test]
    fn field_labels_start_at_the_left_edge_of_their_column() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let mut left = 0.0;
        let mut draft = String::new();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(820.0, 400.0))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    left = ui.max_rect().left();
                    text_field(ui, "Short", &mut draft);
                    text_field(ui, "A much longer label", &mut draft);
                });
            },
        );
        let texts = painted_texts(&output);
        for label in ["Short", "A much longer label"] {
            let rect = texts.iter().find(|(text, _)| text == label).unwrap().1;
            assert!((rect.left() - left).abs() < 1.0, "{label} starts at {} not {left}", rect.left());
        }
    }

    fn painted_texts(output: &egui::FullOutput) -> Vec<(String, Rect)> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some((
                    text.galley.text().to_owned(),
                    Rect::from_min_size(text.pos, text.galley.size()),
                )),
                _ => None,
            })
            .collect()
    }

    fn luminance(color: Color32) -> f32 {
        let linear = |channel: u8| {
            let srgb = f32::from(channel) / 255.0;
            if srgb <= 0.04045 {
                srgb / 12.92
            } else {
                ((srgb + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }

    fn assert_rendered_text_contrast(ctx: &egui::Context, output: &egui::FullOutput, label: &str) {
        let (index, clipped) = output.shapes.iter().enumerate().find(|(_, clipped)| {
            matches!(&clipped.shape, Shape::Text(text) if text.galley.text() == label)
        }).unwrap_or_else(|| panic!("{label} did not produce a text shape"));
        let Shape::Text(text) = &clipped.shape else {
            unreachable!()
        };
        let background = output.shapes[..index]
            .iter()
            .rev()
            .find_map(|shape| {
                if let Shape::Rect(rect) = &shape.shape {
                    if rect.fill.a() > 0 && rect.rect.contains(text.pos + egui::vec2(2.0, 2.0)) {
                        return Some(rect.fill);
                    }
                }
                None
            })
            .expect("rendered text has no underlying opaque surface");
        // Isolating the text shape lets egui resolve explicit galley colors,
        // fallback colors, strong colors and overrides exactly as in the GPU
        // pipeline, without counting the surrounding panel's mesh colors.
        let meshes = ctx.tessellate(vec![clipped.clone()], output.pixels_per_point);
        let mut glyph_vertices = 0;
        for primitive in &meshes {
            if let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive {
                for vertex in &mesh.vertices {
                    if vertex.color.a() == 0 {
                        continue;
                    }
                    glyph_vertices += 1;
                    let foreground = luminance(vertex.color);
                    let surface = luminance(background);
                    let ratio = (foreground.max(surface) + 0.05) / (foreground.min(surface) + 0.05);
                    assert!(
                        ratio >= 4.5,
                        "{label}: rendered text contrast {ratio:.2} is unreadable on its actual surface"
                    );
                }
            }
        }
        assert!(glyph_vertices > 0, "{label} did not tessellate glyphs");
    }

    #[test]
    fn light_dark_frames_preserve_korean_font_and_tessellate_every_icon() {
        let ctx = egui::Context::default();
        // The production app supplies this same font; installing it before
        // apply verifies the styling does not replace its Korean coverage.
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "native-theme-korean".into(),
            egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansKR-Regular.ttf"))
                .into(),
        );
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "native-theme-korean".into());
        ctx.set_fonts(fonts);
        let all = [
            Icon::Workspace,
            Icon::Tasks,
            Icon::Chat,
            Icon::Graph,
            Icon::Files,
            Icon::Settings,
            Icon::Logs,
            Icon::Traffic,
            Icon::Findings,
            Icon::Agents,
            Icon::Tools,
            Icon::Archive,
            Icon::Refresh,
            Icon::Play,
            Icon::Stop,
            Icon::Search,
            Icon::Plus,
            Icon::Close,
            Icon::Info,
            Icon::ChevronRight,
        ];
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            ..Default::default()
        };
        let mut rendered_backgrounds = Vec::new();
        for theme in [Theme::Light, Theme::Dark, Theme::Light] {
            ctx.set_theme(theme);
            apply(&ctx);
            assert_eq!(ctx.theme(), theme);
            let output = ctx.run(input(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.strong("ARTEX");
                    toolbar_frame(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let _ = ui.button("작업 공간 열기");
                            ui.label("Ctrl+O");
                        });
                    });
                    group(ui, "작업 및 대화", |ui| {
                        ui.label(egui::RichText::new("128").size(24.0).strong());
                        ui.horizontal(|ui| {
                            tab(ui, "작업", true);
                            tab(ui, "대화", false);
                        });
                        ui.label("선택한 작업의 상세 정보");
                    });
                    status_frame(ui.style()).show(ui, |ui| {
                        ui.label("준비됨");
                    });
                    ctx.fonts_mut(|fonts| {
                        assert!(fonts.has_glyphs(
                            &FontId::new(14.0, FontFamily::Proportional),
                            "작업공간열기대화준비됨Ctrl+O",
                        ))
                    });
                });
            });
            assert!(output.shapes.iter().any(|shape| {
                matches!(&shape.shape, Shape::Text(text) if text.galley.text().contains("Ctrl+O"))
            }), "shortcut label did not produce a text shape");
            for label in ["ARTEX", "작업 및 대화", "128"] {
                assert_rendered_text_contrast(&ctx, &output, label);
            }
            let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
            assert!(primitives.iter().any(|primitive| {
                matches!(&primitive.primitive, egui::epaint::Primitive::Mesh(mesh) if !mesh.indices.is_empty())
            }));
            rendered_backgrounds.push(ctx.style().visuals.panel_fill);

            for kind in all {
                let mut icon_rect = Rect::NOTHING;
                let output = ctx.run(input(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        icon_rect = icon(ui, kind, 20.0).rect;
                    });
                });
                // Panel backgrounds do not fit this small cell; a surviving
                // geometric shape here therefore belongs to the tested icon.
                assert!(
                    output.shapes.iter().any(|shape| {
                        !matches!(shape.shape, Shape::Noop | Shape::Text(_))
                            && icon_rect
                                .expand(2.0)
                                .contains_rect(shape.shape.visual_bounding_rect())
                    }),
                    "{theme:?} {kind:?} produced no drawable icon geometry"
                );
                let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
                assert!(
                    primitives.iter().any(|primitive| {
                        if let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive {
                            mesh.vertices
                                .iter()
                                .all(|vertex| vertex.pos.x.is_finite() && vertex.pos.y.is_finite())
                                && !mesh.indices.is_empty()
                        } else {
                            false
                        }
                    }),
                    "{theme:?} {kind:?} did not tessellate"
                );
            }
        }
        assert_ne!(rendered_backgrounds[0], rendered_backgrounds[1]);
        assert_eq!(rendered_backgrounds[0], rendered_backgrounds[2]);
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Workspace,
    Target,
    Tasks,
    Chat,
    Graph,
    Files,
    Settings,
    Logs,
    Traffic,
    Findings,
    Agents,
    Tools,
    Archive,
    #[cfg(test)]
    Refresh,
    #[cfg(test)]
    Play,
    #[cfg(test)]
    Stop,
    #[cfg(test)]
    Search,
    #[cfg(test)]
    Plus,
    #[cfg(test)]
    Close,
    #[cfg(test)]
    Info,
    #[cfg(test)]
    ChevronRight,
}

/// Allocate a decorative icon; the surrounding native button owns interaction.
pub fn icon(ui: &mut Ui, kind: Icon, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size.max(12.0)), Sense::hover());
    paint_icon(ui.painter(), rect, kind, ui.visuals().text_color());
    response
}

pub fn paint_icon(painter: &Painter, rect: Rect, kind: Icon, color: Color32) {
    let size = rect.width().min(rect.height()).max(0.0);
    if size == 0.0 {
        return;
    }
    let rect = Rect::from_center_size(rect.center(), Vec2::splat(size));
    let at = |x: f32, y: f32| rect.min + egui::vec2(x, y) * (size / 16.0);
    let stroke = Stroke::new((size / 16.0).clamp(1.0, 2.0), color);
    let line = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([at(a.0, a.1), at(b.0, b.1)], stroke);
    };
    let path = |points: &[(f32, f32)]| {
        painter.add(Shape::line(
            points.iter().map(|p| at(p.0, p.1)).collect(),
            stroke,
        ));
    };
    let outline = |a: (f32, f32), b: (f32, f32)| {
        painter.rect_stroke(
            Rect::from_min_max(at(a.0, a.1), at(b.0, b.1)),
            1,
            stroke,
            StrokeKind::Inside,
        );
    };
    match kind {
        Icon::Target => {
            painter.circle_stroke(at(8.0,8.0),size*0.36,stroke);
            painter.circle_stroke(at(8.0,8.0),size*0.17,stroke);
            line((8.0,0.5),(8.0,4.0));line((8.0,12.0),(8.0,15.5));
            line((0.5,8.0),(4.0,8.0));line((12.0,8.0),(15.5,8.0));
        }
        Icon::Workspace | Icon::Files => {
            path(&[
                (2.0, 13.0),
                (2.0, 3.0),
                (6.0, 3.0),
                (8.0, 5.0),
                (14.0, 5.0),
                (14.0, 13.0),
                (2.0, 13.0),
            ]);
            line((2.0, 6.0), (14.0, 6.0));
        }
        Icon::Tasks => {
            outline((2.0, 2.0), (14.0, 14.0));
            path(&[(4.0, 6.0), (5.5, 7.5), (8.0, 4.5)]);
            line((9.0, 6.0), (12.0, 6.0));
            line((4.0, 10.0), (12.0, 10.0));
        }
        Icon::Chat => {
            path(&[
                (2.0, 3.0),
                (14.0, 3.0),
                (14.0, 11.0),
                (7.0, 11.0),
                (4.0, 14.0),
                (4.0, 11.0),
                (2.0, 11.0),
                (2.0, 3.0),
            ]);
            line((5.0, 6.0), (11.0, 6.0));
            line((5.0, 8.0), (9.0, 8.0));
        }
        Icon::Graph => {
            for point in [(3.0, 8.0), (12.0, 3.0), (12.0, 13.0)] {
                painter.circle_stroke(at(point.0, point.1), size * 0.12, stroke);
            }
            line((5.0, 7.0), (10.0, 4.0));
            line((5.0, 9.0), (10.0, 12.0));
        }
        Icon::Settings => {
            for (y, x) in [(4.0, 6.0), (8.0, 11.0), (12.0, 5.0)] {
                line((2.0, y), (14.0, y));
                painter.circle_filled(at(x, y), size * 0.11, color);
            }
        }
        Icon::Logs => {
            outline((3.0, 2.0), (13.0, 14.0));
            for y in [5.0, 8.0, 11.0] {
                line((5.0, y), (11.0, y));
            }
        }
        Icon::Traffic => {
            path(&[(2.0, 5.0), (14.0, 5.0), (11.0, 2.0)]);
            path(&[(14.0, 11.0), (2.0, 11.0), (5.0, 14.0)]);
        }
        Icon::Findings => {
            path(&[
                (8.0, 1.0),
                (14.0, 4.0),
                (13.0, 10.0),
                (8.0, 15.0),
                (3.0, 10.0),
                (2.0, 4.0),
                (8.0, 1.0),
            ]);
            line((8.0, 5.0), (8.0, 9.0));
            painter.circle_filled(at(8.0, 11.0), size * 0.055, color);
        }
        Icon::Agents => {
            painter.circle_stroke(at(6.0, 5.0), size * 0.16, stroke);
            path(&[
                (2.0, 14.0),
                (2.0, 11.0),
                (4.0, 9.0),
                (8.0, 9.0),
                (10.0, 11.0),
                (10.0, 14.0),
            ]);
            path(&[(11.0, 3.0), (14.0, 4.0), (14.0, 7.0), (12.0, 8.0)]);
            path(&[(12.0, 10.0), (14.0, 11.0), (14.0, 14.0)]);
        }
        Icon::Tools => {
            outline((2.0, 6.0), (14.0, 14.0));
            path(&[(5.0, 6.0), (5.0, 3.0), (11.0, 3.0), (11.0, 6.0)]);
            line((2.0, 9.0), (14.0, 9.0));
            line((8.0, 8.0), (8.0, 11.0));
        }
        Icon::Archive => {
            outline((2.0, 2.0), (14.0, 5.0));
            outline((3.0, 5.0), (13.0, 14.0));
            line((6.0, 8.0), (10.0, 8.0));
        }
        #[cfg(test)]
        Icon::Refresh => {
            path(&[
                (13.0, 6.0),
                (11.0, 3.0),
                (7.0, 2.0),
                (3.0, 4.0),
                (2.0, 8.0),
                (4.0, 12.0),
                (8.0, 14.0),
                (12.0, 12.0),
            ]);
            path(&[(13.0, 2.0), (13.0, 6.0), (9.0, 6.0)]);
        }
        #[cfg(test)]
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![at(5.0, 2.0), at(14.0, 8.0), at(5.0, 14.0)],
                color,
                Stroke::NONE,
            ));
        }
        #[cfg(test)]
        Icon::Stop => {
            painter.rect_filled(Rect::from_min_max(at(3.0, 3.0), at(13.0, 13.0)), 1, color);
        }
        #[cfg(test)]
        Icon::Search => {
            painter.circle_stroke(at(6.5, 6.5), size * 0.28, stroke);
            line((10.0, 10.0), (14.0, 14.0));
        }
        #[cfg(test)]
        Icon::Plus => {
            line((2.0, 8.0), (14.0, 8.0));
            line((8.0, 2.0), (8.0, 14.0));
        }
        #[cfg(test)]
        Icon::Close => {
            line((3.0, 3.0), (13.0, 13.0));
            line((13.0, 3.0), (3.0, 13.0));
        }
        #[cfg(test)]
        Icon::Info => {
            painter.circle_stroke(at(8.0, 8.0), size * 0.4, stroke);
            painter.circle_filled(at(8.0, 4.5), size * 0.055, color);
            line((8.0, 7.0), (8.0, 12.0));
        }
        #[cfg(test)]
        Icon::ChevronRight => {
            path(&[(6.0, 3.0), (11.0, 8.0), (6.0, 13.0)]);
        }
    }
}
