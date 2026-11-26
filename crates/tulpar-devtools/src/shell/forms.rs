//! HTML Form Controls, Focus Management, Caret, Selection, and IME Composition.
//! Implements painted form controls for input, textarea, select, button, checkbox, and radio.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextInputType {
    Text,
    Password,
    Email,
    Number,
    Search,
    Url,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectOption {
    pub value: String,
    pub text: String,
    pub disabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ButtonType {
    Submit,
    Reset,
    Button,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormControlType {
    TextInput { input_type: TextInputType },
    TextArea { rows: usize, cols: usize },
    Checkbox,
    RadioButton { group: String },
    Select { options: Vec<SelectOption> },
    Button { button_type: ButtonType },
}

/// Active IME composition state for multilingual input (e.g. CJK, Turkish, Arabic).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ImeState {
    #[default]
    None,
    Composing {
        preedit_string: String,
        cursor_pos: usize,
    },
    Committed {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormControl {
    pub id: String,
    pub name: String,
    pub control_type: FormControlType,
    pub value: String,
    pub checked: bool,
    pub disabled: bool,
    pub readonly: bool,
    pub required: bool,
    pub tabindex: i32,
    pub focused: bool,
    pub caret_position: usize,
    pub selection: Option<(usize, usize)>, // (start, end)
    pub validation_error: Option<String>,
}

impl FormControl {
    pub fn new_text_input(
        id: impl Into<String>,
        name: impl Into<String>,
        input_type: TextInputType,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            control_type: FormControlType::TextInput { input_type },
            value: String::new(),
            checked: false,
            disabled: false,
            readonly: false,
            required: false,
            tabindex: 0,
            focused: false,
            caret_position: 0,
            selection: None,
            validation_error: None,
        }
    }

    pub fn new_checkbox(id: impl Into<String>, name: impl Into<String>, checked: bool) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            control_type: FormControlType::Checkbox,
            value: "on".to_string(),
            checked,
            disabled: false,
            readonly: false,
            required: false,
            tabindex: 0,
            focused: false,
            caret_position: 0,
            selection: None,
            validation_error: None,
        }
    }

    pub fn new_radio(
        id: impl Into<String>,
        name: impl Into<String>,
        group: impl Into<String>,
        checked: bool,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            control_type: FormControlType::RadioButton {
                group: group.into(),
            },
            value: "on".to_string(),
            checked,
            disabled: false,
            readonly: false,
            required: false,
            tabindex: 0,
            focused: false,
            caret_position: 0,
            selection: None,
            validation_error: None,
        }
    }

    pub fn new_button(
        id: impl Into<String>,
        label: impl Into<String>,
        button_type: ButtonType,
    ) -> Self {
        Self {
            id: id.into(),
            name: String::new(),
            control_type: FormControlType::Button { button_type },
            value: label.into(),
            checked: false,
            disabled: false,
            readonly: false,
            required: false,
            tabindex: 0,
            focused: false,
            caret_position: 0,
            selection: None,
            validation_error: None,
        }
    }

    pub fn insert_text(&mut self, text: &str) {
        if self.readonly || self.disabled {
            return;
        }

        // If selection exists, replace selection
        if let Some((start, end)) = self.selection {
            let (s, e) = (start.min(end), start.max(end));
            let s_byte = self.char_to_byte_offset(s);
            let e_byte = self.char_to_byte_offset(e);
            self.value.replace_range(s_byte..e_byte, text);
            self.caret_position = s + text.chars().count();
            self.selection = None;
        } else {
            let byte_offset = self.char_to_byte_offset(self.caret_position);
            self.value.insert_str(byte_offset, text);
            self.caret_position += text.chars().count();
        }
    }

    pub fn handle_backspace(&mut self) {
        if self.readonly || self.disabled {
            return;
        }

        if let Some((start, end)) = self.selection {
            let (s, e) = (start.min(end), start.max(end));
            let s_byte = self.char_to_byte_offset(s);
            let e_byte = self.char_to_byte_offset(e);
            self.value.replace_range(s_byte..e_byte, "");
            self.caret_position = s;
            self.selection = None;
        } else if self.caret_position > 0 {
            let prev_idx = self.caret_position - 1;
            let start_byte = self.char_to_byte_offset(prev_idx);
            let end_byte = self.char_to_byte_offset(self.caret_position);
            self.value.replace_range(start_byte..end_byte, "");
            self.caret_position = prev_idx;
        }
    }

    pub fn handle_delete(&mut self) {
        if self.readonly || self.disabled {
            return;
        }

        if let Some((start, end)) = self.selection {
            let (s, e) = (start.min(end), start.max(end));
            let s_byte = self.char_to_byte_offset(s);
            let e_byte = self.char_to_byte_offset(e);
            self.value.replace_range(s_byte..e_byte, "");
            self.caret_position = s;
            self.selection = None;
        } else {
            let char_count = self.value.chars().count();
            if self.caret_position < char_count {
                let start_byte = self.char_to_byte_offset(self.caret_position);
                let end_byte = self.char_to_byte_offset(self.caret_position + 1);
                self.value.replace_range(start_byte..end_byte, "");
            }
        }
    }

    pub fn move_caret_left(&mut self, select: bool) {
        if self.caret_position > 0 {
            let old_pos = self.caret_position;
            self.caret_position -= 1;
            if select {
                let anchor = self.selection.map(|(a, _)| a).unwrap_or(old_pos);
                self.selection = Some((anchor, self.caret_position));
            } else {
                self.selection = None;
            }
        } else if !select {
            self.selection = None;
        }
    }

    pub fn move_caret_right(&mut self, select: bool) {
        let char_count = self.value.chars().count();
        if self.caret_position < char_count {
            let old_pos = self.caret_position;
            self.caret_position += 1;
            if select {
                let anchor = self.selection.map(|(a, _)| a).unwrap_or(old_pos);
                self.selection = Some((anchor, self.caret_position));
            } else {
                self.selection = None;
            }
        } else if !select {
            self.selection = None;
        }
    }

    pub fn validate(&mut self) -> bool {
        if self.required {
            match &self.control_type {
                FormControlType::Checkbox if !self.checked => {
                    self.validation_error = Some("Please check this required box.".to_string());
                    return false;
                }
                FormControlType::TextInput { .. } | FormControlType::TextArea { .. }
                    if self.value.trim().is_empty() =>
                {
                    self.validation_error = Some("Please fill in this required field.".to_string());
                    return false;
                }
                _ => {}
            }
        }

        if let FormControlType::TextInput { input_type } = self.control_type {
            if input_type == TextInputType::Email
                && !self.value.is_empty()
                && !self.value.contains('@')
            {
                self.validation_error =
                    Some("Please include an '@' in the email address.".to_string());
                return false;
            }
        }

        self.validation_error = None;
        true
    }

    fn char_to_byte_offset(&self, char_idx: usize) -> usize {
        self.value
            .char_indices()
            .nth(char_idx)
            .map(|(idx, _)| idx)
            .unwrap_or(self.value.len())
    }
}

/// Form Manager coordinating controls, tab navigation, and form validation/submission.
#[derive(Debug, Clone, Default)]
pub struct FormManager {
    controls: HashMap<String, FormControl>,
    focused_id: Option<String>,
    pub ime_state: ImeState,
}

impl FormManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_control(&mut self, control: FormControl) {
        self.controls.insert(control.id.clone(), control);
    }

    pub fn get_control(&self, id: &str) -> Option<&FormControl> {
        self.controls.get(id)
    }

    pub fn get_control_mut(&mut self, id: &str) -> Option<&mut FormControl> {
        self.controls.get_mut(id)
    }

    pub fn set_focus(&mut self, id: &str) -> bool {
        if !self.controls.contains_key(id) {
            return false;
        }

        // Unfocus previous
        if let Some(ref prev_id) = self.focused_id {
            if let Some(prev) = self.controls.get_mut(prev_id) {
                prev.focused = false;
            }
        }

        if let Some(ctrl) = self.controls.get_mut(id) {
            if !ctrl.disabled {
                ctrl.focused = true;
                self.focused_id = Some(id.to_string());
                return true;
            }
        }

        false
    }

    pub fn focused_control(&self) -> Option<&FormControl> {
        self.focused_id
            .as_ref()
            .and_then(|id| self.controls.get(id))
    }

    pub fn focused_control_mut(&mut self) -> Option<&mut FormControl> {
        let id = self.focused_id.clone()?;
        self.controls.get_mut(&id)
    }

    /// Moves focus to the next focusable control according to tabindex order.
    pub fn focus_next(&mut self) -> bool {
        let mut focusable: Vec<(i32, String)> = self
            .controls
            .values()
            .filter(|c| !c.disabled && c.tabindex >= 0)
            .map(|c| (c.tabindex, c.id.clone()))
            .collect();

        if focusable.is_empty() {
            return false;
        }

        focusable.sort_by_key(|(ti, _)| *ti);

        let next_id = match &self.focused_id {
            Some(cur_id) => {
                let current_idx = focusable
                    .iter()
                    .position(|(_, id)| id == cur_id)
                    .unwrap_or(0);
                let next_idx = (current_idx + 1) % focusable.len();
                focusable[next_idx].1.clone()
            }
            None => focusable[0].1.clone(),
        };

        self.set_focus(&next_id)
    }

    /// Handles keyboard event on the currently focused control.
    pub fn handle_key(&mut self, key: &str, shift: bool, ctrl: bool) -> bool {
        let focused_id = match self.focused_id.clone() {
            Some(id) => id,
            None => return false,
        };

        let control = match self.controls.get_mut(&focused_id) {
            Some(c) => c,
            None => return false,
        };

        match key {
            "Backspace" => {
                control.handle_backspace();
                true
            }
            "Delete" => {
                control.handle_delete();
                true
            }
            "ArrowLeft" => {
                control.move_caret_left(shift);
                true
            }
            "ArrowRight" => {
                control.move_caret_right(shift);
                true
            }
            "Home" => {
                control.caret_position = 0;
                control.selection = None;
                true
            }
            "End" => {
                control.caret_position = control.value.chars().count();
                control.selection = None;
                true
            }
            " " => {
                // Space toggles checkbox or activates radio button
                match &control.control_type {
                    FormControlType::Checkbox => {
                        control.checked = !control.checked;
                        true
                    }
                    FormControlType::RadioButton { group } => {
                        let group_name = group.clone();
                        control.checked = true;
                        // Uncheck other radios in the same group
                        for (other_id, other) in &mut self.controls {
                            if other_id != &focused_id {
                                if let FormControlType::RadioButton { group: other_g } =
                                    &other.control_type
                                {
                                    if other_g == &group_name {
                                        other.checked = false;
                                    }
                                }
                            }
                        }
                        true
                    }
                    _ => {
                        if !ctrl {
                            control.insert_text(" ");
                            true
                        } else {
                            false
                        }
                    }
                }
            }
            text if text.chars().count() == 1 && !ctrl => {
                control.insert_text(text);
                true
            }
            _ => false,
        }
    }

    /// Updates IME composition status.
    pub fn update_ime_composition(&mut self, text: &str, cursor_pos: usize) {
        self.ime_state = ImeState::Composing {
            preedit_string: text.to_string(),
            cursor_pos,
        };
    }

    /// Commits the active IME composition string into the focused control.
    pub fn commit_ime_composition(&mut self, text: &str) {
        if let Some(control) = self.focused_control_mut() {
            control.insert_text(text);
        }
        self.ime_state = ImeState::Committed {
            text: text.to_string(),
        };
    }

    /// Validates all form controls, returns true if entire form is valid.
    pub fn validate_all(&mut self) -> bool {
        let mut all_valid = true;
        for control in self.controls.values_mut() {
            if !control.validate() {
                all_valid = false;
            }
        }
        all_valid
    }
}
