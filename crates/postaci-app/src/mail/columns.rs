//! The mail page's column widths (C# `MailPage.xaml` column definitions, `Ui.RestoreWidth` / `SaveWidthOnResize`):
//! folders 260 px (180–480), the list 400 px (280–900), the reading pane the rest. A width dragged with a splitter is
//! kept in the preferences; 0 there means the default.

/// A resizable column: its default width and its limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Column {
    pub default: f64,
    pub min: f64,
    pub max: f64,
}

pub const FOLDERS: Column = Column { default: 260.0, min: 180.0, max: 480.0 };
pub const LIST: Column = Column { default: 400.0, min: 280.0, max: 900.0 };

/// `w` kept within `min`..=`max`.
pub fn clamp_width(w: f64, min: f64, max: f64) -> f64 {
    w.clamp(min, max)
}

impl Column {
    /// The width to show for a saved one (0 = not saved: the default).
    pub fn restored(self, saved: u32) -> f64 {
        if saved == 0 { self.default } else { clamp_width(f64::from(saved), self.min, self.max) }
    }

    /// The width to keep for one dragged to `w`: within the limits, in whole pixels.
    pub fn to_saved(self, w: f64) -> u32 {
        clamp_width(w, self.min, self.max).round() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_widths_are_clamped_to_their_limits() {
        assert_eq!(clamp_width(100.0, FOLDERS.min, FOLDERS.max), 180.0);
        assert_eq!(clamp_width(300.0, FOLDERS.min, FOLDERS.max), 300.0);
        assert_eq!(clamp_width(700.0, FOLDERS.min, FOLDERS.max), 480.0);
        assert_eq!(FOLDERS.restored(0), 260.0);
        assert_eq!(FOLDERS.restored(1000), 480.0);
        assert_eq!(LIST.restored(0), 400.0);
        assert_eq!(LIST.restored(200), 280.0);
        assert_eq!(LIST.restored(650), 650.0);
        assert_eq!(LIST.restored(2000), 900.0);
        assert_eq!(LIST.to_saved(512.6), 513);
        assert_eq!(LIST.to_saved(10.0), 280);
        assert_eq!(FOLDERS.to_saved(9000.0), 480);
    }
}
