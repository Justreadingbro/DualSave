pub mod icons;
pub mod theme;
pub mod widgets;

use chrono::{DateTime, Local, Utc};

pub use icons::Icon;
pub use theme::{apply_theme, pal, Palette};

pub fn fmt_time(time: Option<DateTime<Utc>>) -> String {
    match time {
        Some(t) => t
            .with_timezone(&Local)
            .format("%d %b %Y, %H:%M")
            .to_string(),
        None => "never".to_string(),
    }
}

pub fn fmt_relative(time: Option<DateTime<Utc>>) -> String {
    let Some(t) = time else {
        return "never".to_string();
    };
    let secs = (Utc::now() - t).num_seconds();
    if secs < 0 {
        return fmt_time(Some(t));
    }
    match secs {
        0..=59 => "just now".to_string(),
        60..=3599 => plural(secs / 60, "minute"),
        3600..=86_399 => plural(secs / 3600, "hour"),
        86_400..=2_591_999 => plural(secs / 86_400, "day"),
        _ => fmt_time(Some(t)),
    }
}

fn plural(n: i64, unit: &str) -> String {
    if n == 1 {
        format!("1 {unit} ago")
    } else {
        format!("{n} {unit}s ago")
    }
}

pub fn fmt_size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1_048_576.0 {
        format!("{:.1} MB", b / 1_048_576.0)
    } else if b >= 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(c) = word.chars().next() {
            out.extend(c.to_uppercase());
        }
    }
    if out.is_empty() {
        out.push('?');
    }
    out
}

pub fn name_hue(name: &str) -> f32 {
    let mut h: u32 = 2_166_136_261;
    for b in name.to_lowercase().bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(16_777_619);
    }
    (h % 360) as f32 / 360.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_handles_edge_cases() {
        assert_eq!(initials("Alpha Beta Gamma"), "AB");
        assert_eq!(initials("  "), "?");
        assert_eq!(initials("zed"), "Z");
    }

    #[test]
    fn size_and_relative_formatting() {
        assert_eq!(fmt_size(512), "512 B");
        assert_eq!(fmt_size(2048), "2.0 KB");
        assert_eq!(fmt_relative(None), "never");
        assert_eq!(fmt_relative(Some(Utc::now())), "just now");
        assert_eq!(
            fmt_relative(Some(Utc::now() - chrono::Duration::hours(3))),
            "3 hours ago"
        );
    }

    #[test]
    fn hue_is_stable_and_in_range() {
        assert_eq!(name_hue("Alpha"), name_hue("alpha"));
        assert!((0.0..1.0).contains(&name_hue("x")));
    }
}
