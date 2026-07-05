//! Probe: can document 2 in a bundle query element positions in documents 1 and 3?

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime};
use typst::introspection::Tag;
use typst::layout::{Frame, FrameItem, Point, Transform};
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Feature, Features, Library, LibraryExt, World};
use typst_bundle::{Bundle, BundleDocument, BundleFile};

struct ProbeWorld {
    main: Source,
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

impl ProbeWorld {
    fn new(text: &str) -> Self {
        let fonts: Vec<_> = typst_assets::fonts()
            .chain(typst_dev_assets::fonts())
            .flat_map(|data| Font::iter(Bytes::new(data)))
            .collect();
        Self {
            main: Source::detached(text),
            library: LazyHash::new(
                Library::builder()
                    .with_features(Features::from_iter([Feature::Bundle]))
                    .build(),
            ),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
        }
    }
}

impl World for ProbeWorld {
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

fn dump_tags(frame: &Frame, ts: Transform, out: &mut Vec<(String, Point)>) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(group) => {
                let ts = ts
                    .pre_concat(Transform::translate(pos.x, pos.y))
                    .pre_concat(group.transform);
                dump_tags(&group.frame, ts, out);
            }
            FrameItem::Tag(Tag::Start(elem, _)) => {
                out.push((
                    format!("{}:{:?}", elem.elem().name(), elem.label()),
                    pos.transform(ts),
                ));
            }
            FrameItem::Shape(shape, _) => {
                out.push((format!("shape:{:?}", shape.geometry), pos.transform(ts)));
            }
            _ => {}
        }
    }
}

fn main() {
    // State 2 queries the anchor positions of state 1 (behind) and state 3
    // (ahead) and typesets ticks at the position where the anchor sits in s1
    // and where it WILL land in s3.
    let text = r#"
#document("s1.svg")[
  #set page(width: 320pt, height: 180pt, margin: 0pt)
  #place(dx: 40pt, dy: 90pt)[#metadata((s: 1)) <a1> $x^2$]
]
#document("s2.svg")[
  #set page(width: 320pt, height: 180pt, margin: 0pt)
  #context {
    let prev = query(<a1>).first().location().position()
    let next = query(<a3>).first().location().position()
    place(dx: prev.x, dy: prev.y, square(size: 3pt, fill: blue))
    place(dx: next.x, dy: next.y, square(size: 3pt, fill: red))
  }
]
#document("s3.svg")[
  #set page(width: 320pt, height: 180pt, margin: 0pt)
  #place(dx: 120pt, dy: 40pt)[#metadata((s: 3)) <a3> $x^2$]
]
"#;

    let world = ProbeWorld::new(text);
    let warned = typst::compile::<Bundle>(&world);
    for w in warned.warnings.iter() {
        println!("WARNING: {}", w.message);
    }
    match warned.output {
        Ok(bundle) => {
            for (path, file) in bundle.files.iter() {
                if let BundleFile::Document(BundleDocument::Paged(doc, _)) = file {
                    println!("--- {:?} ---", path);
                    for page in doc.pages() {
                        let mut tags = Vec::new();
                        dump_tags(&page.frame, Transform::identity(), &mut tags);
                        for (name, pos) in tags {
                            println!("  {name} at ({:.3}, {:.3})", pos.x.to_pt(), pos.y.to_pt());
                        }
                    }
                }
            }
        }
        Err(errors) => {
            for e in errors.iter() {
                println!("ERROR: {:?}", e.message);
            }
        }
    }
}
