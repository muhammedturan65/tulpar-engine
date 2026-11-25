//! Named and numeric character reference decoding according to WHATWG HTML.

pub fn decode_named_entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some('\u{00A0}'),
        "copy" => Some('©'),
        "reg" => Some('®'),
        "trade" => Some('™'),
        "euro" => Some('€'),
        "cent" => Some('¢'),
        "pound" => Some('£'),
        "yen" => Some('¥'),
        "sect" => Some('§'),
        "bull" => Some('•'),
        "deg" => Some('°'),
        "plusmn" => Some('±'),
        "times" => Some('×'),
        "divide" => Some('÷'),
        "micro" => Some('µ'),
        "para" => Some('¶'),
        "middot" => Some('·'),
        _ => None,
    }
}

pub fn decode_numeric_entity(num_str: &str, is_hex: bool) -> Option<char> {
    let code_point = if is_hex {
        u32::from_str_radix(num_str, 16).ok()?
    } else {
        num_str.parse::<u32>().ok()?
    };

    // Standard character replacement for disallowed Windows-1252 / control range
    let sanitized = match code_point {
        0x00 => 0xFFFD, // Null replacement
        0x80 => 0x20AC, // Euro sign
        0x82 => 0x201A, // Single low-9 quotation mark
        0x83 => 0x0192, // Latin small letter f with hook
        0x84 => 0x201E, // Double low-9 quotation mark
        0x85 => 0x2026, // Horizontal ellipsis
        0x86 => 0x2020, // Dagger
        0x87 => 0x2021, // Double dagger
        0x88 => 0x02C6, // Modifier letter circumflex accent
        0x89 => 0x2030, // Per mille sign
        0x8A => 0x0160, // Latin capital letter S with caron
        0x8B => 0x2039, // Single left-pointing angle quotation mark
        0x8C => 0x0152, // Latin capital ligature OE
        0x8E => 0x017D, // Latin capital letter Z with caron
        0x91 => 0x2018, // Left single quotation mark
        0x92 => 0x2019, // Right single quotation mark
        0x93 => 0x201C, // Left double quotation mark
        0x94 => 0x201D, // Right double quotation mark
        0x95 => 0x2022, // Bullet
        0x96 => 0x2013, // En dash
        0x97 => 0x2014, // Em dash
        0x98 => 0x02DC, // Small tilde
        0x99 => 0x2122, // Trade mark sign
        0x9A => 0x0161, // Latin small letter s with caron
        0x9B => 0x203A, // Single right-pointing angle quotation mark
        0x9C => 0x0153, // Latin small ligature oe
        0x9E => 0x017E, // Latin small letter z with caron
        0x9F => 0x0178, // Latin capital letter Y with diaeresis
        // Surrogates or beyond Unicode
        0xD800..=0xDFFF | 0x110000..=u32::MAX => 0xFFFD,
        cp => cp,
    };

    char::from_u32(sanitized)
}
