use anyhow::{Context, Result, ensure};
use url::Url;

pub(crate) struct Video {
    bv: String,
}

impl Video {
    pub(crate) fn parse(input: &str) -> Result<Self> {
        const INVALID: &str = "expected a full bilibili.com/video/BV... link";
        ensure!(
            (input.starts_with("https://") || input.starts_with("http://"))
                && !input.contains(['\\', '\n', '\r', '\t']),
            INVALID
        );
        let url = Url::parse(input).context(INVALID)?;
        ensure!(
            matches!(url.host_str(), Some("bilibili.com" | "www.bilibili.com"))
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none(),
            INVALID
        );
        ensure!(
            !url.query_pairs().any(|(key, _)| key == "p"),
            "multi-part links are not supported; remove the p parameter"
        );
        let path = url.path().strip_prefix("/video/").context(INVALID)?;
        let bv = path.strip_suffix('/').unwrap_or(path);
        ensure!(
            bv.starts_with("BV") && bv.len() == 12 && bv.bytes().all(|b| b.is_ascii_alphanumeric()),
            INVALID
        );
        Ok(Self { bv: bv.to_owned() })
    }

    pub(crate) fn bv(&self) -> &str {
        &self.bv
    }

    pub(crate) fn url(&self) -> String {
        format!("https://www.bilibili.com/video/{}", self.bv)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_sharing_links() {
        let video = Video::parse("http://bilibili.com/video/BV1X9sA6FEjZ/?vd_source=x#t").unwrap();
        assert_eq!(video.bv(), "BV1X9sA6FEjZ");
        assert_eq!(video.url(), "https://www.bilibili.com/video/BV1X9sA6FEjZ");
    }

    #[test]
    fn rejects_parts_and_invalid_video_links() {
        for url in [
            "https://www.bilibili.com/video/BV1X9sA6FEjZ/?x=1&p=2",
            "https://www.bilibili.com/video/BV1X9sA6FEjZ?%70=2",
            "https://b23.tv/abc",
            "https://www.bilibili.com/video/av170001",
            "https://example.com/video/BV1X9sA6FEjZ",
            "https:www.bilibili.com/video/BV1X9sA6FEjZ",
            "https://www.bilibili.com/video/BV1X9sA6FEjZ/extra",
            "https://www.bilibili.com/video/BV12",
            "https://www.bilibili.com/video/BV1X9sA6FE-Z",
        ] {
            assert!(Video::parse(url).is_err(), "{url}");
        }
    }
}
