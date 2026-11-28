//! Provider-independent document extraction.

#[derive(Debug, Clone)]
pub struct Extraction {
    pub text: String,
    pub pages: Option<usize>,
    pub status: String,
}

pub fn extract(media_type: &str, bytes: &[u8]) -> Result<Extraction, String> {
    if bytes.contains(&0) && !media_type.starts_with("application/pdf") {
        return Err("binary document content is not supported".to_owned());
    }
    match media_type {
        "application/pdf" => {
            if !bytes.starts_with(b"%PDF-") {
                return Err("PDF signature is invalid".to_owned());
            }
            if bytes.len() > 10_000_000 {
                return Err("PDF exceeds 10 MB".to_owned());
            }
            let pages = pdf_extract::extract_text_from_mem_by_pages(bytes)
                .map_err(|error| format!("PDF extraction failed: {error}"))?;
            if pages.len() > 100 {
                return Err("PDF exceeds 100 pages".to_owned());
            }
            let mut text = String::new();
            for (index, page) in pages.iter().enumerate() {
                if page.trim().is_empty() {
                    continue;
                }
                text.push_str(&format!("\n\n--- Page {} ---\n{}", index + 1, page));
            }
            if text.trim().is_empty() {
                return Ok(Extraction {
                    text: String::new(),
                    pages: Some(pages.len()),
                    status: "needs_ocr".to_owned(),
                });
            }
            Ok(Extraction {
                text,
                pages: Some(pages.len()),
                status: "ready".to_owned(),
            })
        }
        media_type
            if media_type.starts_with("text/")
                || matches!(
                    media_type,
                    "application/json"
                        | "application/xml"
                        | "application/x-yaml"
                        | "application/javascript"
                        | "application/typescript"
                        | "application/x-rust"
                        | "application/sql"
                ) =>
        {
            let text = String::from_utf8(bytes.to_vec())
                .map_err(|_| "document is not valid UTF-8".to_owned())?;
            Ok(Extraction {
                text,
                pages: None,
                status: "ready".to_owned(),
            })
        }
        _ => Err(format!("unsupported document type '{media_type}'")),
    }
}
