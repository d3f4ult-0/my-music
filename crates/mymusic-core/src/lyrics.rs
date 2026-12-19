use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricLine {
    pub time: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricsData {
    #[serde(default)]
    pub id: i64,
    pub song_id: i64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    pub synced: bool,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub lines: Vec<LyricLine>,
    #[serde(default)]
    pub raw_text: Option<String>,
    #[serde(default)]
    pub lyrics_text: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsCreateRequest {
    pub lyrics_text: String,
    #[serde(default)]
    pub synced: Option<bool>,
    #[serde(default)]
    pub provider: Option<String>,
}

/// Parses LRC timestamped lyrics or plain text lyrics into ordered lines.
/// Supports formats like `[01:23.45] text`, `[01:23] text`, `[01:23.456] text`,
/// and multiple timestamps per line like `[00:10.00][01:20.00] Chorus line`.
pub fn parse_lrc(raw_text: &str) -> (bool, Vec<LyricLine>) {
    if raw_text.trim().is_empty() {
        return (false, Vec::new());
    }

    let mut synced_lines: Vec<LyricLine> = Vec::new();
    let mut has_timestamp = false;

    for raw_line in raw_text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let mut timestamps = Vec::new();
        let mut cursor = trimmed;

        while cursor.starts_with('[') {
            if let Some(close_idx) = cursor.find(']') {
                let inside = &cursor[1..close_idx];
                if let Some(secs) = parse_lrc_timestamp(inside) {
                    timestamps.push(secs);
                    cursor = cursor[close_idx + 1..].trim_start();
                    continue;
                } else {
                    // Metadata tag like [ar:Artist] or [ti:Title] -> skip line if no timestamps follow
                    cursor = cursor[close_idx + 1..].trim_start();
                    if cursor.is_empty() {
                        break;
                    }
                    continue;
                }
            }
            break;
        }

        if !timestamps.is_empty() {
            has_timestamp = true;
            let text = cursor.trim().to_string();
            for t in timestamps {
                synced_lines.push(LyricLine { time: t, text: text.clone() });
            }
        }
    }

    if has_timestamp && !synced_lines.is_empty() {
        synced_lines.sort_by(|a, b| a.time.total_cmp(&b.time));
        return (true, synced_lines);
    }

    // Fallback: plain text lines spaced every 4 seconds
    let plain_lines = raw_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .enumerate()
        .map(|(idx, l)| LyricLine {
            time: (idx as f64) * 4.0,
            text: l.to_string(),
        })
        .collect();

    (false, plain_lines)
}

pub fn is_synced_lrc(raw_text: &str) -> bool {
    parse_lrc(raw_text).0
}

fn parse_lrc_timestamp(inside: &str) -> Option<f64> {
    let (min_part, sec_part) = inside.split_once(':')?;
    if min_part.is_empty() || min_part.len() > 3 || !min_part.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mins: f64 = min_part.parse().ok()?;
    let (whole_sec, frac_sec) = match sec_part.split_once('.') {
        Some((s, ms)) => {
            if s.len() != 2 || !s.chars().all(|c| c.is_ascii_digit()) || ms.is_empty() || !ms.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let s_val: f64 = s.parse().ok()?;
            let ms_val: f64 = ms.parse().ok()?;
            let divisor = 10f64.powi(ms.len() as i32);
            (s_val, ms_val / divisor)
        }
        None => {
            if sec_part.len() != 2 || !sec_part.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            (sec_part.parse::<f64>().ok()?, 0.0)
        }
    };
    Some(((mins * 60.0 + whole_sec + frac_sec) * 1000.0).round() / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_synced_lrc() {
        let sample = "[ar:Linkin Park]\n[00:12.50] In the end\n[00:16.80][01:02.10] It doesn't even matter";
        let (synced, lines) = parse_lrc(sample);
        assert!(synced);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].time, 12.5);
        assert_eq!(lines[0].text, "In the end");
        assert_eq!(lines[1].time, 16.8);
        assert_eq!(lines[2].time, 62.1);
    }

    #[test]
    fn test_parse_plain_lyrics() {
        let sample = "First verse line\nSecond verse line\n";
        let (synced, lines) = parse_lrc(sample);
        assert!(!synced);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "First verse line");
    }
}
