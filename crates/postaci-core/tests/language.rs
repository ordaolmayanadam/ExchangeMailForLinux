//! Changing the language is process-wide, so it is tested in its own test binary: the library's tests assert Turkish.

use postaci_core::strings::{language, set_language, text, text_in, Lang, S};

#[test]
fn text_follows_the_current_language() {
    assert_eq!(language(), Lang::Tr);
    set_language(Lang::En);
    assert_eq!(language(), Lang::En);
    assert_eq!(text(S::Login_ServerFound), text_in(S::Login_ServerFound, Lang::En));
    set_language(Lang::Tr);
    assert_eq!(text(S::Login_ServerFound), text_in(S::Login_ServerFound, Lang::Tr));
}
