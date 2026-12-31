use std::borrow::Cow;

use runicode::{BidiClass, CategoryGroup, Idna, JoiningType};

use crate::punycode;

const PREFIX: &str = "xn--";

const fn bit(class: BidiClass) -> u32 {
    1 << class as u32
}

const fn mask(classes: &[BidiClass]) -> u32 {
    let mut bits = 0;
    let mut i = 0;
    while i < classes.len() {
        bits |= bit(classes[i]);
        i += 1;
    }
    bits
}

const RIGHT_TO_LEFT: u32 = mask(&[
    BidiClass::RightToLeft,
    BidiClass::ArabicLetter,
    BidiClass::ArabicNumber,
]);
const NEUTRAL: u32 = mask(&[
    BidiClass::EuropeanNumber,
    BidiClass::EuropeanSeparator,
    BidiClass::CommonSeparator,
    BidiClass::EuropeanTerminator,
    BidiClass::OtherNeutral,
    BidiClass::BoundaryNeutral,
    BidiClass::NonspacingMark,
]);
const IN_RIGHT: u32 = NEUTRAL | RIGHT_TO_LEFT;
const IN_LEFT: u32 = NEUTRAL | mask(&[BidiClass::LeftToRight]);
const END_RIGHT: u32 = mask(&[
    BidiClass::RightToLeft,
    BidiClass::ArabicLetter,
    BidiClass::EuropeanNumber,
    BidiClass::ArabicNumber,
]);
const END_LEFT: u32 = mask(&[BidiClass::LeftToRight, BidiClass::EuropeanNumber]);
const BOTH_NUMBERS: u32 = mask(&[BidiClass::EuropeanNumber, BidiClass::ArabicNumber]);

const FIRST_MARK: char = '\u{300}';

pub(crate) fn to_ascii(domain: &str, out: &mut String) -> bool {
    if !domain.is_ascii() {
        return process(domain, out);
    }
    let start = out.len();
    out.push_str(domain);
    out[start..].make_ascii_lowercase();
    true
}

fn process(domain: &str, out: &mut String) -> bool {
    let mapped = mapped(domain);
    let normal = if runicode::is_nfc(&mapped) {
        mapped
    } else {
        Cow::Owned(runicode::nfc(&mapped))
    };
    let mut right_to_left = false;
    for (i, label) in labels(&normal).enumerate() {
        if i > 0 {
            out.push('.');
        }
        if let Some(rest) = label.strip_prefix(PREFIX) {
            let Some(decoded) = decoded(rest) else {
                return false;
            };
            right_to_left |= reads_right_to_left(&decoded);
            out.push_str(label);
        } else if label.is_ascii() {
            out.push_str(label);
        } else {
            if !valid(label) {
                return false;
            }
            right_to_left |= reads_right_to_left(label);
            out.push_str(PREFIX);
            if punycode::encode(label, out).is_none() {
                return false;
            }
        }
    }
    !right_to_left || ordered(&normal)
}

fn labels(domain: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(domain);
    std::iter::from_fn(move || {
        let text = rest?;
        let at = text.bytes().position(|byte| byte == b'.');
        rest = at.map(|at| &text[at + 1..]);
        Some(at.map_or(text, |at| &text[..at]))
    })
}

fn mapped(domain: &str) -> Cow<'_, str> {
    let Some(at) = domain.char_indices().find_map(|(at, c)| {
        matches!(
            runicode::idna(u32::from(c)),
            Idna::Ignored | Idna::Mapped(_)
        )
        .then_some(at)
    }) else {
        return Cow::Borrowed(domain);
    };
    let mut mapped = String::with_capacity(domain.len());
    mapped.push_str(&domain[..at]);
    for c in domain[at..].chars() {
        match runicode::idna(u32::from(c)) {
            Idna::Ignored => {}
            Idna::Mapped(to) => mapped.extend(to.iter().copied().filter_map(char::from_u32)),
            Idna::Valid | Idna::Deviation | Idna::Disallowed => mapped.push(c),
        }
    }
    Cow::Owned(mapped)
}

fn decoded(rest: &str) -> Option<String> {
    punycode::decode(rest.as_bytes()).filter(|label| {
        !label.is_ascii() && !label.starts_with(PREFIX) && valid(label) && runicode::is_nfc(label)
    })
}

fn valid(label: &str) -> bool {
    label.chars().next().is_none_or(|c| !mark(c))
        && label.char_indices().all(|(at, c)| match c {
            '\u{200c}' => {
                virama(&label[..at])
                    || (joins(label[..at].chars().rev(), JoiningType::LeftJoining)
                        && joins(
                            label[at + c.len_utf8()..].chars(),
                            JoiningType::RightJoining,
                        ))
            }
            '\u{200d}' => virama(&label[..at]),
            c => matches!(runicode::idna(u32::from(c)), Idna::Valid | Idna::Deviation),
        })
}

pub(crate) fn mark(c: char) -> bool {
    c >= FIRST_MARK
        && !(may_read_right_to_left(c) && RIGHT_TO_LEFT & bit(class(c)) != 0)
        && runicode::general_category(u32::from(c)).group() == CategoryGroup::Mark
}

fn virama(before: &str) -> bool {
    before
        .chars()
        .next_back()
        .is_some_and(|c| runicode::is_virama(u32::from(c)))
}

fn joins(mut side: impl Iterator<Item = char>, toward: JoiningType) -> bool {
    side.find_map(|c| {
        let kind = runicode::joining_type(u32::from(c));
        (kind != JoiningType::Transparent)
            .then_some(kind == toward || kind == JoiningType::DualJoining)
    })
    .unwrap_or(false)
}

pub(crate) fn may_read_right_to_left(c: char) -> bool {
    matches!(
        u32::from(c),
        0x590..=0x8ff | 0x200f | 0xfb1d..=0xfeff | 0x10800..=0x10fff | 0x1e800..=0x1efff
    )
}

fn reads_right_to_left(label: &str) -> bool {
    label
        .chars()
        .any(|c| may_read_right_to_left(c) && RIGHT_TO_LEFT & bit(class(c)) != 0)
}

fn ordered(domain: &str) -> bool {
    labels(domain).all(|label| match label.strip_prefix(PREFIX) {
        Some(rest) => {
            punycode::decode(rest.as_bytes()).is_some_and(|label| Classes::of(&label).ordered())
        }
        None => Classes::of(label).ordered(),
    })
}

pub(crate) fn class(c: char) -> BidiClass {
    match c {
        'a'..='z' => BidiClass::LeftToRight,
        '0'..='9' => BidiClass::EuropeanNumber,
        '-' => BidiClass::EuropeanSeparator,
        '\u{5ca}'..='\u{5ff}' => BidiClass::RightToLeft,
        '\u{61b}'..='\u{64a}' | '\u{671}'..='\u{6d5}' => BidiClass::ArabicLetter,
        c => runicode::bidi_class(u32::from(c)),
    }
}

struct Classes {
    seen: u32,
    first: BidiClass,
    last: BidiClass,
}

impl Classes {
    fn of(label: &str) -> Self {
        let mut classes = label.chars().map(class);
        let first = classes.next().unwrap_or(BidiClass::LeftToRight);
        classes.fold(
            Self {
                seen: bit(first),
                first,
                last: first,
            },
            |all, class| Self {
                seen: all.seen | bit(class),
                first,
                last: if class == BidiClass::NonspacingMark {
                    all.last
                } else {
                    class
                },
            },
        )
    }

    fn ordered(&self) -> bool {
        match self.first {
            BidiClass::RightToLeft | BidiClass::ArabicLetter => {
                self.seen & !IN_RIGHT == 0
                    && END_RIGHT & bit(self.last) != 0
                    && self.seen & BOTH_NUMBERS != BOTH_NUMBERS
            }
            BidiClass::LeftToRight => self.seen & !IN_LEFT == 0 && END_LEFT & bit(self.last) != 0,
            _ => false,
        }
    }
}
