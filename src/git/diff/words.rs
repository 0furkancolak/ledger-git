//! Finds what changed inside a line.

use std::ops::Range;

#[cfg(test)]
mod tests;

/// Comparing takes time and memory for the product of both word counts.
const MOST_WORDS: usize = 200;
/// Lines with less in common were rewritten, and marking most of them would only distract.
const LEAST_IN_COMMON: f32 = 0.35;

/// The changed bytes of the old and of the new line. Nothing when the lines hardly have
/// anything in common.
pub fn changed_parts(old: &str, new: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let (old_words, new_words) = (words(old), words(new));
    if old_words.len() > MOST_WORDS || new_words.len() > MOST_WORDS {
        return Default::default();
    }
    let (old_kept, new_kept) = common_words(old, &old_words, new, &new_words);
    let kept_bytes = |text: &str, words: &[Range<usize>], kept: &[bool]| -> usize {
        let kept_words = words.iter().zip(kept).filter(|(_, is_kept)| **is_kept);
        kept_words.map(|(word, _)| text[word.clone()].trim().len()).sum()
    };
    let in_common = kept_bytes(old, &old_words, &old_kept) + kept_bytes(new, &new_words, &new_kept);
    if (in_common as f32) < LEAST_IN_COMMON * (old.trim().len() + new.trim().len()) as f32 {
        return Default::default();
    }
    (changed(&old_words, &old_kept), changed(&new_words, &new_kept))
}

/// Letters and digits stay together, and so do spaces. Everything else stands alone.
fn words(text: &str) -> Vec<Range<usize>> {
    #[derive(PartialEq)]
    enum Class {
        Word,
        Space,
        Symbol,
    }
    let class_of = |character: char| match character {
        _ if character.is_alphanumeric() || character == '_' => Class::Word,
        _ if character.is_whitespace() => Class::Space,
        _ => Class::Symbol,
    };
    let mut words: Vec<Range<usize>> = Vec::new();
    let mut previous = Class::Symbol;
    for (start, character) in text.char_indices() {
        let end = start + character.len_utf8();
        let class = class_of(character);
        match words.last_mut() {
            Some(word) if class == previous && class != Class::Symbol => word.end = end,
            _ => words.push(start..end),
        }
        previous = class;
    }
    words
}

/// Marks the words of the longest common subsequence in both lines.
fn common_words(
    old: &str,
    old_words: &[Range<usize>],
    new: &str,
    new_words: &[Range<usize>],
) -> (Vec<bool>, Vec<bool>) {
    let is_same = |i: usize, j: usize| old[old_words[i].clone()] == new[new_words[j].clone()];
    // How many words the rest of both lines has in common, from each pair of positions on.
    let mut lengths = vec![vec![0u16; new_words.len() + 1]; old_words.len() + 1];
    for i in (0..old_words.len()).rev() {
        for j in (0..new_words.len()).rev() {
            lengths[i][j] = match is_same(i, j) {
                true => lengths[i + 1][j + 1] + 1,
                false => lengths[i + 1][j].max(lengths[i][j + 1]),
            };
        }
    }
    let (mut old_kept, mut new_kept) = (vec![false; old_words.len()], vec![false; new_words.len()]);
    let (mut i, mut j) = (0, 0);
    while i < old_words.len() && j < new_words.len() {
        if is_same(i, j) {
            (old_kept[i], new_kept[j]) = (true, true);
            (i, j) = (i + 1, j + 1);
        } else if lengths[i + 1][j] >= lengths[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (old_kept, new_kept)
}

/// Joins changed words that follow each other.
fn changed(words: &[Range<usize>], kept: &[bool]) -> Vec<Range<usize>> {
    let mut parts: Vec<Range<usize>> = Vec::new();
    for (word, _) in words.iter().zip(kept).filter(|(_, is_kept)| !**is_kept) {
        match parts.last_mut() {
            Some(part) if part.end == word.start => part.end = word.end,
            _ => parts.push(word.clone()),
        }
    }
    parts
}
