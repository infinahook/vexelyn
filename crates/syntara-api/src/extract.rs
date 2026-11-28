//! Provider-independent document extraction.

#[derive(Debug, Clone)]
pub struct Extraction {
    pub text: String,
    pub pages: Option<usize>,
    pub status: String,
}

pub fn extract(media_type: &str, bytes: &[u8]) -> Result<Extraction, String> {
    if bytes.contains(&0)
        && !media_type.starts_with("application/pdf")
        && !matches!(
            media_type,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
                | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                | "application/vnd.openxmlformats-officedocument.presentationml.presentation"
        )
    {
        return Err("binary document content is not supported".to_owned());
    }
    if matches!(
        media_type,
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            | "application/vnd.openxmlformats-officedocument.presentationml.presentation"
    ) {
        return extract_office(media_type, bytes);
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

fn extract_office(media_type: &str, bytes: &[u8]) -> Result<Extraction, String> {
    if bytes.len() > 20_000_000 {
        return Err("Office document exceeds 20 MB".to_owned());
    }
    let reader = std::io::Cursor::new(bytes);
    let mut archive =
        zip::ZipArchive::new(reader).map_err(|error| format!("invalid Office archive: {error}"))?;
    if media_type.ends_with("wordprocessingml.document") {
        let xml = read_zip_text(&mut archive, "word/document.xml")?;
        let text = office_xml_text(&xml, true);
        return Ok(Extraction {
            text,
            pages: None,
            status: "ready".to_owned(),
        });
    }
    if media_type.ends_with("presentationml.presentation") {
        let mut names = (1..=500)
            .map(|index| format!("ppt/slides/slide{index}.xml"))
            .filter(|name| archive.by_name(name).is_ok())
            .collect::<Vec<_>>();
        if names.is_empty() {
            return Err("presentation contains no slides".to_owned());
        }
        names.sort();
        let mut text = String::new();
        for (index, name) in names.iter().enumerate() {
            let xml = read_zip_text(&mut archive, name)?;
            text.push_str(&format!(
                "\n\n--- Slide {} ---\n{}",
                index + 1,
                office_xml_text(&xml, false)
            ));
        }
        return Ok(Extraction {
            text,
            pages: Some(names.len()),
            status: "ready".to_owned(),
        });
    }
    let shared = archive
        .by_name("xl/sharedStrings.xml")
        .ok()
        .and_then(|mut entry| {
            let mut xml = String::new();
            std::io::Read::read_to_string(&mut entry, &mut xml).ok()?;
            Some(shared_strings(&xml))
        })
        .unwrap_or_default();
    let sheet = read_zip_text(&mut archive, "xl/worksheets/sheet1.xml")?;
    let rows = sheet_rows(&sheet, &shared);
    if rows.is_empty() {
        return Err("worksheet contains no readable rows".to_owned());
    }
    Ok(Extraction {
        text: format!("--- Sheet 1 ---\n{}", rows.join("\n")),
        pages: Some(rows.len()),
        status: "ready".to_owned(),
    })
}

fn read_zip_text(
    archive: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>,
    name: &str,
) -> Result<String, String> {
    let mut entry = archive
        .by_name(name)
        .map_err(|_| format!("missing Office part {name}"))?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut entry, &mut text).map_err(|error| error.to_string())?;
    Ok(text)
}

fn office_xml_text(xml: &str, word: bool) -> String {
    let mut text = xml
        .replace("</w:p>", "\n")
        .replace("</w:tr>", "\n")
        .replace("</w:tc>", "\t")
        .replace("</a:p>", "\n");
    if !word {
        text = text.replace("</a:t>", " ");
    }
    let mut output = String::new();
    let mut in_tag = false;
    for character in text.chars() {
        match character {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => output.push(character),
            _ => {}
        }
    }
    output
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .lines()
        .map(|line| line.trim_end().to_owned())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

fn shared_strings(xml: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<si>") {
        rest = &rest[start + 4..];
        let Some(end) = rest.find("</si>") else { break };
        values.push(office_xml_text(&rest[..end], false));
        rest = &rest[end + 5..];
    }
    values
}

fn sheet_rows(xml: &str, shared: &[String]) -> Vec<String> {
    let mut rows = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<row") {
        rest = &rest[start..];
        let Some(end) = rest.find("</row>") else {
            break;
        };
        let row = &rest[..end];
        let mut cells = Vec::new();
        let mut cell_rest = row;
        while let Some(cell_start) = cell_rest.find("<c ") {
            cell_rest = &cell_rest[cell_start..];
            let Some(cell_end) = cell_rest.find("</c>") else {
                break;
            };
            let cell = &cell_rest[..cell_end];
            let value = if let Some(start) = cell.find("<v>") {
                cell[start + 3..]
                    .split("</v>")
                    .next()
                    .unwrap_or("")
                    .to_owned()
            } else if let Some(start) = cell.find("<t>") {
                cell[start + 3..]
                    .split("</t>")
                    .next()
                    .unwrap_or("")
                    .to_owned()
            } else {
                String::new()
            };
            let value = if cell.contains("t=\"s\"") {
                value
                    .parse::<usize>()
                    .ok()
                    .and_then(|index| shared.get(index).cloned())
                    .unwrap_or_default()
            } else {
                value
            };
            cells.push(value);
            cell_rest = &cell_rest[cell_end + 4..];
        }
        if !cells.iter().all(|cell| cell.trim().is_empty()) {
            rows.push(cells.join("\t"));
        }
        rest = &rest[end + 6..];
    }
    rows
}

#[cfg(test)]
mod office_tests {
    use super::*;

    #[test]
    fn extracts_docx_paragraphs() {
        use std::io::{Cursor, Write};
        let mut buffer = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buffer);
            zip.start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(br#"<w:document><w:body><w:p><w:r><w:t>Hello DOCX</w:t></w:r></w:p><w:p><w:r><w:t>Second line</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
            zip.finish().unwrap();
        }
        let extraction = extract(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            buffer.get_ref(),
        )
        .unwrap();
        assert!(extraction.text.contains("Hello DOCX"));
        assert!(extraction.text.contains("Second line"));
    }

    #[test]
    fn extracts_xlsx_shared_strings() {
        use std::io::{Cursor, Write};
        let mut buffer = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buffer);
            zip.start_file(
                "xl/sharedStrings.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(br#"<sst><si><t>Name</t></si><si><t>Ada</t></si></sst>"#)
                .unwrap();
            zip.start_file(
                "xl/worksheets/sheet1.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(br#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row></sheetData></worksheet>"#).unwrap();
            zip.finish().unwrap();
        }
        let extraction = extract(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            buffer.get_ref(),
        )
        .unwrap();
        assert!(extraction.text.contains("Name\tAda"));
    }
}
