//! Dumps the frame structure of equations for provenance analysis.

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime};
use typst::introspection::Tag;
use typst::layout::{Frame, FrameItem, Point};
use typst_layout::PagedDocument;
use typst::syntax::{FileId, Source, Span};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

struct DumpWorld {
    main: Source,
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

impl DumpWorld {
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

impl World for DumpWorld {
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

fn snippet(source: &Source, span: Span) -> String {
    use typst::syntax::SpanKind;
    let range = match span.get() {
        SpanKind::Detached => None,
        SpanKind::Number { num, .. } => source.range(num, None),
        SpanKind::Range { range, .. } => Some(range),
    };
    match range {
        Some(range) => format!("{:?}@{:?}", &source.text()[range.clone()], range),
        None => "<detached>".into(),
    }
}

fn dump(frame: &Frame, source: &Source, indent: usize) {
    let pad = "  ".repeat(indent);
    println!(
        "{pad}Frame size={:?}x{:?} baseline={:?} kind={:?}",
        frame.width(),
        frame.height(),
        frame.baseline(),
        frame.kind()
    );
    for (pos, item) in frame.items() {
        dump_item(pos, item, source, indent + 1);
    }
}

fn dump_item(pos: &Point, item: &FrameItem, source: &Source, indent: usize) {
    let pad = "  ".repeat(indent);
    match item {
        FrameItem::Group(group) => {
            println!(
                "{pad}Group at {pos:?} label={:?} clip={} parent={:?}",
                group.label,
                group.clip.is_some(),
                group.parent
            );
            dump(&group.frame, source, indent + 1);
        }
        FrameItem::Text(text) => {
            println!("{pad}Text({:?}) at {pos:?} size={:?}", text.text, text.size);
            for g in &text.glyphs {
                println!(
                    "{pad}  glyph id={} text_range={:?} span=({}, off={}) x_adv={:?}",
                    g.id,
                    g.range(),
                    snippet(source, g.span.0),
                    g.span.1,
                    g.x_advance,
                );
            }
        }
        FrameItem::Shape(shape, span) => {
            println!("{pad}Shape({:?}) at {pos:?} span={}", shape.geometry, snippet(source, *span));
        }
        FrameItem::Image(..) => println!("{pad}Image at {pos:?}"),
        FrameItem::Link(..) => println!("{pad}Link at {pos:?}"),
        FrameItem::Tag(tag) => match tag {
            Tag::Start(elem, _) => println!(
                "{pad}Tag::Start({}, label={:?}) at {pos:?}",
                elem.elem().name(),
                elem.label()
            ),
            Tag::End(loc, _, _) => println!("{pad}Tag::End({loc:?}) at {pos:?}"),
        },
    }
}

fn main() {
    let cases = [
        ("simple", "#set page(width: auto, height: auto)\n$ x^2 + 1 = (a+b)/c $"),
        (
            "tagged",
            "#set page(width: auto, height: auto)\n$ p + #[#metadata(\"k\") <mk>] q $",
        ),
        (
            "labeled-subexpr",
            "#set page(width: auto, height: auto)\n$ a + #[$(x + y)$ <part>] ^ 3 $",
        ),
        (
            "text-fill",
            "#set page(width: auto, height: auto)\n$ a + text(fill: #red, b + c) + d $",
        ),
        ("sqrt-stretch", "#set page(width: auto, height: auto)\n$ sqrt(x/y) lr(( a + b/c )) $"),
        ("multichar", "#set page(width: auto, height: auto)\n$ sin(alpha) + 23.5 x y $"),
        ("control-plain", "#set page(width: auto, height: auto)\n$ p + q $"),
        ("metadata-bare", "#set page(width: auto, height: auto)\n$ p + #metadata(\"k\") q $"),
        ("class-wrap", "#set page(width: auto, height: auto)\n$ p class(\"binary\", #[#metadata(\"k\")]) q $"),
        ("ligature-text", "#set page(width: auto, height: auto)\nWaffle text."),
    ];

    for (name, text) in cases {
        println!("==================== CASE {name} ====================");
        println!("SOURCE: {text:?}");
        let world = DumpWorld::new(text);
        match typst::compile::<PagedDocument>(&world).output {
            Ok(doc) => {
                for page in doc.pages() {
                    dump(&page.frame, &world.main, 0);
                }
            }
            Err(errors) => {
                for e in errors.iter() {
                    println!("ERROR: {:?}", e.message);
                }
            }
        }
        println!();
    }
}
