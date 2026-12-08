//! The characters the font draws and a player may type, and those a file name may not hold (Java:
//! `net.minecraft.SharedConstants`).
//!
//! Java read the font's characters from `/font.txt` and `/font/cyrillic.txt` on the class path; they are written out
//! here, as `pc_render::font` writes them for drawing (the client's tests check the two agree, and
//! `crates/client/tests/menu_layout.rs` checks these against what the Java game read).

/// `fontLetters`: the characters of b1.7.3's `/font.txt`, which the font's main sheet draws from its 33rd glyph on.
/// The 65th is an apostrophe where the sheet has a backtick, as in the Java file.
pub const FONT_LETTERS: &str = concat!(
    " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_'abcdefghijklmnopqrstuvwxyz{|}~",
    "\u{2302}\u{c7}\u{fc}\u{e9}\u{e2}\u{e4}\u{e0}\u{e5}\u{e7}\u{ea}\u{eb}\u{e8}\u{ef}\u{ee}\u{ec}\u{c4}\u{c5}",
    "\u{c9}\u{e6}\u{c6}\u{f4}\u{f6}\u{f2}\u{fb}\u{f9}\u{ff}\u{d6}\u{dc}\u{f8}\u{a3}\u{d8}\u{d7}\u{192}\u{e1}",
    "\u{ed}\u{f3}\u{fa}\u{f1}\u{d1}\u{aa}\u{ba}\u{bf}\u{ae}\u{ac}\u{bd}\u{bc}\u{a1}\u{ab}\u{bb}",
);

/// `extraLetters`: the characters PrimeCraft's extra font page draws (`/font/cyrillic.txt`), in its order.
pub const EXTRA_LETTERS: &str = "АБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзийклмнопрстуфхцчшщъыьэюяЁё№—–„“”…";

/// `ILLEGAL_FILE_CHARACTERS`: what a world's folder name may not hold.
pub const ILLEGAL_FILE_CHARACTERS: [char; 15] =
    ['/', '\n', '\r', '\t', '\0', '\u{c}', '`', '?', '*', '\\', '<', '>', '|', '"', ':'];

/// `acceptableLetters.indexOf(c) >= 0`: whether the font draws `c`, and so whether a player may type it.
pub fn is_acceptable(c: char) -> bool {
    FONT_LETTERS.contains(c) || EXTRA_LETTERS.contains(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_the_java_files() {
        assert_eq!(FONT_LETTERS.chars().count(), 95 + 49);
        assert_eq!(EXTRA_LETTERS.chars().count(), 73);
        assert!(is_acceptable('a') && is_acceptable(' ') && is_acceptable('Ж') && is_acceptable('№'));
        assert!(!is_acceptable('\0') && !is_acceptable('\t') && !is_acceptable('`') && !is_acceptable('€'));
    }
}
