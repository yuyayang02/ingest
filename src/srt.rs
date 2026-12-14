use anyhow::{Context, Result, ensure};

pub(crate) fn extract_text(content: &str) -> Result<String> {
    let mut text = Vec::new();
    let mut lines = content
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim);
    while let Some(line) = lines.find(|line| !line.is_empty()) {
        let timing = if line.bytes().all(|c| c.is_ascii_digit()) {
            lines.next().context("missing SRT timeline after index")?
        } else {
            line
        };
        let (start, end) = timing
            .split_once("-->")
            .context("missing SRT time separator")?;
        let (start, end) = (start.trim(), end.trim());
        ensure!(
            is_timestamp(start) && is_timestamp(end) && start <= end,
            "invalid SRT timeline: {timing:?}"
        );

        for line in lines.by_ref().take_while(|line| !line.is_empty()) {
            let line = [("<i>", "</i>"), ("<b>", "</b>"), ("<u>", "</u>")]
                .into_iter()
                .find_map(|(open, close)| line.strip_prefix(open)?.strip_suffix(close))
                .unwrap_or(line)
                .trim();
            if !line.is_empty() {
                text.push(line);
            }
        }
    }
    Ok(text.join("\n"))
}

fn is_timestamp(s: &str) -> bool {
    s.len() == 12
        && s.bytes().enumerate().all(|(i, b)| match i {
            2 | 5 => b == b':',
            8 => b == b',',
            _ => b.is_ascii_digit(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_text_without_losing_code_or_numbers() {
        let srt = "1
00:00:00,000 --> 00:00:01,000
Vec<T>
42

2
00:00:01,000 --> 00:00:02,000
<i>A --> B</i>";
        assert_eq!(extract_text(srt).unwrap(), "Vec<T>\n42\nA --> B");
    }

    #[test]
    fn rejects_invalid_timelines() {
        assert!(extract_text("1\nnot a timeline").is_err());
        assert!(extract_text("00:00:02,000 --> 00:00:01,000").is_err());
    }
}
