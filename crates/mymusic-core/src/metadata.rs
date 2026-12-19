use base64::Engine;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::io::Cursor;

#[derive(Debug, Clone)]
pub struct ExtractedMetadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub lyrics: Option<String>,
    pub artwork_bytes: Option<Vec<u8>>,
    pub artwork_mime: Option<String>,
    pub cover_data_url: String,
    pub codec: String,
    pub duration_seconds: f64,
    pub bitrate: Option<u32>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
    pub bit_depth: Option<u8>,
}

struct GradientPalette {
    from: &'static str,
    to: &'static str,
    accent: &'static str,
}

const AESTHETIC_PALETTES: &[GradientPalette] = &[
    GradientPalette { from: "#4f46e5", to: "#7c3aed", accent: "#a855f7" },
    GradientPalette { from: "#0284c7", to: "#0d9488", accent: "#38bdf8" },
    GradientPalette { from: "#059669", to: "#10b981", accent: "#34d399" },
    GradientPalette { from: "#ea580c", to: "#e11d48", accent: "#fb7185" },
    GradientPalette { from: "#9333ea", to: "#db2777", accent: "#f472b6" },
    GradientPalette { from: "#b91c1c", to: "#7f1d1d", accent: "#f87171" },
    GradientPalette { from: "#d97706", to: "#b45309", accent: "#fbbf24" },
    GradientPalette { from: "#2563eb", to: "#1d4ed8", accent: "#60a5fa" },
    GradientPalette { from: "#0f766e", to: "#115e59", accent: "#2dd4bf" },
    GradientPalette { from: "#6366f1", to: "#4338ca", accent: "#818cf8" },
    GradientPalette { from: "#be185d", to: "#831843", accent: "#fb7185" },
    GradientPalette { from: "#334155", to: "#1e293b", accent: "#94a3b8" },
];

const FALLBACK_DOMINANT_COLORS: &[&str] = &[
    "#1e3a5f",
    "#3b224c",
    "#1c4332",
    "#4a2810",
    "#4a1525",
    "#2a3b4c",
];

fn deterministic_hash(input: &str) -> usize {
    let mut hash: i32 = 0;
    for byte in input.encode_utf16() {
        hash = hash.wrapping_shl(5).wrapping_sub(hash).wrapping_add(byte as i32);
    }
    hash.unsigned_abs() as usize
}

pub fn fallback_dominant_color(seed: &str) -> &'static str {
    let idx = deterministic_hash(seed) % FALLBACK_DOMINANT_COLORS.len();
    FALLBACK_DOMINANT_COLORS[idx]
}

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Generates a crisp Base64 SVG album cover data URL with vinyl grooves & typography
/// whenever an audio file lacks embedded cover art. Never uses the app icon!
pub fn generate_album_cover_svg(title: &str, artist: &str, album: &str) -> String {
    let album_name = if !album.trim().is_empty() {
        album.trim()
    } else if !title.trim().is_empty() {
        title.trim()
    } else {
        "Music"
    };
    let artist_name = if !artist.trim().is_empty() {
        artist.trim()
    } else {
        "Local Artist"
    };

    let hash_seed = format!("{}_{}", album_name, artist_name);
    let palette = &AESTHETIC_PALETTES[deterministic_hash(&hash_seed) % AESTHETIC_PALETTES.len()];

    let initials: String = album_name
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let initials = if initials.is_empty() {
        "M".to_string()
    } else {
        initials
    };

    let clean_album = truncate_ellipsis(album_name, 20);
    let clean_artist = truncate_ellipsis(artist_name, 23);

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 500 500" width="500" height="500">
  <defs>
    <linearGradient id="grad" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="{from}" />
      <stop offset="100%" stop-color="{to}" />
    </linearGradient>
    <radialGradient id="vinyl" cx="50%" cy="50%" r="50%">
      <stop offset="0%" stop-color="#000" stop-opacity="0" />
      <stop offset="60%" stop-color="#000" stop-opacity="0.15" />
      <stop offset="100%" stop-color="#000" stop-opacity="0.45" />
    </radialGradient>
  </defs>
  <rect width="500" height="500" fill="url(#grad)" rx="24" />
  <rect width="500" height="500" fill="url(#vinyl)" rx="24" />
  <circle cx="250" cy="210" r="160" fill="none" stroke="rgba(255,255,255,0.06)" stroke-width="2" />
  <circle cx="250" cy="210" r="120" fill="none" stroke="rgba(255,255,255,0.08)" stroke-width="2" />
  <circle cx="250" cy="210" r="80" fill="none" stroke="rgba(255,255,255,0.12)" stroke-width="2" />
  <circle cx="250" cy="210" r="42" fill="rgba(0,0,0,0.35)" stroke="{accent}" stroke-width="3" />
  <circle cx="250" cy="210" r="14" fill="#0b0f19" />
  <text x="250" y="222" font-family="sans-serif" font-weight="900" font-size="28" fill="{accent}" text-anchor="middle" letter-spacing="2">{initials}</text>
  <rect x="28" y="385" width="444" height="88" rx="14" fill="rgba(0,0,0,0.42)" />
  <text x="48" y="425" font-family="sans-serif" font-weight="800" font-size="22" fill="#ffffff">{album}</text>
  <text x="48" y="452" font-family="sans-serif" font-weight="600" font-size="15" fill="rgba(255,255,255,0.75)">{artist}</text>
</svg>"##,
        from = palette.from,
        to = palette.to,
        accent = palette.accent,
        initials = xml_escape(&initials),
        album = xml_escape(&clean_album),
        artist = xml_escape(&clean_artist),
    );

    let encoded = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
    format!("data:image/svg+xml;base64,{}", encoded)
}

fn truncate_ellipsis(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() > max_chars + 2 {
        let head: String = chars.into_iter().take(max_chars).collect();
        format!("{}...", head)
    } else {
        s.to_string()
    }
}

pub fn detect_codec(filename: &str, mime: Option<&str>) -> String {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".flac") {
        return "FLAC".to_string();
    }
    if lower.ends_with(".mp3") {
        return "MP3".to_string();
    }
    if lower.ends_with(".m4a") || lower.ends_with(".aac") {
        return "AAC / M4A".to_string();
    }
    if lower.ends_with(".wav") {
        return "WAV PCM".to_string();
    }
    if lower.ends_with(".ogg") || lower.ends_with(".opus") {
        return "OGG / OPUS".to_string();
    }
    if let Some(m) = mime {
        if m.contains("flac") {
            return "FLAC".to_string();
        }
        if m.contains("mpeg") {
            return "MP3".to_string();
        }
        if m.contains("mp4") || m.contains("aac") {
            return "AAC / M4A".to_string();
        }
    }
    "AUDIO".to_string()
}

pub fn parse_filename_fallback(filename: &str) -> (String, String, String) {
    let stem = filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(filename)
        .trim();

    // Strip common leading track numbers like "01 - Title" or "01. Title"
    let clean = stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == '-' || c == ' ');
    let effective = if clean.is_empty() { stem } else { clean };

    if let Some((artist, title)) = effective.split_once(" - ") {
        let a = artist.trim();
        let t = title.trim();
        if !a.is_empty() && !t.is_empty() {
            return (t.to_string(), a.to_string(), "Singles".to_string());
        }
    }

    (
        effective.to_string(),
        "Local Artist".to_string(),
        "Device Music".to_string(),
    )
}

/// Extracts metadata, duration, codec details, lyrics, and embedded album artwork
/// from MP3, FLAC, M4A, OGG, and WAV audio buffers using pure-Rust `lofty`.
pub fn extract_audio_metadata(bytes: &[u8], filename: &str, mime: Option<&str>) -> ExtractedMetadata {
    let (fb_title, fb_artist, fb_album) = parse_filename_fallback(filename);
    let mut codec = detect_codec(filename, mime);

    let mut title = fb_title;
    let mut artist = fb_artist;
    let mut album = fb_album;
    let mut track_number = None;
    let mut disc_number = None;
    let mut year = None;
    let mut genre = None;
    let mut lyrics = None;
    let mut artwork_bytes: Option<Vec<u8>> = None;
    let mut artwork_mime: Option<String> = None;
    let mut duration_seconds = 0.0;
    let mut bitrate = None;
    let mut sample_rate = None;
    let mut channels = None;
    let mut bit_depth = None;

    if let Some(tagged_file) = Probe::new(Cursor::new(bytes))
        .options(ParseOptions::new())
        .guess_file_type()
        .ok()
        .and_then(|p| p.read().ok())
    {
        let props = tagged_file.properties();
        duration_seconds = props.duration().as_secs_f64();
        bitrate = props.audio_bitrate();
        sample_rate = props.sample_rate();
        channels = props.channels();
        bit_depth = props.bit_depth();

        codec = format!("{:?}", tagged_file.file_type()).to_uppercase();

        if let Some(tag) = tagged_file.primary_tag().or_else(|| tagged_file.first_tag()) {
            if let Some(t) = tag.title() {
                let s = t.trim();
                if !s.is_empty() {
                    title = s.to_string();
                }
            }
            if let Some(a) = tag.artist() {
                let s = a.trim();
                if !s.is_empty() {
                    artist = s.to_string();
                }
            }
            if let Some(al) = tag.album() {
                let s = al.trim();
                if !s.is_empty() {
                    album = s.to_string();
                }
            }
            track_number = tag.track();
            disc_number = tag.disk();
            year = tag.year();
            if let Some(g) = tag.genre() {
                let s = g.trim();
                if !s.is_empty() {
                    genre = Some(s.to_string());
                }
            }
            // Check embedded USLT / SYLT / lyrics text
            for item in tag.items() {
                if matches!(item.key(), lofty::tag::ItemKey::Lyrics) {
                    if let Some(val) = item.value().text() {
                        let clean = val.trim();
                        if !clean.is_empty() {
                            lyrics = Some(clean.to_string());
                        }
                    }
                }
            }

            if let Some(pic) = tag.pictures().first() {
                let raw = pic.data();
                if raw.len() > 32 {
                    artwork_bytes = Some(raw.to_vec());
                    artwork_mime = Some(
                        pic.mime_type()
                            .map(|m| m.as_str().to_string())
                            .unwrap_or_else(|| "image/jpeg".to_string()),
                    );
                }
            }
        }
    }

    let cover_data_url = match (&artwork_bytes, &artwork_mime) {
        (Some(data), Some(m)) => {
            let b64 = base64::engine::general_purpose::STANDARD.encode(data);
            format!("data:{};base64,{}", m, b64)
        }
        _ => generate_album_cover_svg(&title, &artist, &album),
    };

    ExtractedMetadata {
        title,
        artist,
        album,
        track_number,
        disc_number,
        year,
        genre,
        lyrics,
        artwork_bytes,
        artwork_mime,
        cover_data_url,
        codec,
        duration_seconds,
        bitrate,
        sample_rate,
        channels,
        bit_depth,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filename_fallback() {
        let (title, artist, album) = parse_filename_fallback("02 - Linkin Park - Numb.flac");
        assert_eq!(artist, "Linkin Park");
        assert_eq!(title, "Numb");
        assert_eq!(album, "Singles");
    }

    #[test]
    fn test_svg_cover_generation_never_empty() {
        let url = generate_album_cover_svg("Midnight Horizon", "Neon Synth", "Circuit");
        assert!(url.starts_with("data:image/svg+xml;base64,"));
    }
}
