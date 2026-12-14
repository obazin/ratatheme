//! Typing into the selected colour's fields: each change shows live, Enter
//! keeps them as one undoable step, Esc puts the colour back.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::{Application, Mode, StatusKind};
use crate::editor::{Field, Form};

impl Application {
    pub(super) fn open_editor(&mut self, focused: Field) {
        let colour = self.theme().palette[self.selected_colour];
        let form = Form::new(focused, colour, self.selected_oklch(), self.theme().palette);
        self.mode = Mode::Edit(Box::new(form));
    }

    /// Tab and Enter apply the focused field; Esc returns to the palette as
    /// it was when the editor opened.
    pub(super) fn handle_edit_key(&mut self, key: KeyEvent, mut form: Box<Form>) {
        match key.code {
            KeyCode::Esc => return self.cancel_editing(&form),
            KeyCode::Enter if self.apply_field(&mut form) => return self.finish_editing(&form),
            KeyCode::Tab | KeyCode::Down if self.apply_field(&mut form) => form.move_focus(1),
            KeyCode::BackTab | KeyCode::Up if self.apply_field(&mut form) => form.move_focus(-1),
            KeyCode::Backspace => form.erase(),
            KeyCode::Char(character) => form.type_character(character),
            _ => {}
        }
        self.mode = Mode::Edit(form);
    }

    fn cancel_editing(&mut self, form: &Form) {
        self.edited_mut().current.palette = *form.original();
        self.adjustment = None;
        self.mode = Mode::Normal;
    }

    fn finish_editing(&mut self, form: &Form) {
        self.edited_mut().record_change_from(*form.original());
        self.mode = Mode::Normal;
    }

    /// Applies the focused field to the selected colour and rewrites the
    /// others from the result. False, with an error, if it does not parse.
    fn apply_field(&mut self, form: &mut Form) -> bool {
        let field = form.focused();
        let name = self.selected_colour;
        let colour = self.theme().palette[name];
        let oklch = self.selected_oklch();
        let text = form.text(field);
        // An untouched field would round the colour to its displayed precision.
        if text == field.format(colour, oklch) {
            return true;
        }
        match field.parse(text, colour, oklch) {
            Ok((result, precise)) => {
                self.edited_mut().current.palette[name] = result;
                self.remember_adjustment(None, precise, result);
                form.fill(result, precise);
                self.status = None;
                true
            }
            Err(error) => {
                self.set_status(StatusKind::Error, error);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{editing, fixture, press};
    use super::*;
    use crate::palette::ColourName;
    use crate::theme::tests::antarctic_night;

    #[test]
    fn a_typed_hex_value_replaces_the_colour() {
        let mut application = fixture(vec![antarctic_night()]).application;
        press(&mut application, "\n");
        assert_eq!(editing(&application).focused(), Field::Hex);
        assert_eq!(editing(&application).text(Field::Hex), "#f0e4d8");
        press(&mut application, "ABCDEz1\n");
        assert_eq!(application.mode(), &Mode::Normal);
        assert_eq!(
            application.theme().palette[ColourName::Rosewater].to_hex(),
            "#abcde1"
        );

        press(&mut application, "\n\u{8}\u{8}\n");
        assert_eq!(
            editing(&application).text(Field::Hex),
            "#abcd",
            "an incomplete value stays in the editor"
        );
        assert_eq!(application.status().unwrap().kind, StatusKind::Error);
        press(&mut application, "\u{1b}");
        assert_eq!(
            application.theme().palette[ColourName::Rosewater].to_hex(),
            "#abcde1"
        );
    }

    #[test]
    fn each_field_applies_live_and_undoes_as_one_edit() {
        let mut application = fixture(vec![antarctic_night()]).application;
        let before = application.theme().palette[ColourName::Rosewater];
        press(&mut application, "\n\t0\t");
        assert_eq!(editing(&application).focused(), Field::Green);
        assert_eq!(
            application.theme().palette[ColourName::Rosewater].to_hex(),
            "#00e4d8",
            "tab applies the red field"
        );
        assert_eq!(editing(&application).text(Field::Hex), "#00e4d8");

        press(&mut application, "\t\t0.5\t");
        assert_eq!(editing(&application).focused(), Field::Chroma);
        assert_eq!(application.selected_oklch().lightness, 0.5);
        assert_eq!(editing(&application).text(Field::Lightness), "0.500");
        press(&mut application, "\n");
        assert_eq!(application.mode(), &Mode::Normal);
        assert_eq!(application.selected_oklch().lightness, 0.5);
        let typed = application.theme().palette[ColourName::Rosewater];

        press(&mut application, "Lu");
        assert_eq!(
            application.theme().palette[ColourName::Rosewater],
            typed,
            "a nudge after typing undoes on its own"
        );
        press(&mut application, "u");
        assert_eq!(application.theme().palette[ColourName::Rosewater], before);
        assert!(!application.edited().is_modified());
    }

    #[test]
    fn escape_returns_to_the_colour_before_editing() {
        let mut application = fixture(vec![antarctic_night()]).application;
        let before = application.theme().palette[ColourName::Rosewater];
        press(&mut application, "\t\te");
        assert_eq!(editing(&application).focused(), Field::Hue);
        press(&mut application, "200\t");
        assert_ne!(application.theme().palette[ColourName::Rosewater], before);
        press(&mut application, "\u{1b}");
        assert_eq!(application.theme().palette[ColourName::Rosewater], before);
        assert!(!application.edited().is_modified());
    }
}
