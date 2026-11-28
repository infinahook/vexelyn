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

/// Pick the most query-relevant text chunks without exceeding a character
/// budget. Page markers such as `--- Page 3 ---` are preserved in the output.
pub fn relevant_chunks(text: &str, query: &str, max_chars: usize) -> Vec<String> {
    if text.chars().count() <= max_chars {
        return vec![text.to_owned()];
    }
    let words = query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.len() > 3)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut page = 0usize;
    let mut chunk = String::new();
    let mut chunks: Vec<(usize, String)> = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("--- Page ") {
            page += 1;
        }
        chunk.push_str(line);
        chunk.push('\n');
        if chunk.chars().count() >= 1200 {
            chunks.push((page, std::mem::take(&mut chunk)));
        }
    }
    if !chunk.trim().is_empty() {
        chunks.push((page, chunk));
    }
    if chunks.is_empty() {
        return vec![text.to_owned()];
    }
    let mut scored = chunks
        .into_iter()
        .enumerate()
        .map(|(index, (page, body))| {
            let lower = body.to_lowercase();
            let score = words
                .iter()
                .filter(|word| lower.contains(word.as_str()))
                .count();
            (score, index, page, body)
        })
        .collect::<Vec<_>>();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut chosen = Vec::new();
    let mut used = 0usize;
    for (_, index, page, body) in scored {
        let body = if body.chars().count() > max_chars {
            body.chars().take(max_chars).collect::<String>()
        } else {
            body
        };
        if used + body.chars().count() > max_chars && !chosen.is_empty() {
            break;
        }
        used += body.chars().count();
        let text = if page > 0 {
            format!("--- Page {page} ---\n{}", body.trim())
        } else {
            body.trim().to_owned()
        };
        chosen.push((index, text));
        if used >= max_chars {
            break;
        }
    }
    chosen.sort_by_key(|(index, _)| *index);
    chosen.into_iter().map(|(_, text)| text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_relevant_chunks_within_budget() {
        let text = format!(
            "intro\n{}\n--- Page 2 ---\nThe pricing section is here.\n{}",
            "unrelated filler ".repeat(200),
            "more filler ".repeat(200)
        );
        let chunks = relevant_chunks(&text, "pricing", 1500);
        assert!(chunks.join("\n").contains("pricing section"));
        assert!(chunks.join("\n").chars().count() <= 1700);
    }

    #[test]
    fn returns_short_documents_whole() {
        let chunks = relevant_chunks("short document", "anything", 1000);
        assert_eq!(chunks, vec!["short document"]);
    }
}
