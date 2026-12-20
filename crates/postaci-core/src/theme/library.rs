//! The color sets Postacı knows (C# `ColorSetLibrary`): the built-in ones and the user's own, each a JSON file in one
//! folder (`ColorSets` in the config folder). Holds the current set; windows redraw when it changes. A file that
//! cannot be read is skipped and logged by name, so a broken or hostile file never keeps the app from starting.


use super::{builtin, default_palette, parse, Palette};
use crate::format::{culture, Culture};
use crate::model::Model;
use crate::strings::{fmt, text, S};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Largest set file read or imported; a set is well under 4 KB.
pub const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Longest set name shown, in letters.
pub const MAX_NAME_LENGTH: usize = 60;

/// Where a skipped file is told: operation, detail (the file's name and why).
pub type Log = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// The sets and the current one.
#[derive(Clone, PartialEq)]
pub struct LibraryState {
    /// The built-in sets, then the user's by name.
    pub sets: Vec<Palette>,
    pub current: Palette,
    /// The user's sets and their files.
    user: Vec<(Palette, PathBuf)>,
}

/// The user's color sets on disk and the one in use. Clones share the same library.
#[derive(Clone)]
pub struct ColorSetLibrary {
    dir: Option<PathBuf>,
    state: Model<LibraryState>,
}

/// The same library (or a clone of it): what a component's properties compare.
impl PartialEq for ColorSetLibrary {
    fn eq(&self, other: &Self) -> bool {
        self.state == other.state
    }
}

impl ColorSetLibrary {
    /// Reads the folder's sets (none without a folder, or when it does not exist yet); Buzul is current.
    pub fn new(dir: Option<PathBuf>) -> ColorSetLibrary {
        ColorSetLibrary::with_log(dir, Arc::new(crate::diagnostics::log))
    }

    pub fn with_log(dir: Option<PathBuf>, log: Log) -> ColorSetLibrary {
        let mut user: Vec<(Palette, PathBuf)> = Vec::new();
        if let Some(dir) = &dir {
            let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
                .map(|entries| entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
                .unwrap_or_default();
            files.sort();
            for path in files {
                match read(&path) {
                    Ok(set) => {
                        let name = unique_name(&set.name, &user);
                        user.push((Palette { name, ..set }, path));
                    }
                    Err(why) => {
                        let file = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                        log("color_set_skipped", &format!("{file}: {}", why.kind()));
                    }
                }
            }
        }
        let state = LibraryState { sets: all_sets(&user), current: default_palette().clone(), user };
        ColorSetLibrary { dir, state: Model::new(state) }
    }

    /// Watched by the windows: a change of the current set redraws them.
    pub fn state(&self) -> &Model<LibraryState> {
        &self.state
    }

    pub fn sets(&self) -> Vec<Palette> {
        self.state.read(|s| s.sets.clone())
    }

    pub fn current(&self) -> Palette {
        self.state.read(|s| s.current.clone())
    }

    /// Makes the named set current; an unknown name (a deleted file, an empty preference) is Buzul.
    pub fn select(&self, name: Option<&str>) {
        let set = self.state.read(|s| name.and_then(|n| find(&s.sets, n)).cloned()).unwrap_or_else(|| default_palette().clone());
        self.set_current(set);
    }

    /// Reads a set file, stores it under a free name and makes it current. The error is the text to show: too large,
    /// unreadable, or the bad key ("dark.statusBusy").
    pub fn import(&self, path: &Path) -> Result<Palette, String> {
        let set = read(path).map_err(|e| e.to_string())?;
        let set = Palette { name: self.unique_name(&set.name), ..set };
        self.add(set.clone()).map_err(|e| e.to_string())?;
        self.set_current(set.clone());
        Ok(set)
    }

    pub fn export(&self, set: &Palette, path: &Path) -> io::Result<()> {
        std::fs::write(path, set.to_json())
    }

    /// Stores a changed set. A built-in set is never changed: the first change makes a copy ("Buzul (özel)"), which
    /// becomes current and is returned. The current set is replaced, and the windows redraw.
    pub fn update(&self, set: Palette) -> io::Result<Palette> {
        if set.is_built_in() {
            let copy = Palette { name: self.copy_name(&set.name), ..set };
            self.add(copy.clone())?;
            self.set_current(copy.clone());
            return Ok(copy);
        }
        let path = self.state.read(|s| s.user.iter().find(|(p, _)| same(&p.name, &set.name)).map(|(_, path)| path.clone()));
        let path = path.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("Unknown color set: {}", set.name)))?;
        std::fs::write(&path, set.to_json())?;
        self.state.update(|s| {
            for entry in s.user.iter_mut().filter(|(p, _)| same(&p.name, &set.name)) {
                entry.0 = set.clone();
            }
            s.sets = all_sets(&s.user);
            if same(&s.current.name, &set.name) {
                s.current = set.clone();
            }
        });
        Ok(set)
    }

    /// Removes one of the user's sets and its file; when it was current, Buzul is.
    pub fn delete(&self, set: &Palette) -> io::Result<()> {
        let path = self.state.read(|s| s.user.iter().find(|(p, _)| same(&p.name, &set.name)).map(|(_, path)| path.clone()));
        let path = path.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, format!("Only the user's own color sets can be deleted: {}", set.name)))?;
        std::fs::remove_file(&path)?;
        self.state.update(|s| {
            s.user.retain(|(p, _)| !same(&p.name, &set.name));
            s.sets = all_sets(&s.user);
            if same(&s.current.name, &set.name) {
                s.current = default_palette().clone();
            }
        });
        Ok(())
    }

    /// The name, or the name with " (2)", " (3)"… when a set already has it.
    pub fn unique_name(&self, wanted: &str) -> String {
        self.state.read(|s| unique_name(wanted, &s.user))
    }

    /// A name as shown: without control characters, trimmed, at most [`MAX_NAME_LENGTH`] letters; empty is
    /// "Renk seti".
    pub fn clean_name(name: &str) -> String {
        let clean: String = name.chars().filter(|c| !c.is_control()).collect();
        let clean: String = clean.trim().chars().take(MAX_NAME_LENGTH).collect();
        let clean = clean.trim_end();
        if clean.is_empty() { text(S::Settings_ColorSetUnnamed).to_owned() } else { clean.to_owned() }
    }

    /// "Buzul (özel)", then "Buzul (özel 2)"…
    pub fn copy_name(&self, original: &str) -> String {
        self.state.read(|s| {
            let mut name = fmt(S::Settings_ColorSetCopy, &[&original]);
            let mut n = 2;
            while find(&s.sets, &name).is_some() {
                name = fmt(S::Settings_ColorSetCopyNumbered, &[&original, &n]);
                n += 1;
            }
            name
        })
    }

    fn set_current(&self, set: Palette) {
        if self.state.read(|s| s.current == set) {
            return;
        }
        self.state.update(|s| s.current = set);
    }

    fn add(&self, set: Palette) -> io::Result<()> {
        let dir = self.dir.as_ref().ok_or_else(|| io::Error::other("This color set library has no folder."))?;
        std::fs::create_dir_all(dir)?;
        let path = free_path(dir, &set.name);
        std::fs::write(&path, set.to_json())?;
        self.state.update(|s| {
            s.user.push((set, path));
            s.sets = all_sets(&s.user);
        });
        Ok(())
    }
}

fn all_sets(user: &[(Palette, PathBuf)]) -> Vec<Palette> {
    let mut mine: Vec<Palette> = user.iter().map(|(p, _)| p.clone()).collect();
    mine.sort_by(|a, b| culture().compare_text(&a.name, &b.name));
    let mut sets = builtin();
    sets.extend(mine);
    sets
}

fn unique_name(wanted: &str, user: &[(Palette, PathBuf)]) -> String {
    let taken = |name: &str| builtin().iter().chain(user.iter().map(|(p, _)| p)).any(|p| same(&p.name, name));
    if !taken(wanted) {
        return wanted.to_owned();
    }
    (2..).map(|n| format!("{wanted} ({n})")).find(|name| !taken(name)).unwrap_or_default()
}

fn find<'a>(sets: &'a [Palette], name: &str) -> Option<&'a Palette> {
    if name.is_empty() {
        return None;
    }
    sets.iter().find(|p| same(&p.name, name))
}

/// The same name, case aside, in the interface's culture (Turkish: I/ı and İ/i).
fn same(a: &str, b: &str) -> bool {
    a.chars().map(lower).eq(b.chars().map(lower))
}

fn lower(c: char) -> char {
    match (culture(), c) {
        (Culture::Tr, 'I') => 'ı',
        (Culture::Tr, 'İ') => 'i',
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

/// A set file: only a regular file, at most [`MAX_FILE_BYTES`] (a link to a device or a huge file is refused before
/// it is read whole), its name cleaned.
fn read(path: &Path) -> io::Result<Palette> {
    let file = std::fs::File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"));
    }
    let mut json = String::new();
    file.take(MAX_FILE_BYTES + 1).read_to_string(&mut json)?;
    if json.len() as u64 > MAX_FILE_BYTES {
        return Err(io::Error::new(io::ErrorKind::FileTooLarge, text(S::ColorSet_TooLarge)));
    }
    let set = parse(&json).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Palette { name: ColorSetLibrary::clean_name(&set.name), ..set })
}

/// A file for the set in `dir`, named after it: `/`, NUL, control characters and the characters Windows refuses
/// become `_`; leading dots (a hidden file) and trailing dots and spaces go; a Windows device name (CON, NUL, COM1…)
/// gets a `_` before it, so the file also opens there; a taken name gets " (2)".
fn free_path(dir: &Path, name: &str) -> PathBuf {
    let replaced: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let mut stem = replaced.trim_start_matches('.').trim_end_matches(['.', ' ']).to_owned();
    if stem.is_empty() || is_device_name(&stem) {
        stem.insert(0, '_');
    }
    let mut path = dir.join(format!("{stem}.json"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}).json"));
        n += 1;
    }
    path
}

fn is_device_name(stem: &str) -> bool {
    let upper = stem.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4 && (upper.starts_with("COM") || upper.starts_with("LPT")) && upper.as_bytes()[3].is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;
    use crate::theme::{builtin, default_palette};
    use std::sync::Mutex;

    struct Setup {
        dir: TestDir,
        outside: TestDir,
        errors: Arc<Mutex<Vec<String>>>,
    }

    fn setup() -> Setup {
        Setup { dir: TestDir::new(), outside: TestDir::new(), errors: Arc::new(Mutex::new(Vec::new())) }
    }

    impl Setup {
        fn sets_dir(&self) -> PathBuf {
            self.dir.path().join("ColorSets")
        }

        fn library(&self) -> ColorSetLibrary {
            let errors = self.errors.clone();
            ColorSetLibrary::with_log(Some(self.sets_dir()), Arc::new(move |op: &str, _detail: &str| errors.lock().unwrap().push(op.to_owned())))
        }

        fn write(&self, name: &str, text: &str) {
            std::fs::create_dir_all(self.sets_dir()).unwrap();
            std::fs::write(self.sets_dir().join(name), text).unwrap();
        }

        fn outside(&self, name: &str, text: &str) -> PathBuf {
            let path = self.outside.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        }

        fn files(&self) -> Vec<PathBuf> {
            std::fs::read_dir(self.sets_dir()).map(|d| d.map(|e| e.unwrap().path()).collect()).unwrap_or_default()
        }
    }

    fn names(library: &ColorSetLibrary) -> Vec<String> {
        library.sets().into_iter().map(|s| s.name).collect()
    }

    #[test]
    fn built_ins_come_first_then_user_sets_by_name() {
        let s = setup();
        s.write("b.json", r#"{ "name": "Zeytin" }"#);
        s.write("a.json", r#"{ "name": "Çilek" }"#);
        s.write("c.json", r#"{ "name": "Ahududu" }"#);
        let mut expected: Vec<String> = builtin().into_iter().map(|p| p.name).collect();
        expected.extend(["Ahududu", "Çilek", "Zeytin"].map(String::from));
        assert_eq!(names(&s.library()), expected);
    }

    #[test]
    fn loads_user_sets_and_skips_broken_ones() {
        let s = setup();
        s.write("good.json", r#"{ "name": "İyi" }"#);
        s.write("broken.json", "{ nope");
        s.write("big.json", &format!(r#"{{ "name": "Big", "pad": "{}" }}"#, "x".repeat(70 * 1024)));
        s.write("hostile.json", r#"{ "name": "../../x\u0007" }"#);
        let library = s.library();
        let names = names(&library);
        assert!(names.contains(&"İyi".to_owned()));
        assert!(!names.contains(&"Big".to_owned()));
        assert!(names.contains(&"../../x".to_owned()), "a name is only a name: {names:?}");
        assert_eq!(s.errors.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_missing_folder_is_only_the_built_ins() {
        let s = setup();
        assert_eq!(s.library().sets().len(), builtin().len());
        assert_eq!(ColorSetLibrary::new(None).sets().len(), builtin().len());
    }

    #[test]
    fn select_unknown_falls_back_to_default() {
        let library = setup().library();
        library.select(Some("Lagün"));
        assert_eq!(library.current().name, "Lagün");
        library.select(Some("Gone"));
        assert_eq!(&library.current(), default_palette());
        library.select(Some("lagün"));
        assert_eq!(library.current().name, "Lagün", "case aside");
        library.select(None);
        assert_eq!(&library.current(), default_palette());
    }

    #[test]
    fn select_changes_only_on_a_change() {
        let library = setup().library();
        let changes = library.state().subscribe();
        library.select(Some("Buzul"));
        assert!(!changes.has_changed().unwrap());
        library.select(Some("Lagün"));
        library.select(Some("Lagün"));
        assert_eq!(*changes.borrow(), 1);
    }

    #[test]
    fn import_names_clash_with_numbers() {
        let s = setup();
        let library = s.library();
        let first = library.import(&s.outside("w.json", r##"{ "name": "Buzul", "light": { "statusBusy": "#112233" } }"##)).unwrap();
        let second = library.import(&s.outside("w2.json", r#"{ "name": "Buzul" }"#)).unwrap();
        assert_eq!(first.name, "Buzul (2)");
        assert_eq!(second.name, "Buzul (3)");
        assert_eq!(first.light["statusBusy"], "#112233");
        assert_eq!(library.current(), second);
        assert_eq!(s.library().sets().len() - builtin().len(), 2);
    }

    #[test]
    fn import_rejects_large_files_and_bad_sets() {
        let s = setup();
        let library = s.library();
        let big = library.import(&s.outside("big.json", &format!("{}{{}}", " ".repeat(65 * 1024)))).unwrap_err();
        assert_eq!(big, crate::strings::text(crate::strings::S::ColorSet_TooLarge));
        let bad = library.import(&s.outside("bad.json", r#"{ "dark": { "statusBusy": "red" } }"#)).unwrap_err();
        assert!(bad.contains("dark.statusBusy"), "{bad}");
        assert_eq!(library.sets().len(), builtin().len());
    }

    #[test]
    fn clean_name_trims_and_limits() {
        assert_eq!(ColorSetLibrary::clean_name("  Ge\u{7}ce \n"), "Gece");
        assert_eq!(ColorSetLibrary::clean_name(&"a".repeat(100)).chars().count(), 60);
        assert_eq!(ColorSetLibrary::clean_name(&"ğ".repeat(100)).chars().count(), 60, "letters, not bytes");
        assert_eq!(ColorSetLibrary::clean_name(" \t "), "Renk seti");
    }

    #[test]
    fn editing_a_built_in_makes_a_copy() {
        let s = setup();
        let library = s.library();
        let lagun = builtin()[1].clone();
        let copy = library.update(lagun.with(false, "statusBusy", Some("#123456"))).unwrap();
        assert_eq!(copy.name, "Lagün (özel)");
        assert_eq!(library.current(), copy);
        assert_ne!(builtin()[1].light["statusBusy"], "#123456");
        assert!(s.library().sets().iter().any(|p| p.name == "Lagün (özel)" && p.light["statusBusy"] == "#123456"));
    }

    #[test]
    fn second_copy_is_numbered() {
        let library = setup().library();
        let buzul = default_palette().clone();
        library.update(buzul.with(false, "nowLine", Some("#111111"))).unwrap();
        let second = library.update(buzul.with(false, "nowLine", Some("#222222"))).unwrap();
        assert_eq!(second.name, "Buzul (özel 2)");
    }

    #[test]
    fn editing_a_user_set_saves_it_and_changes_the_current() {
        let s = setup();
        let library = s.library();
        let mine = library.import(&s.outside("m.json", r#"{ "name": "Benim" }"#)).unwrap();
        let changes = library.state().subscribe();
        let changed = library.update(mine.with(true, "accent", Some("#ABCDEF"))).unwrap();
        assert_eq!(changed.name, "Benim");
        assert!(changes.has_changed().unwrap());
        assert_eq!(library.current().dark["accent"], "#ABCDEF");
        assert_eq!(s.library().sets().iter().find(|p| p.name == "Benim").unwrap().dark["accent"], "#ABCDEF");
        assert_eq!(s.files().len(), 1);
    }

    #[test]
    fn delete_current_returns_to_default() {
        let s = setup();
        let library = s.library();
        let mine = library.import(&s.outside("m.json", r#"{ "name": "Benim" }"#)).unwrap();
        library.delete(&mine).unwrap();
        assert_eq!(&library.current(), default_palette());
        assert!(s.files().is_empty());
        assert!(library.delete(default_palette()).is_err());
    }

    #[test]
    fn export_then_import_round_trips() {
        let s = setup();
        let library = s.library();
        let path = s.outside.path().join("export.json");
        library.export(&builtin()[1], &path).unwrap();
        let imported = library.import(&path).unwrap();
        assert_eq!(imported, Palette { name: "Lagün (2)".into(), ..builtin()[1].clone() });
    }

    #[test]
    fn file_names_are_safe() {
        let s = setup();
        let library = s.library();
        for (i, name) in ["a/b:c*", "a_b:c*", "../../kaçış", ".gizli", "CON", "nul.txt", "son. "].iter().enumerate() {
            library.import(&s.outside(&format!("{i}.json"), &format!(r#"{{ "name": "{name}" }}"#))).unwrap();
        }
        let files = s.files();
        assert_eq!(files.len(), 7);
        for f in &files {
            assert_eq!(f.parent().unwrap(), s.sets_dir(), "{f:?}");
            let stem = f.file_stem().unwrap().to_string_lossy().into_owned();
            assert!(!stem.starts_with('.') && !stem.ends_with(['.', ' ']), "{stem}");
            assert!(!["CON", "NUL"].contains(&stem.split('.').next().unwrap().to_uppercase().as_str()), "{stem}");
        }
    }
}
