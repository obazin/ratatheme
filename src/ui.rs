//! Draws the application's state with ratatui.
//!
//! ```text
//!  ratatheme · Antarctic Night (1/2) · dark · modified
//! ┌ Colours ──────────────┐┌ 1 Rust │ 2 Markdown │ 3 ls -lah ─────────┐
//! │ ████ rosewater #f0e4d8 ││ preview                                 │
//! │ …                      │└─────────────────────────────────────────┘
//! │                        │┌ rosewater ──────────────────────────────┐
//! │                        ││ ███  Hex #f0e4d8  R 240  G 228  B 216   │
//! │                        ││ ███  L 0.912  C 0.026  H 70.0           │
//! │                        ││ terminal: cursor                        │
//! └────────────────────────┘└─────────────────────────────────────────┘
//!  status
//!  keys
//! ```

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph};

use crate::application::{Application, Mode, StatusKind};
use crate::editor::Field;
use crate::palette::ColourName;
use crate::preview::{PreviewKind, Previews};
use crate::style::{self, Chrome};

const COLOURS_WIDTH: u16 = 32;

pub fn draw(frame: &mut Frame, application: &Application, previews: &mut Previews) {
    let chrome = Chrome::new(&application.theme().palette);
    frame.render_widget(Block::new().style(chrome.base()), frame.area());
    let [header, body, status, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let [colours, right] =
        Layout::horizontal([Constraint::Length(COLOURS_WIDTH), Constraint::Fill(1)]).areas(body);
    // The editor's lines inside its border decide its height.
    let editor_content = editor_lines(application, &chrome, right.width.saturating_sub(2).into());
    let editor_height = editor_content.len() as u16 + 2;
    let [preview, editor] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(editor_height)]).areas(right);

    draw_header(frame, header, application, &chrome);
    draw_colours(frame, colours, application, &chrome);
    draw_preview(frame, preview, application, previews, &chrome);
    draw_editor(frame, editor, application, editor_content, &chrome);
    draw_status(frame, status, application, &chrome);
    draw_keys(frame, keys, application, &chrome);
}

fn draw_header(frame: &mut Frame, area: Rect, application: &Application, chrome: &Chrome) {
    let edited = application.edited();
    let theme = &edited.current;
    let mut spans = vec![
        Span::styled(" ratatheme", chrome.title()),
        Span::styled(" · ", chrome.dim()),
        Span::styled(theme.name.clone(), chrome.accent()),
        Span::styled(
            format!(
                " ({}/{}) · {}",
                application.selected_theme_index() + 1,
                application.themes().len(),
                theme.appearance.as_str()
            ),
            chrome.dim(),
        ),
    ];
    if edited.is_modified() {
        spans.push(Span::styled(" · modified", chrome.modified()));
    }
    if application.is_syncing() {
        spans.push(Span::styled(" · syncing…", chrome.dim()));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).style(chrome.bar()), area);
}

fn draw_colours(frame: &mut Frame, area: Rect, application: &Application, chrome: &Chrome) {
    let palette = &application.theme().palette;
    let items: Vec<ListItem> = palette
        .iter()
        .map(|(name, colour)| {
            ListItem::new(Line::from(vec![
                Span::raw(" "),
                Span::styled("    ", style::swatch(colour)),
                Span::raw(" "),
                Span::styled(
                    format!("{:<10}", name.as_str()),
                    Style::new().fg(style::colour(colour)),
                ),
                Span::styled(colour.to_hex(), chrome.dim()),
                Span::styled(if name.is_derived() { " ·" } else { "" }, chrome.dim()),
            ]))
        })
        .collect();
    let list = List::new(items)
        .block(titled_block(" Colours ", chrome))
        .highlight_style(chrome.selected())
        .highlight_symbol("▌");
    let mut state = ListState::default().with_selected(Some(
        ColourName::ALL
            .iter()
            .position(|name| *name == application.selected_colour())
            .unwrap_or(0),
    ));
    frame.render_stateful_widget(list, area, &mut state);
}

/// The selected colour's fields: typed into after Enter or `e`, and showing
/// which channel the arrows nudge otherwise. The fields keep to `width`:
/// the swatch goes first, then each group wraps onto more lines.
fn editor_lines(application: &Application, chrome: &Chrome, width: usize) -> Vec<Line<'static>> {
    let name = application.selected_colour();
    let colour = application.theme().palette[name];
    let oklch = application.selected_oklch();
    let form = match application.mode() {
        Mode::Edit(form) => Some(form),
        _ => None,
    };
    let field = |field: Field| -> [Span<'static>; 2] {
        let (text, focused, selected) = match form {
            Some(form) => (
                form.text(field).to_owned(),
                form.focused() == field,
                form.is_selected(),
            ),
            None => (field.format(colour, oklch), false, false),
        };
        let label_style = if focused {
            chrome.title()
        } else if form.is_none() && field == application.channel().field() {
            chrome.focused_channel()
        } else {
            chrome.dim()
        };
        let (value_style, end) = match (focused, selected) {
            (true, true) => (chrome.focused_channel(), " "),
            (true, false) => (chrome.field(), "▏"),
            (false, _) => (chrome.field(), " "),
        };
        let width = field.width();
        [
            Span::styled(format!("  {} ", field.label()), label_style),
            Span::styled(format!(" {text:<width$}{end}"), value_style),
        ]
    };
    // The two spans above: "  label " and " text▏".
    let field_width = |field: Field| field.label().chars().count() + field.width() + 5;
    const SWATCH_WIDTH: usize = 7;
    let groups: [&[Field]; 2] = [
        &[Field::Hex, Field::Red, Field::Green, Field::Blue],
        &[Field::Lightness, Field::Chroma, Field::Hue],
    ];
    let with_swatch = groups
        .iter()
        .all(|group| SWATCH_WIDTH + group.iter().copied().map(field_width).sum::<usize>() <= width);
    let mut lines = Vec::new();
    for group in groups {
        if with_swatch {
            let mut spans = vec![
                Span::raw(" "),
                Span::styled("      ", style::swatch(colour)),
            ];
            spans.extend(group.iter().flat_map(|which| field(*which)));
            lines.push(Line::from(spans));
            continue;
        }
        let mut spans = Vec::new();
        let mut used = 0;
        for which in group.iter().copied() {
            if used > 0 && used + field_width(which) > width {
                lines.push(Line::from(std::mem::take(&mut spans)));
                used = 0;
            }
            spans.extend(field(which));
            used += field_width(which);
        }
        lines.push(Line::from(spans));
    }
    let uses = application.theme().terminal_uses(name);
    let role = if !uses.is_empty() {
        format!(" terminal: {}", uses.join(", "))
    } else if name.is_derived() {
        " derived: D recomputes it".to_owned()
    } else {
        " used by Neovim and bat".to_owned()
    };
    lines.push(Line::styled(role, chrome.dim()));
    lines
}

fn draw_editor(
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

fn draw_preview(
    frame: &mut Frame,
    area: Rect,
    application: &Application,
    previews: &mut Previews,
    chrome: &Chrome,
) {
    let mut title = vec![Span::raw(" ")];
    for (index, kind) in PreviewKind::ALL.into_iter().enumerate() {
        if index > 0 {
            title.push(Span::styled(" │ ", chrome.dim()));
        }
        let style = if kind == application.preview() {
            chrome.title()
        } else {
            chrome.dim()
        };
        title.push(Span::styled(
            format!("{} {}", index + 1, kind.label()),
            style,
        ));
    }
    title.push(Span::raw(" "));
    let preview = previews.render(application.theme(), application.preview());
    let block = Block::bordered()
        .border_style(chrome.border())
        .title(Line::from(title))
        .style(Style::new().bg(style::colour(preview.background)));
    frame.render_widget(Paragraph::new(preview.lines.clone()).block(block), area);
}

fn draw_status(frame: &mut Frame, area: Rect, application: &Application, chrome: &Chrome) {
    let line = match (application.mode(), application.status()) {
        (Mode::NewTheme(buffer), _) => Line::from(vec![
            Span::styled(" New theme name: ", chrome.dim()),
            Span::styled(format!("{buffer}▏"), chrome.accent()),
        ]),
        (_, Some(status)) => {
            let style = match status.kind {
                StatusKind::Information => chrome.base(),
                StatusKind::Success => chrome.success(),
                StatusKind::Error => chrome.error(),
            };
            Line::styled(format!(" {}", status.text), style)
        }
        (_, None) => Line::raw(""),
    };
    frame.render_widget(Paragraph::new(line).style(chrome.bar()), area);
}

fn draw_keys(frame: &mut Frame, area: Rect, application: &Application, chrome: &Chrome) {
    let keys: &[(&str, &str)] = match application.mode() {
        Mode::Edit(_) => &[
            ("tab ↓", "next field"),
            ("shift-tab ↑", "previous field"),
            ("enter", "apply"),
            ("esc", "cancel"),
        ],
        Mode::NewTheme(_) => &[("enter", "create"), ("esc", "cancel")],
        Mode::ConfirmQuit => &[("q", "quit anyway"), ("any key", "stay")],
        Mode::Normal => &[
            ("j/k", "colour"),
            ("h/l H/L", "adjust"),
            ("tab", "L/C/H"),
            ("⏎ e", "edit"),
            ("[ ]", "theme"),
            ("1-3", "preview"),
            ("D", "derive"),
            ("u", "undo"),
            ("w", "save"),
            ("s", "sync"),
            ("n", "new"),
            ("q", "quit"),
        ],
    };
    let spans: Vec<Span> = keys
        .iter()
        .flat_map(|(key, action)| {
            [
                Span::styled(format!(" {key}"), chrome.key()),
                Span::styled(format!(" {action}"), chrome.dim()),
            ]
        })
        .collect();
    frame.render_widget(Paragraph::new(Line::from(spans)).style(chrome.bar()), area);
}

fn titled_block<'a>(title: &'a str, chrome: &Chrome) -> Block<'a> {
    Block::bordered()
        .border_style(chrome.border())
        .title(Span::styled(title, chrome.title()))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::*;
    use crate::config::Config;
    use crate::targets::tests::RecordedCommands;
    use crate::theme::tests::antarctic_night;

    fn screen_sized(
        application: &Application,
        previews: &mut Previews,
        width: u16,
        height: u16,
    ) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| draw(frame, application, previews))
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        (0..buffer.area.height)
            .map(|row| {
                (0..buffer.area.width)
                    .map(|column| buffer[(column, row)].symbol().to_owned())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn screen(application: &Application, previews: &mut Previews) -> String {
        screen_sized(application, previews, 110, 36)
    }

    #[test]
    fn the_fields_wrap_to_stay_visible_on_narrow_terminals() {
        let home = tempfile::tempdir().unwrap();
        let application = Application::new(
            Config::defaults(home.path()),
            vec![antarctic_night()],
            Arc::new(RecordedCommands::default()),
        );
        let mut previews = Previews::default();
        for (width, height) in [(80, 24), (64, 24)] {
            let text = screen_sized(&application, &mut previews, width, height);
            for field in [
                "Hex  #f0e4d8 ",
                "R  240 ",
                "G  228 ",
                "B  216 ",
                "L  0.925 ",
                "C  0.021 ",
                "H  67.6 ",
            ] {
                assert!(text.contains(field), "{field} at {width} columns: {text}");
            }
            assert!(text.contains("terminal: cursor"), "{text}");
        }
    }
    #[test]
    fn shows_the_theme_its_colours_and_the_preview() {
        let home = tempfile::tempdir().unwrap();
        let mut application = Application::new(
            Config::defaults(home.path()),
            vec![antarctic_night()],
            Arc::new(RecordedCommands::default()),
        );
        let mut previews = Previews::default();
        let text = screen(&application, &mut previews);
        assert!(
            text.contains("ratatheme · Antarctic Night (1/1) · dark"),
            "{text}"
        );
        assert!(text.contains("rosewater #f0e4d8"), "{text}");
        assert!(text.contains("flamingo  #efcdcc ·"), "{text}");
        assert!(text.contains("terminal: cursor"), "{text}");
        assert!(
            text.contains("Hex  #f0e4d8   R  240   G  228   B  216"),
            "{text}"
        );
        assert!(text.contains("L  0.925   C  0.021   H  67.6"), "{text}");
        assert!(text.contains("teal      #"), "the whole list fits: {text}");
        assert!(text.contains("1 Rust │ 2 Markdown │ 3 ls -lah"), "{text}");
        assert!(text.contains("pub struct Band"), "{text}");

        application.handle_key(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::NONE));
        application.handle_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE));
        let text = screen(&application, &mut previews);
        assert!(text.contains("ls -lah --color"), "{text}");
        assert!(text.contains("release.tar.gz"), "{text}");
        assert!(text.contains("· modified"), "{text}");
    }
}
