//! The selected colour's panel: a text field per parameter, typed into after
//! Enter or `e` and otherwise showing which channel the arrows nudge, then
//! where the terminal uses the colour.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::titled_block;
use crate::application::{Application, Mode};
use crate::colour::{Colour, Oklch};
use crate::editor::{Field, Form};
use crate::style::{Chrome, swatch};
use crate::theme::{TerminalRole, TerminalUse};

/// The fields, a row each when the panel is wide enough.
const ROWS: [&[Field]; 2] = [
    &[Field::Hex, Field::Red, Field::Green, Field::Blue],
    &[Field::Lightness, Field::Chroma, Field::Hue],
];

/// A space, then a six-column swatch.
const SWATCH_WIDTH: usize = 7;

/// The panel's lines for `width` columns inside its border. The swatch goes
/// first when they do not fit, then each row wraps onto more lines.
pub fn lines(application: &Application, chrome: &Chrome, width: usize) -> Vec<Line<'static>> {
    let painter = FieldPainter::new(application, chrome);
    let fits_with_swatch = ROWS
        .iter()
        .all(|row| SWATCH_WIDTH + row_width(row) <= width);
    let mut lines: Vec<Line<'static>> = if fits_with_swatch {
        ROWS.iter()
            .map(|row| painter.row_with_swatch(row))
            .collect()
    } else {
        ROWS.iter()
            .flat_map(|row| painter.wrapped_rows(row, width))
            .collect()
    };
    lines.push(Line::styled(role_text(application), chrome.dim()));
    lines
}

pub fn draw(
    frame: &mut Frame,
    area: Rect,
    application: &Application,
    lines: Vec<Line<'static>>,
    chrome: &Chrome,
) {
    let title = format!(" {} ", application.selected_colour());
    frame.render_widget(
        Paragraph::new(lines).block(titled_block(&title, chrome)),
        area,
    );
}

/// The columns a field takes: `"  label "` and `" text▏"`.
fn field_width(field: Field) -> usize {
    field.label().chars().count() + field.width() + 5
}

fn row_width(row: &[Field]) -> usize {
    row.iter().copied().map(field_width).sum()
}

/// Draws the fields of the selected colour, as typed or as they are.
struct FieldPainter<'a> {
    application: &'a Application,
    chrome: &'a Chrome,
    colour: Colour,
    oklch: Oklch,
    form: Option<&'a Form>,
}

impl<'a> FieldPainter<'a> {
    fn new(application: &'a Application, chrome: &'a Chrome) -> Self {
        Self {
            application,
            chrome,
            colour: application.theme().palette[application.selected_colour()],
            oklch: application.selected_oklch(),
            form: match application.mode() {
                Mode::Edit(form) => Some(form),
                _ => None,
            },
        }
    }

    fn row_with_swatch(&self, row: &[Field]) -> Line<'static> {
        let mut spans = vec![Span::raw(" "), Span::styled("      ", swatch(self.colour))];
        spans.extend(row.iter().flat_map(|field| self.field(*field)));
        Line::from(spans)
    }

    /// The row's fields over as many lines as `width` needs.
    fn wrapped_rows(&self, row: &[Field], width: usize) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        let mut spans = Vec::new();
        let mut used = 0;
        for field in row.iter().copied() {
            if used > 0 && used + field_width(field) > width {
                lines.push(Line::from(std::mem::take(&mut spans)));
                used = 0;
            }
            spans.extend(self.field(field));
            used += field_width(field);
        }
        lines.push(Line::from(spans));
        lines
    }

    /// The field's label and value.
    fn field(&self, field: Field) -> [Span<'static>; 2] {
        let focused = self.form.is_some_and(|form| form.focused() == field);
        let (value_style, end) = self.value_style(focused);
        let text = match self.form {
            Some(form) => form.text(field).to_owned(),
            None => field.format(self.colour, self.oklch),
        };
        let width = field.width();
        [
            Span::styled(
                format!("  {} ", field.label()),
                self.label_style(field, focused),
            ),
            Span::styled(format!(" {text:<width$}{end}"), value_style),
        ]
    }

    fn label_style(&self, field: Field, focused: bool) -> Style {
        let nudged = self.form.is_none() && field == Field::from(self.application.channel());
        if focused {
            self.chrome.title()
        } else if nudged {
            self.chrome.emphasis()
        } else {
            self.chrome.dim()
        }
    }

    /// The value's style and what ends it: a cursor while it is typed into.
    fn value_style(&self, focused: bool) -> (Style, &'static str) {
        let selected = self.form.is_some_and(Form::is_selected);
        match (focused, selected) {
            (true, true) => (self.chrome.emphasis(), " "),
            (true, false) => (self.chrome.field(), "▏"),
            (false, _) => (self.chrome.field(), " "),
        }
    }
}

/// Where the colour is used: the terminal's slots, or what reads it.
fn role_text(application: &Application) -> String {
    let name = application.selected_colour();
    let uses = application.theme().terminal_uses(name);
    if !uses.is_empty() {
        let labels: Vec<String> = uses.into_iter().map(terminal_use_label).collect();
        format!(" terminal: {}", labels.join(", "))
    } else if name.is_derived() {
        " derived: D recomputes it".to_owned()
    } else {
        " used by Neovim and bat".to_owned()
    }
}

/// A short label for where the terminal uses a colour: `background`, `ansi 4`.
fn terminal_use_label(terminal_use: TerminalUse) -> String {
    let label = match terminal_use {
        TerminalUse::Ansi(number) => return format!("ansi {number}"),
        TerminalUse::Role(TerminalRole::Background) => "background",
        TerminalUse::Role(TerminalRole::Foreground) => "foreground",
        TerminalUse::Role(TerminalRole::Cursor) => "cursor",
        TerminalUse::Role(TerminalRole::CursorText) => "cursor text",
        TerminalUse::Role(TerminalRole::SelectionBackground) => "selection",
        TerminalUse::Role(TerminalRole::SelectionForeground) => "selected text",
    };
    label.to_owned()
}
