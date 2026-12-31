//! The combining marks a cell carries after its character: a virama, a nasal
//! dot, a vowel sign drawn over or under its letter, an accent typed as its
//! own code point. Width 0 in unicode-width, so they never take a column of
//! their own, and a cell that dropped them turned `क्ष` into `कष`.
//!
//! In a terminal whose program asked for mode 2027 they are also the rest of
//! an emoji: the skin tone of `👍🏽`, the other people of `👨‍👩‍👧`, and the
//! variation selector that makes `⚠️` two columns.
//!
//! Lives here, beside [`crate::deco`], because both ends need it: the terminal
//! model reads them off alacritty's grid and every in-app widget off its text,
//! and the renderer shapes them with the character before them.

/// Up to [`Marks::CAP`] marks, inline. No allocation, and empty — `'\0'` in
/// every slot — for almost every cell there is. Marks past the cap are
/// dropped: nine holds the longest emoji Unicode recommends (two people, each
/// with a skin tone, kissing), and every stack Indic or Thai text puts on one
/// letter.
#[derive(Hash, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Marks {
    slots: [char; Marks::CAP],
    wide: bool,
}

impl Marks {
    pub const CAP: usize = 9;

    /// Add `c` after the marks already held; `false` when full or `c` is NUL.
    pub fn push(&mut self, c: char) -> bool {
        match self.slots.iter_mut().find(|m| **m == '\0') {
            Some(slot) if c != '\0' => {
                *slot = c;
                true
            }
            _ => false,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.slots[0] == '\0'
    }

    /// The marks, in the order they were typed.
    pub fn chars(&self) -> impl Iterator<Item = char> + '_ {
        self.slots.iter().copied().take_while(|&c| c != '\0')
    }

    /// The marks of `s`, in order — what a widget hands a cell when it
    /// places a character and the run of width-0 code points after it.
    pub fn of(s: impl IntoIterator<Item = char>) -> Self {
        let mut m = Self::default();
        for c in s {
            m.push(c);
        }
        m
    }

    /// These marks on a cell the terminal gave two columns (`yes`). Only a
    /// cell that has marks can be wider than its character says, so without
    /// any this changes nothing.
    pub fn wide(self, yes: bool) -> Self {
        Self {
            wide: yes && !self.is_empty(),
            ..self
        }
    }

    /// Whether the cell takes two columns whatever its character's own width.
    pub fn is_wide(&self) -> bool {
        self.wide
    }
}

#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;
