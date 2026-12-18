//! Settings → Görünüm → Renk seti (C# `ColorSetEditorViewModel`): the sets to choose from, the colors of the chosen
//! one, import, export and delete. Changes go to the [`ColorSetLibrary`], which the windows follow at once; the chosen
//! set's name is kept in the preferences (empty for the default).

use super::color_math::readability;
use super::library::ColorSetLibrary;
use super::{default_palette, Palette, KEYS};
use crate::format::{culture, Culture};
use crate::model::Model;
use crate::preferences::UserPreferences;
use crate::strings::{fmt, text, S};
use std::path::Path;

/// One color of the set: its light and dark value (None: an unset accent, "Varsayılan vurgu").
#[derive(Debug, Clone, PartialEq)]
pub struct ColorRow {
    pub key: &'static str,
    pub label: String,
    pub light: Option<String>,
    pub dark: Option<String>,
}

/// A readability note under the color picker: green when the color reads, a warning when not.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorNote {
    pub ok: bool,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditorState {
    /// The last import, export, save or delete failure, shown above the colors; None when the last one worked.
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct ColorSetEditor {
    library: ColorSetLibrary,
    preferences: Model<UserPreferences>,
    state: Model<EditorState>,
}

impl ColorSetEditor {
    pub fn new(library: ColorSetLibrary, preferences: Model<UserPreferences>) -> ColorSetEditor {
        ColorSetEditor { library, preferences, state: Model::new(EditorState::default()) }
    }

    pub fn library(&self) -> &ColorSetLibrary {
        &self.library
    }

    pub fn state(&self) -> &Model<EditorState> {
        &self.state
    }

    pub fn sets(&self) -> Vec<Palette> {
        self.library.sets()
    }

    /// The set in use.
    pub fn selected(&self) -> Palette {
        self.library.current()
    }

    /// Every color of the chosen set, in the order of [`KEYS`].
    pub fn rows(&self) -> Vec<ColorRow> {
        let set = self.selected();
        KEYS.iter()
            .map(|key| ColorRow {
                key,
                label: label(key).to_owned(),
                light: set.get(false, key).map(str::to_owned),
                dark: set.get(true, key).map(str::to_owned),
            })
            .collect()
    }

    /// Applies the named set.
    pub fn select(&self, name: &str) {
        self.library.select(Some(name));
        self.remember();
    }

    /// Changes one color of the chosen set (None: the default accent). A built-in set is copied first, and the copy
    /// becomes the chosen set; the same color changes nothing.
    pub fn set_color(&self, key: &str, dark: bool, value: Option<&str>) {
        let set = self.selected();
        let changed = set.with(dark, key, value);
        if changed == set {
            return;
        }
        let result = self.library.update(changed);
        self.told(result.map(|_| ()).map_err(|e| fmt(S::Settings_ColorSetExportFailed, &[&e])));
        self.remember();
    }

    pub fn import(&self, path: &Path) {
        let result = self.library.import(path);
        self.told(result.map(|_| ()).map_err(|e| fmt(S::Settings_ColorSetImportFailed, &[&e])));
        self.remember();
    }

    pub fn export(&self, path: &Path) {
        let result = self.library.export(&self.selected(), path);
        self.told(result.map_err(|e| fmt(S::Settings_ColorSetExportFailed, &[&e])));
    }

    /// Only the user's own sets can be deleted; the built-in ones are never changed.
    pub fn can_delete(&self) -> bool {
        !self.selected().is_built_in()
    }

    pub fn delete(&self) {
        if !self.can_delete() {
            return;
        }
        let result = self.library.delete(&self.selected());
        self.told(result.map_err(|e| fmt(S::Settings_ColorSetDeleteFailed, &[&e])));
        self.remember();
    }

    /// The readability note for a color of the chosen set, measured against its counterpart in the same set; None for
    /// colors without a check and for the default accent. The ratios in the interface's language ("6,3").
    pub fn note(&self, key: &str, dark: bool, value: Option<&str>) -> Option<ColorNote> {
        let r = readability(&self.selected(), key, dark, value?)?;
        Some(if r.ok {
            ColorNote { ok: true, text: fmt(S::Settings_ColorReadable, &[&ratio(r.ratio)]) }
        } else {
            ColorNote { ok: false, text: fmt(S::Settings_ColorHardToRead, &[&ratio(r.ratio), &ratio(r.minimum)]) }
        })
    }

    pub fn dismiss_error(&self) {
        self.told(Ok(()));
    }

    fn told(&self, result: Result<(), String>) {
        let error = result.err();
        if self.state.read(|s| s.error != error) {
            self.state.update(|s| s.error = error);
        }
    }

    /// The chosen set's name in the preferences; empty for the default.
    fn remember(&self) {
        let current = self.selected().name;
        let name = if current == default_palette().name { String::new() } else { current };
        if self.preferences.read(|p| p.color_set != name) {
            self.preferences.update(|p| p.color_set = name);
        }
    }
}

/// One decimal, cut rather than rounded (4.498 is "4,4", never "4,5" next to a minimum of 4,5), in the culture's way.
fn ratio(value: f64) -> String {
    let cut = (value * 10.0).floor() / 10.0;
    let shown = format!("{cut:.1}");
    if culture() == Culture::Tr { shown.replace('.', ",") } else { shown }
}

/// The color's name in the editor.
pub fn label(key: &str) -> &'static str {
    text(match key {
        "accent" => S::Settings_ColorAccent,
        "statusBusy" => S::Settings_ColorStatusBusy,
        "statusTentative" => S::Settings_ColorStatusTentative,
        "statusAway" => S::Settings_ColorStatusAway,
        "statusFree" => S::Settings_ColorStatusFree,
        "statusCancelled" => S::Settings_ColorStatusCancelled,
        "importance" => S::Settings_ColorImportance,
        "nowLine" => S::Settings_ColorNowLine,
        "messageBackground" => S::Settings_ColorMessageBackground,
        "bgBase" => S::Settings_LinuxColor_bgBase,
        "bgA" => S::Settings_LinuxColor_bgA,
        "bgB" => S::Settings_LinuxColor_bgB,
        "bgC" => S::Settings_LinuxColor_bgC,
        "panel" => S::Settings_LinuxColor_panel,
        "panelSolid" => S::Settings_LinuxColor_panelSolid,
        "panelEdge" => S::Settings_LinuxColor_panelEdge,
        "field" => S::Settings_LinuxColor_field,
        "text" => S::Settings_LinuxColor_text,
        "muted" => S::Settings_LinuxColor_muted,
        "icon" => S::Settings_LinuxColor_icon,
        "line" => S::Settings_LinuxColor_line,
        "onAccent" => S::Settings_LinuxColor_onAccent,
        "accentSoft" => S::Settings_LinuxColor_accentSoft,
        "accentText" => S::Settings_LinuxColor_accentText,
        "hover" => S::Settings_LinuxColor_hover,
        "selection" => S::Settings_LinuxColor_selection,
        "unread" => S::Settings_LinuxColor_unread,
        "unreadSoft" => S::Settings_LinuxColor_unreadSoft,
        "messageText" => S::Settings_LinuxColor_messageText,
        "success" => S::Settings_LinuxColor_success,
        "warningBackground" => S::Settings_LinuxColor_warningBackground,
        _ => S::Settings_LinuxColor_warningText,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;
    use crate::theme::{builtin, parse};

    struct Setup {
        dir: TestDir,
        vm: ColorSetEditor,
        prefs: Model<UserPreferences>,
    }

    fn setup() -> Setup {
        let dir = TestDir::new();
        let prefs = Model::new(UserPreferences::default());
        let vm = ColorSetEditor::new(ColorSetLibrary::new(Some(dir.path().join("ColorSets"))), prefs.clone());
        Setup { dir, vm, prefs }
    }

    impl Setup {
        fn outside(&self, name: &str, text: &str) -> std::path::PathBuf {
            let path = self.dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        }

        fn color_set_pref(&self) -> String {
            self.prefs.read(|p| p.color_set.clone())
        }

        fn error(&self) -> Option<String> {
            self.vm.state().read(|s| s.error.clone())
        }

        fn row(&self, key: &str) -> ColorRow {
            self.vm.rows().into_iter().find(|r| r.key == key).unwrap()
        }
    }

    #[test]
    fn starts_with_the_current_set_and_the_rows_in_key_order() {
        let s = setup();
        assert_eq!(&s.vm.selected(), default_palette());
        assert_eq!(s.vm.rows().iter().map(|r| r.key).collect::<Vec<_>>(), KEYS);
        let rows = s.vm.rows();
        assert_eq!(rows[0].label, "Vurgu");
        assert_eq!(rows[0].light.as_deref(), Some("#2F6BFF"));
        assert_eq!(rows[9].label, text(S::Settings_LinuxColor_bgBase));
        assert_eq!(rows.last().unwrap().dark.as_deref(), Some(default_palette().dark["warningText"].as_str()));
        assert_eq!(s.vm.sets().len(), builtin().len());
    }

    #[test]
    fn choosing_a_set_selects_it_and_stores_the_preference() {
        let s = setup();
        s.vm.select("Lagün");
        assert_eq!(s.vm.library().current().name, "Lagün");
        assert_eq!(s.color_set_pref(), "Lagün");
        assert_eq!(s.vm.rows()[0].light.as_deref(), Some(builtin()[1].light["accent"].as_str()));
        s.vm.select("Buzul");
        assert_eq!(s.color_set_pref(), "");
    }

    #[test]
    fn changing_a_built_in_selects_its_copy() {
        let s = setup();
        s.vm.set_color("statusBusy", true, Some("#123456"));
        assert_eq!(s.vm.selected().name, "Buzul (özel)");
        assert_eq!(s.color_set_pref(), "Buzul (özel)");
        assert!(s.vm.sets().iter().any(|p| p.name == "Buzul (özel)"));
        assert_eq!(s.row("statusBusy").dark.as_deref(), Some("#123456"));
        assert!(s.vm.can_delete());
    }

    #[test]
    fn editing_the_copy_again_keeps_one_copy() {
        let s = setup();
        s.vm.set_color("statusBusy", true, Some("#123456"));
        s.vm.set_color("statusBusy", false, Some("#654321"));
        s.vm.set_color("accent", false, Some("#0d60b2"));
        s.vm.set_color("accent", false, None);
        assert_eq!(s.vm.sets().len(), builtin().len() + 1);
        let current = s.vm.library().current();
        assert_eq!(current.get(false, "statusBusy"), Some("#654321"));
        assert_eq!(current.get(false, "accent"), None);
        assert_eq!(s.row("accent").light, None);
    }

    #[test]
    fn the_same_color_changes_nothing() {
        let s = setup();
        s.vm.set_color("statusBusy", true, Some(&default_palette().dark["statusBusy"].to_lowercase()));
        assert_eq!(&s.vm.selected(), default_palette());
        assert_eq!(s.vm.sets().len(), builtin().len());
    }

    #[test]
    fn import_error_names_the_key() {
        let s = setup();
        s.vm.import(&s.outside("bad.json", r#"{ "dark": { "statusBusy": "red" } }"#));
        let error = s.error().unwrap();
        assert!(error.contains("dark.statusBusy"), "{error}");
        assert!(error.starts_with("Renk seti okunamadı"), "{error}");
        assert_eq!(&s.vm.selected(), default_palette());
    }

    #[test]
    fn import_selects_the_new_set_and_clears_the_error() {
        let s = setup();
        s.vm.import(&s.outside("bad.json", "nope"));
        assert!(s.error().is_some());
        s.vm.import(&s.outside("good.json", r##"{ "name": "Gece", "dark": { "accent": "#6CB8F6" } }"##));
        assert_eq!(s.error(), None);
        assert_eq!(s.vm.selected().name, "Gece");
        assert_eq!(s.color_set_pref(), "Gece");
        assert_eq!(s.vm.rows()[0].dark.as_deref(), Some("#6CB8F6"));
    }

    #[test]
    fn delete_hidden_for_built_ins_and_returns_to_buzul() {
        let s = setup();
        assert!(!s.vm.can_delete());
        s.vm.set_color("nowLine", false, Some("#111111"));
        s.vm.delete();
        assert_eq!(&s.vm.selected(), default_palette());
        assert_eq!(s.vm.sets().len(), builtin().len());
        assert_eq!(s.color_set_pref(), "");
        assert!(!s.vm.can_delete());
    }

    #[test]
    fn export_writes_the_selected_set() {
        let s = setup();
        s.vm.select("Lagün");
        let path = s.dir.path().join("out.json");
        s.vm.export(&path);
        assert_eq!(parse(&std::fs::read_to_string(&path).unwrap()).unwrap(), builtin()[1]);
    }

    #[test]
    fn a_failed_save_is_an_error_not_a_crash() {
        let s = setup();
        s.vm.set_color("nowLine", false, Some("#111111"));
        let sets = s.dir.path().join("ColorSets");
        std::fs::remove_dir_all(&sets).unwrap();
        std::fs::write(&sets, "a file where the folder was").unwrap();
        s.vm.set_color("nowLine", false, Some("#222222"));
        let error = s.error().unwrap();
        assert!(error.starts_with("Renk seti kaydedilemedi"), "{error}");
        s.vm.dismiss_error();
        assert_eq!(s.error(), None);
    }

    #[test]
    fn notes_for_checked_keys_only() {
        crate::format::set_culture(Culture::Tr);
        let s = setup();
        assert_eq!(s.vm.note("statusBusy", false, Some("#FFFF00")), None);
        assert_eq!(s.vm.note("accent", false, Some("#0D60B2")).unwrap().text, "Okunur (6,3 : 1)");
        let warning = s.vm.note("accent", false, Some("#FFD800")).unwrap();
        assert!(!warning.ok);
        assert!(warning.text.contains("4,5 : 1"), "{}", warning.text);
        assert_eq!(s.vm.note("accent", false, None), None);
        let mark = s.vm.note("importance", false, Some("#FFE0E0")).unwrap();
        assert!(mark.text.contains("3,0 : 1"), "{}", mark.text);
    }

    #[test]
    fn ratios_are_cut_to_one_decimal() {
        crate::format::set_culture(Culture::Tr);
        assert_eq!(ratio(4.498), "4,4");
        assert_eq!(ratio(21.0), "21,0");
    }
}
