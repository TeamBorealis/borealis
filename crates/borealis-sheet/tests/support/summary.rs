//! A compact, stable text summary of a PDF for the structural goldens: per page the
//! marked-content roles, text-show operators, colours and widget names.

use lopdf::content::Content;
use lopdf::{Document, Object};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

fn num(o: &Object) -> String {
    match o {
        Object::Integer(i) => i.to_string(),
        Object::Real(r) => format!("{r:.3}"),
        _ => "?".into(),
    }
}

/// Summary of one page: marked-content roles, text-show operators, colours.
pub fn page_summary(
    doc: &Document,
    page: lopdf::ObjectId,
) -> (BTreeMap<String, usize>, usize, BTreeSet<String>) {
    let bytes = doc.get_page_content(page);
    let content = Content::decode(&bytes).expect("content decodes");
    let (mut roles, mut texts, mut colours) = (BTreeMap::new(), 0, BTreeSet::new());
    for op in &content.operations {
        match op.operator.as_str() {
            "BDC" => {
                let tag = op
                    .operands
                    .first()
                    .and_then(|o| o.as_name().ok())
                    .unwrap_or(b"?");
                *roles
                    .entry(String::from_utf8_lossy(tag).into_owned())
                    .or_insert(0) += 1;
            }
            "Tj" | "TJ" | "'" | "\"" => texts += 1,
            "rg" | "RG" | "g" | "G" | "k" | "K" => {
                let vals: Vec<String> = op.operands.iter().map(num).collect();
                colours.insert(format!("{} {}", vals.join(" "), op.operator));
            }
            _ => {}
        }
    }
    (roles, texts, colours)
}

pub fn summarize(pdf: &[u8]) -> String {
    let doc = Document::load_mem(pdf).expect("parses");
    let pages = doc.get_pages();
    let mut out = format!("pages: {}\n", pages.len());
    let mut all = BTreeSet::new();
    for (n, id) in &pages {
        let (roles, texts, colours) = page_summary(&doc, *id);
        let names = super::page_widgets(&doc, *id);
        let _ = writeln!(out, "page {n}");
        let roles: Vec<String> = roles.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let _ = writeln!(out, "  roles: {}", roles.join(" "));
        let _ = writeln!(out, "  text-ops: {texts}");
        let _ = writeln!(
            out,
            "  colours ({}): {}",
            colours.len(),
            colours.iter().cloned().collect::<Vec<_>>().join("; ")
        );
        let _ = writeln!(out, "  fields ({}):", names.len());
        for name in &names {
            let _ = writeln!(out, "    {name}");
        }
        all.extend(names);
    }
    let _ = writeln!(out, "document fields: {}", all.len());
    out
}
