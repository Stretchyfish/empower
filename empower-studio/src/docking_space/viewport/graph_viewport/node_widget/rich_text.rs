use empower_engine::{
    compiler::formula::{FormulaFunction, is_builtin_constant_name, parse_formula_input},
    node_graph::node::{RichTextMode, node_kind::NumberNode},
};

const FONT_SIZE: f32 = 30.0;
const SUPERSCRIPT_FONT_SIZE: f32 = 19.0;
const BOX_HEIGHT: f32 = 56.0;
const NUMBER_COLOR: egui::Color32 = egui::Color32::from_rgb(245, 194, 107);
const BUILTIN_FUNCTION_COLOR: egui::Color32 = egui::Color32::from_rgb(122, 186, 255);
const FUNCTION_NAME_COLOR: egui::Color32 = egui::Color32::from_rgb(103, 232, 249);
const CONSTANT_COLOR: egui::Color32 = egui::Color32::from_rgb(203, 156, 255);
const VARIABLE_COLOR: egui::Color32 = egui::Color32::from_rgb(235, 240, 245);
const OPERATOR_COLOR: egui::Color32 = egui::Color32::from_rgb(165, 175, 190);
const ERROR_COLOR: egui::Color32 = egui::Color32::from_rgb(248, 113, 113);
const PREVIEW_FILL_COLOR: egui::Color32 = egui::Color32::from_gray(58);
const PREVIEW_HOVER_FILL_COLOR: egui::Color32 = egui::Color32::from_gray(54);
const PREVIEW_STROKE_COLOR: egui::Color32 = egui::Color32::from_gray(72);
const PREVIEW_HOVER_STROKE_COLOR: egui::Color32 = egui::Color32::from_gray(96);

pub fn show_rich_text_edit(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    value: &mut String,
    mode: RichTextMode,
    width: f32,
) -> bool {
    let edit_id = ui.make_persistent_id(id_salt);
    let validation_error = match mode {
        RichTextMode::Plain => None,
        RichTextMode::Math => parse_formula_input(value).err(),
        RichTextMode::Number => NumberNode::parse_literal(value).err(),
    };
    let has_error = validation_error.is_some();
    let is_focused = ui.memory(|memory| memory.has_focus(edit_id));

    if mode == RichTextMode::Math && !has_error && !is_focused && !value.trim().is_empty() {
        show_pretty_math_preview(ui, edit_id, value, width);
        return false;
    }

    let mut layouter = move |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap_width: f32| {
        let job = build_editing_layout_job(text.as_str(), mode, has_error);
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };

    let mut text_edit = egui::TextEdit::singleline(value)
        .id(edit_id)
        .horizontal_align(egui::Align::Center)
        .vertical_align(egui::Align::Center)
        .font(egui::FontId::proportional(FONT_SIZE))
        .layouter(&mut layouter);

    match mode {
        RichTextMode::Math => {
            text_edit = text_edit.hint_text("a + b  or  f(x) = sin(x)");
        }
        RichTextMode::Number => {
            text_edit = text_edit.hint_text("0 or 3.14");
        }
        RichTextMode::Plain => {}
    }

    let response = ui.add_sized([width, BOX_HEIGHT], text_edit);

    if let Some(error) = validation_error {
        ui.painter().rect_stroke(
            response.rect,
            4.0,
            egui::Stroke::new(1.5_f32, ERROR_COLOR),
            egui::StrokeKind::Outside,
        );
        response.clone().on_hover_text(error);
    }

    response.changed()
}

fn show_pretty_math_preview(ui: &mut egui::Ui, edit_id: egui::Id, text: &str, width: f32) {
    let (_, rect) = ui.allocate_space(egui::vec2(width, BOX_HEIGHT));
    let response = ui.interact(rect, edit_id, egui::Sense::click());

    let (fill, stroke_color) = if response.hovered() {
        (PREVIEW_HOVER_FILL_COLOR, PREVIEW_HOVER_STROKE_COLOR)
    } else {
        (PREVIEW_FILL_COLOR, PREVIEW_STROKE_COLOR)
    };

    ui.painter().rect(
        rect,
        4.0,
        fill,
        egui::Stroke::new(1.0_f32, stroke_color),
        egui::StrokeKind::Inside,
    );

    let job = build_pretty_math_layout_job(text);
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let x = (rect.center().x - galley.size().x / 2.0).max(rect.left() + 4.0);
    let text_position = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
    ui.painter()
        .with_clip_rect(rect.shrink(2.0))
        .galley(text_position, galley, VARIABLE_COLOR);

    if response.clicked() {
        ui.memory_mut(|memory| memory.request_focus(edit_id));
    }

    response
        .on_hover_cursor(egui::CursorIcon::Text)
        .on_hover_text(format!("{} (click to edit)", text));
}

fn build_editing_layout_job(
    text: &str,
    mode: RichTextMode,
    has_error: bool,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let font_id = egui::FontId::proportional(FONT_SIZE);

    if mode == RichTextMode::Plain {
        job.append(text, 0.0, egui::TextFormat::simple(font_id, VARIABLE_COLOR));
        return job;
    }

    if has_error {
        let mut format = egui::TextFormat::simple(font_id, ERROR_COLOR);
        format.underline = egui::Stroke::new(1.5_f32, ERROR_COLOR);
        job.append(text, 0.0, format);
        return job;
    }

    if mode == RichTextMode::Number {
        job.append(text, 0.0, egui::TextFormat::simple(font_id, NUMBER_COLOR));
        return job;
    }

    append_highlighted_math(&mut job, text, text.find('='), false, false);
    job
}

fn build_pretty_math_layout_job(text: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    append_highlighted_math(&mut job, text, text.find('='), true, false);
    job
}

fn append_highlighted_math(
    job: &mut egui::text::LayoutJob,
    text: &str,
    equals_index: Option<usize>,
    pretty: bool,
    superscript: bool,
) {
    let font_id = egui::FontId::proportional(if superscript {
        SUPERSCRIPT_FONT_SIZE
    } else {
        FONT_SIZE
    });
    let make_format = |color: egui::Color32| {
        let mut format = egui::TextFormat::simple(font_id.clone(), color);
        if superscript {
            format.valign = egui::Align::TOP;
        }
        format
    };

    let bytes = text.as_bytes();
    let mut index = 0;

    while index < text.len() {
        let character = text[index..].chars().next().unwrap();

        if character.is_whitespace() {
            let start = index;
            index += character.len_utf8();
            while index < text.len() {
                let next = text[index..].chars().next().unwrap();
                if next.is_whitespace() {
                    index += next.len_utf8();
                } else {
                    break;
                }
            }
            job.append(&text[start..index], 0.0, make_format(VARIABLE_COLOR));
            continue;
        }

        // In pretty mode, turn `^exponent` or `^(exponent)` into a raised superscript.
        if pretty
            && !superscript
            && character == '^'
            && let Some((exponent_slice, next_index)) = extract_exponent_slice(text, index + 1)
        {
            append_highlighted_math(job, exponent_slice, None, true, true);
            index = next_index;
            continue;
        }

        if character.is_ascii_digit() || character == '.' {
            let start = index;
            index += character.len_utf8();
            while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'.') {
                index += 1;
            }
            job.append(&text[start..index], 0.0, make_format(NUMBER_COLOR));
            continue;
        }

        if character.is_ascii_alphabetic() || character == '_' {
            let start = index;
            index += character.len_utf8();
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            let identifier = &text[start..index];
            let followed_by_open_parenthesis = text[index..].trim_start().starts_with('(');
            let before_equals = equals_index.is_some_and(|position| start < position);

            let (display_text, color) = if followed_by_open_parenthesis && before_equals {
                (identifier, FUNCTION_NAME_COLOR)
            } else if followed_by_open_parenthesis && FormulaFunction::is_builtin_name(identifier) {
                let pretty_name = if pretty && identifier == "sqrt" {
                    "√"
                } else {
                    identifier
                };
                (pretty_name, BUILTIN_FUNCTION_COLOR)
            } else if is_builtin_constant_name(identifier) {
                let pretty_name = if pretty && identifier == "pi" {
                    "π"
                } else {
                    identifier
                };
                (pretty_name, CONSTANT_COLOR)
            } else {
                (identifier, VARIABLE_COLOR)
            };

            job.append(display_text, 0.0, make_format(color));
            continue;
        }

        let start = index;
        index += character.len_utf8();
        let display_operator = if pretty {
            match character {
                '*' => "·",
                '-' => "−",
                _ => &text[start..index],
            }
        } else {
            &text[start..index]
        };
        job.append(display_operator, 0.0, make_format(OPERATOR_COLOR));
    }
}

fn extract_exponent_slice(text: &str, after_caret: usize) -> Option<(&str, usize)> {
    let trimmed_offset = text[after_caret..].find(|character: char| !character.is_whitespace())?;
    let start = after_caret + trimmed_offset;
    let remaining = &text[start..];

    let (slice, end) = if remaining.starts_with('(') {
        let close_offset = find_matching_close_parenthesis(remaining)?;
        (&remaining[1..close_offset], start + close_offset + 1)
    } else {
        let bytes = text.as_bytes();
        let mut end = start;
        if bytes.get(end) == Some(&b'-') {
            end += 1;
        }

        let token_start = end;
        if let Some(&first) = bytes.get(end) {
            if first.is_ascii_digit() || first == b'.' {
                while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
                    end += 1;
                }
            } else if first.is_ascii_alphabetic() || first == b'_' {
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                {
                    end += 1;
                }
                // Include balanced call arguments so `2^sin(x)` superscripts the full call.
                let after_identifier = &text[end..];
                if let Some(open_offset) =
                    after_identifier.find(|character: char| !character.is_whitespace())
                    && after_identifier[open_offset..].starts_with('(')
                {
                    let call_start = end + open_offset;
                    let close_offset = find_matching_close_parenthesis(&text[call_start..])?;
                    end = call_start + close_offset + 1;
                }
            }
        }

        if end <= token_start {
            return None;
        }
        (&text[start..end], end)
    };

    // Chained powers like `2^3^2` fall back to explicit `^` to avoid ambiguous `2³²`.
    if text[end..].trim_start().starts_with('^') {
        return None;
    }

    Some((slice, end))
}

fn find_matching_close_parenthesis(text_starting_with_open: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, character) in text_starting_with_open.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(offset);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_math_formats_symbols_and_superscripts() {
        let job = build_pretty_math_layout_job("f(x) = sqrt(x^2 + 1) * pi - 3^(n + 1)");
        assert_eq!(job.text, "f(x) = √(x2 + 1) · π − 3n + 1");

        let has_superscript_section = job
            .sections
            .iter()
            .any(|section| section.format.valign == egui::Align::TOP);
        assert!(has_superscript_section);
    }

    #[test]
    fn editing_layout_preserves_exact_source_text() {
        let source = "f(x) = sqrt(x^2 + 1) * pi - 3^(n + 1)";
        let job = build_editing_layout_job(source, RichTextMode::Math, false);
        assert_eq!(job.text, source);

        let plain_job = build_editing_layout_job(source, RichTextMode::Plain, true);
        assert_eq!(plain_job.text, source);
        assert_eq!(plain_job.sections[0].format.color, VARIABLE_COLOR);

        let error_job = build_editing_layout_job("sin(x", RichTextMode::Math, true);
        assert_eq!(error_job.text, "sin(x");
        assert_eq!(error_job.sections[0].format.color, ERROR_COLOR);
    }

    #[test]
    fn pretty_math_handles_function_exponents_chained_powers_and_unclosed_parens() {
        let function_exponent = build_pretty_math_layout_job("2^sin(x)");
        assert_eq!(function_exponent.text, "2sin(x)");
        assert!(
            function_exponent.sections[1..]
                .iter()
                .all(|section| section.format.valign == egui::Align::TOP)
        );

        let chained = build_pretty_math_layout_job("2^3^2");
        assert!(chained.text.contains('^'));

        let negative = build_pretty_math_layout_job("x^-2");
        assert_eq!(negative.text, "x−2");

        let unclosed = build_pretty_math_layout_job("x^(2 + 1");
        assert_eq!(unclosed.text, "x^(2 + 1");
    }
}
