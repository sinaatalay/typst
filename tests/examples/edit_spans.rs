//! Probe: do glyph spans persist across Source::edit, and what is the
//! renumbering blast radius of an edit inside an equation?

use std::collections::HashMap;

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime};
use typst::layout::{Frame, FrameItem, Point};
use typst::syntax::{FileId, Source, Span, SpanKind};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

struct EditWorld {
    main: Source,
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

impl EditWorld {
    fn new(text: &str) -> Self {
        let fonts: Vec<_> = typst_assets::fonts()
            .chain(typst_dev_assets::fonts())
            .flat_map(|data| Font::iter(Bytes::new(data)))
            .collect();
        Self {
            main: Source::detached(text),
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
        }
    }
}

impl World for EditWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }
    fn main(&self) -> FileId {
        self.main.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::NotFound("only main".into()))
        }
    }
    fn file(&self, _: FileId) -> FileResult<Bytes> {
        Err(FileError::NotFound("no files".into()))
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }
    fn today(&self, _: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}

/// Collect (span_raw, char, x, y) for every glyph.
fn collect(frame: &Frame, off: Point, out: &mut Vec<(Span, String, f64, f64)>) {
    for (pos, item) in frame.items() {
        let p = *pos + off;
        match item {
            FrameItem::Group(g) => collect(&g.frame, p, out),
            FrameItem::Text(t) => {
                for g in &t.glyphs {
                    let txt = t.text[g.range()].to_string();
                    out.push((g.span.0, txt, p.x.to_pt(), p.y.to_pt()));
                }
            }
            _ => {}
        }
    }
}

fn key(span: Span) -> String {
    match span.get() {
        SpanKind::Detached => "detached".into(),
        SpanKind::Number { num, .. } => format!("{:?}", num),
        SpanKind::Range { range, .. } => format!("r{range:?}"),
    }
}

fn main() {
    let text = "#set page(width: auto, height: auto)\nSome prose here.\n$ a + b/c $\nMore prose after.\n$ x^2 + y $\nFinal line.";
    let mut world = EditWorld::new(text);

    let doc1 = typst::compile::<PagedDocument>(&world).output.expect("state 1");
    let mut g1 = Vec::new();
    for page in doc1.pages() {
        collect(&page.frame, Point::zero(), &mut g1);
    }

    // Edit INSIDE equation 1: replace `b` with `d`.
    let b_pos = world.main.text().find("b/c").unwrap();
    world.main.edit(b_pos..b_pos + 1, "d");

    let doc2 = typst::compile::<PagedDocument>(&world).output.expect("state 2");
    let mut g2 = Vec::new();
    for page in doc2.pages() {
        collect(&page.frame, Point::zero(), &mut g2);
    }

    let s1: HashMap<String, &(Span, String, f64, f64)> =
        g1.iter().map(|g| (key(g.0), g)).collect();
    let mut persisted = 0;
    let mut changed = Vec::new();
    for g in &g2 {
        let k = key(g.0);
        if k != "detached" && s1.contains_key(&k) {
            persisted += 1;
        } else {
            changed.push(format!("{:?} span={k}", g.1));
        }
    }
    println!("state1 glyphs: {} | state2 glyphs: {}", g1.len(), g2.len());
    println!("glyphs in state2 whose span existed in state1: {persisted}");
    println!("glyphs with NEW spans (renumber blast radius):");
    for c in &changed {
        println!("  {c}");
    }

    // Now edit OUTSIDE equations: insert a word in the first prose line.
    let p = world.main.text().find("prose").unwrap();
    world.main.edit(p..p, "inserted ");
    let doc3 = typst::compile::<PagedDocument>(&world).output.expect("state 3");
    let mut g3 = Vec::new();
    for page in doc3.pages() {
        collect(&page.frame, Point::zero(), &mut g3);
    }
    let s2: HashMap<String, &(Span, String, f64, f64)> =
        g2.iter().map(|g| (key(g.0), g)).collect();
    let mut persisted3 = 0;
    let mut changed3 = Vec::new();
    for g in &g3 {
        let k = key(g.0);
        if k != "detached" && s2.contains_key(&k) {
            persisted3 += 1;
        } else {
            changed3.push(format!("{:?} span={k}", g.1));
        }
    }
    println!("\nafter prose insertion: state3 glyphs: {}", g3.len());
    println!("glyphs in state3 whose span existed in state2: {persisted3}");
    println!("glyphs with NEW spans:");
    for c in &changed3 {
        println!("  {c}");
    }
}
