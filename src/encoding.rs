use encoding_rs::Encoding;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Supported text encodings. UTF-8 is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TextEncoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Windows1252,
    Iso8859_1,
    Iso8859_15,
    Iso8859_2,
    Windows1251,
    Koi8R,
    ShiftJis,
    EucJp,
    Gbk,
    Big5,
    EucKr,
}

impl TextEncoding {
    pub const ALL: &'static [TextEncoding] = &[
        TextEncoding::Utf8,
        TextEncoding::Utf8Bom,
        TextEncoding::Utf16Le,
        TextEncoding::Utf16Be,
        TextEncoding::Windows1252,
        TextEncoding::Iso8859_1,
        TextEncoding::Iso8859_15,
        TextEncoding::Iso8859_2,
        TextEncoding::Windows1251,
        TextEncoding::Koi8R,
        TextEncoding::ShiftJis,
        TextEncoding::EucJp,
        TextEncoding::Gbk,
        TextEncoding::Big5,
        TextEncoding::EucKr,
    ];

    #[allow(dead_code)]
    pub fn from_id(id: &str) -> Option<Self> {
        let lower = id.trim().to_ascii_lowercase();
        Self::ALL.iter().copied().find(|e| e.id() == lower)
    }

    #[allow(dead_code)]
    pub fn id(self) -> &'static str {
        match self {
            Self::Utf8 => "utf-8",
            Self::Utf8Bom => "utf-8-bom",
            Self::Utf16Le => "utf-16le",
            Self::Utf16Be => "utf-16be",
            Self::Windows1252 => "windows-1252",
            Self::Iso8859_1 => "iso-8859-1",
            Self::Iso8859_15 => "iso-8859-15",
            Self::Iso8859_2 => "iso-8859-2",
            Self::Windows1251 => "windows-1251",
            Self::Koi8R => "koi8-r",
            Self::ShiftJis => "shift_jis",
            Self::EucJp => "euc-jp",
            Self::Gbk => "gbk",
            Self::Big5 => "big5",
            Self::EucKr => "euc-kr",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 with BOM",
            Self::Utf16Le => "UTF-16 LE",
            Self::Utf16Be => "UTF-16 BE",
            Self::Windows1252 => "Windows-1252 (Western)",
            Self::Iso8859_1 => "ISO-8859-1 (Latin-1)",
            Self::Iso8859_15 => "ISO-8859-15 (Latin-9)",
            Self::Iso8859_2 => "ISO-8859-2 (Central European)",
            Self::Windows1251 => "Windows-1251 (Cyrillic)",
            Self::Koi8R => "KOI8-R (Cyrillic)",
            Self::ShiftJis => "Shift_JIS (Japanese)",
            Self::EucJp => "EUC-JP (Japanese)",
            Self::Gbk => "GBK (Simplified Chinese)",
            Self::Big5 => "Big5 (Traditional Chinese)",
            Self::EucKr => "EUC-KR (Korean)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 BOM",
            Self::Utf16Le => "UTF-16 LE",
            Self::Utf16Be => "UTF-16 BE",
            Self::Windows1252 => "Windows-1252",
            Self::Iso8859_1 => "ISO-8859-1",
            Self::Iso8859_15 => "ISO-8859-15",
            Self::Iso8859_2 => "ISO-8859-2",
            Self::Windows1251 => "Windows-1251",
            Self::Koi8R => "KOI8-R",
            Self::ShiftJis => "Shift_JIS",
            Self::EucJp => "EUC-JP",
            Self::Gbk => "GBK",
            Self::Big5 => "Big5",
            Self::EucKr => "EUC-KR",
        }
    }

    fn encoding_rs_codec(self) -> Option<&'static Encoding> {
        match self {
            Self::Utf8 | Self::Utf8Bom => Some(encoding_rs::UTF_8),
            Self::Utf16Le => Some(encoding_rs::UTF_16LE),
            Self::Utf16Be => Some(encoding_rs::UTF_16BE),
            Self::Windows1252 => Some(encoding_rs::WINDOWS_1252),
            Self::Iso8859_1 => None, // Handled directly for true Latin-1 (U+0000..=U+00FF)
            Self::Iso8859_15 => Some(encoding_rs::ISO_8859_15),
            Self::Iso8859_2 => Some(encoding_rs::ISO_8859_2),
            Self::Windows1251 => Some(encoding_rs::WINDOWS_1251),
            Self::Koi8R => Some(encoding_rs::KOI8_R),
            Self::ShiftJis => Some(encoding_rs::SHIFT_JIS),
            Self::EucJp => Some(encoding_rs::EUC_JP),
            Self::Gbk => Some(encoding_rs::GBK),
            Self::Big5 => Some(encoding_rs::BIG5),
            Self::EucKr => Some(encoding_rs::EUC_KR),
        }
    }
}

impl fmt::Display for TextEncoding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

/// Line ending style preserved across file load and save.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LineEnding {
    #[default]
    Lf,
    CrLf,
    Cr,
}

impl LineEnding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::CrLf => "CRLF",
            Self::Cr => "CR",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Lf => Self::CrLf,
            Self::CrLf => Self::Lf,
            Self::Cr => Self::Lf,
        }
    }

    pub fn detect(text: &str) -> Self {
        let mut crlf = 0usize;
        let mut lf = 0usize;
        let mut cr = 0usize;
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'\r' => {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                        crlf += 1;
                        i += 2;
                        continue;
                    } else {
                        cr += 1;
                    }
                }
                b'\n' => lf += 1,
                _ => {}
            }
            i += 1;
        }
        if crlf > 0 && crlf >= lf && crlf >= cr {
            Self::CrLf
        } else if cr > 0 && cr > lf && cr > crlf {
            Self::Cr
        } else {
            Self::Lf
        }
    }

    pub fn normalize_to_lf(text: &str) -> String {
        if !text.contains('\r') {
            return text.to_string();
        }
        let mut out = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '\r' {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            } else {
                out.push(ch);
            }
        }
        out
    }

    pub fn apply(self, lf_text: &str) -> String {
        match self {
            Self::Lf => lf_text.to_string(),
            Self::CrLf => lf_text.replace('\n', "\r\n"),
            Self::Cr => lf_text.replace('\n', "\r"),
        }
    }
}

/// Result of decoding raw file bytes into a normalized UTF-8 string.
#[derive(Debug, Clone)]
pub struct DecodedText {
    pub text: String,
    pub encoding: TextEncoding,
    pub line_ending: LineEnding,
    pub had_errors: bool,
}

/// Result of encoding a normalized string into raw bytes.
#[derive(Debug, Clone)]
pub struct EncodedBytes {
    pub bytes: Vec<u8>,
    pub had_unmappable: bool,
}

/// Detect BOM if present, returning `(encoding, slice_after_bom)`.
fn detect_bom(bytes: &[u8]) -> Option<(TextEncoding, &[u8])> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        Some((TextEncoding::Utf8Bom, rest))
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        Some((TextEncoding::Utf16Le, rest))
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        Some((TextEncoding::Utf16Be, rest))
    } else {
        None
    }
}

/// Automatically decode bytes using BOM detection, then `default_encoding` (UTF-8 by default),
/// with a graceful Windows-1252 fallback if invalid UTF-8 bytes are encountered.
pub fn decode_auto(bytes: &[u8], default_encoding: TextEncoding) -> DecodedText {
    if let Some((bom_enc, _)) = detect_bom(bytes) {
        return decode_with(bytes, bom_enc);
    }

    if default_encoding == TextEncoding::Utf8 {
        match std::str::from_utf8(bytes) {
            Ok(valid) => {
                let line_ending = LineEnding::detect(valid);
                return DecodedText {
                    text: LineEnding::normalize_to_lf(valid),
                    encoding: TextEncoding::Utf8,
                    line_ending,
                    had_errors: false,
                };
            }
            Err(_) => {
                // Fall back to Windows-1252 for legacy 8-bit files when UTF-8 fails
                return decode_with(bytes, TextEncoding::Windows1252);
            }
        }
    }

    decode_with(bytes, default_encoding)
}

/// Decode raw bytes with an explicitly requested encoding.
pub fn decode_with(bytes: &[u8], encoding: TextEncoding) -> DecodedText {
    let (raw_text, had_errors) = match encoding {
        TextEncoding::Utf8 => {
            let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            let (cow, had_err) = encoding_rs::UTF_8.decode_without_bom_handling(slice);
            (cow.into_owned(), had_err)
        }
        TextEncoding::Utf8Bom => {
            let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            let (cow, had_err) = encoding_rs::UTF_8.decode_without_bom_handling(slice);
            (cow.into_owned(), had_err)
        }
        TextEncoding::Utf16Le => {
            let slice = bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes);
            let (cow, had_err) = encoding_rs::UTF_16LE.decode_without_bom_handling(slice);
            (cow.into_owned(), had_err)
        }
        TextEncoding::Utf16Be => {
            let slice = bytes.strip_prefix(&[0xFE, 0xFF]).unwrap_or(bytes);
            let (cow, had_err) = encoding_rs::UTF_16BE.decode_without_bom_handling(slice);
            (cow.into_owned(), had_err)
        }
        TextEncoding::Iso8859_1 => {
            // True ISO-8859-1 maps every byte 0x00..=0xFF directly to Unicode U+0000..=U+00FF
            let text: String = bytes.iter().map(|&b| char::from(b)).collect();
            (text, false)
        }
        other => {
            let codec = other
                .encoding_rs_codec()
                .expect("non-ISO-8859-1 encoding has encoding_rs codec");
            let (cow, had_err) = codec.decode_without_bom_handling(bytes);
            (cow.into_owned(), had_err)
        }
    };

    let line_ending = LineEnding::detect(&raw_text);
    DecodedText {
        text: LineEnding::normalize_to_lf(&raw_text),
        encoding,
        line_ending,
        had_errors,
    }
}

/// Encode LF-normalized text into raw bytes using the specified encoding and line ending.
pub fn encode_with(text: &str, encoding: TextEncoding, line_ending: LineEnding) -> EncodedBytes {
    let prepared = line_ending.apply(text);

    match encoding {
        TextEncoding::Utf8 => EncodedBytes {
            bytes: prepared.into_bytes(),
            had_unmappable: false,
        },
        TextEncoding::Utf8Bom => {
            let mut bytes = Vec::with_capacity(3 + prepared.len());
            bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            bytes.extend_from_slice(prepared.as_bytes());
            EncodedBytes {
                bytes,
                had_unmappable: false,
            }
        }
        TextEncoding::Utf16Le => {
            let mut bytes = Vec::with_capacity(2 + prepared.len() * 2);
            bytes.extend_from_slice(&[0xFF, 0xFE]);
            for unit in prepared.encode_utf16() {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            EncodedBytes {
                bytes,
                had_unmappable: false,
            }
        }
        TextEncoding::Utf16Be => {
            let mut bytes = Vec::with_capacity(2 + prepared.len() * 2);
            bytes.extend_from_slice(&[0xFE, 0xFF]);
            for unit in prepared.encode_utf16() {
                bytes.extend_from_slice(&unit.to_be_bytes());
            }
            EncodedBytes {
                bytes,
                had_unmappable: false,
            }
        }
        TextEncoding::Iso8859_1 => {
            let mut bytes = Vec::with_capacity(prepared.len());
            let mut had_unmappable = false;
            for ch in prepared.chars() {
                let cp = ch as u32;
                if cp <= 0xFF {
                    bytes.push(cp as u8);
                } else {
                    bytes.push(b'?');
                    had_unmappable = true;
                }
            }
            EncodedBytes {
                bytes,
                had_unmappable,
            }
        }
        other => {
            let codec = other
                .encoding_rs_codec()
                .expect("non-ISO-8859-1 encoding has encoding_rs codec");
            let (cow, _used_encoding, had_unmappable) = codec.encode(&prepared);
            EncodedBytes {
                bytes: cow.into_owned(),
                had_unmappable,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_is_default_and_roundtrips() {
        assert_eq!(TextEncoding::default(), TextEncoding::Utf8);
        let sample = "Hello, 世界! 🦀\nLine 2\n";
        let encoded = encode_with(sample, TextEncoding::Utf8, LineEnding::Lf);
        assert!(!encoded.had_unmappable);
        let decoded = decode_auto(&encoded.bytes, TextEncoding::Utf8);
        assert_eq!(decoded.encoding, TextEncoding::Utf8);
        assert_eq!(decoded.line_ending, LineEnding::Lf);
        assert!(!decoded.had_errors);
        assert_eq!(decoded.text, sample);
    }

    #[test]
    fn utf8_bom_and_utf16_auto_detect_and_roundtrip() {
        let sample = "Café — 日本語\nSecond line";
        for enc in [
            TextEncoding::Utf8Bom,
            TextEncoding::Utf16Le,
            TextEncoding::Utf16Be,
        ] {
            let encoded = encode_with(sample, enc, LineEnding::CrLf);
            assert!(!encoded.had_unmappable);
            let decoded = decode_auto(&encoded.bytes, TextEncoding::Utf8);
            assert_eq!(decoded.encoding, enc);
            assert_eq!(decoded.line_ending, LineEnding::CrLf);
            assert!(!decoded.had_errors);
            assert_eq!(decoded.text, sample);
        }
    }

    #[test]
    fn latin1_and_windows1252_and_shift_jis_roundtrip() {
        let latin = "café naïve £100";
        let enc_latin = encode_with(latin, TextEncoding::Iso8859_1, LineEnding::Lf);
        assert!(!enc_latin.had_unmappable);
        let dec_latin = decode_with(&enc_latin.bytes, TextEncoding::Iso8859_1);
        assert_eq!(dec_latin.text, latin);

        let win = "smart “quotes” — €50";
        let enc_win = encode_with(win, TextEncoding::Windows1252, LineEnding::Lf);
        assert!(!enc_win.had_unmappable);
        // Auto-detect falls back from UTF-8 to Windows-1252 for invalid UTF-8 bytes
        let dec_auto = decode_auto(&enc_win.bytes, TextEncoding::Utf8);
        assert_eq!(dec_auto.encoding, TextEncoding::Windows1252);
        assert_eq!(dec_auto.text, win);

        let jp = "こんにちは世界";
        let enc_sjis = encode_with(jp, TextEncoding::ShiftJis, LineEnding::Lf);
        assert!(!enc_sjis.had_unmappable);
        let dec_sjis = decode_with(&enc_sjis.bytes, TextEncoding::ShiftJis);
        assert_eq!(dec_sjis.text, jp);
    }

    #[test]
    fn reports_unmappable_characters() {
        let enc = encode_with("Hello 🦀", TextEncoding::Iso8859_1, LineEnding::Lf);
        assert!(enc.had_unmappable);
    }

    #[test]
    fn all_encodings_have_unique_ids_and_roundtrip_from_id() {
        let mut seen = std::collections::HashSet::new();
        for &enc in TextEncoding::ALL {
            assert!(seen.insert(enc.id()), "duplicate encoding id: {}", enc.id());
            assert_eq!(TextEncoding::from_id(enc.id()), Some(enc));
        }
    }
}
