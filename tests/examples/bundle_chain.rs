//! Probe: chained cross-document layout dependencies vs the MAX_ITERS=5 cap.
//! Doc k's anchor x-position = doc k+1's anchor x-position - 10pt; doc 7 fixed.

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime};
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Feature, Features, Library, LibraryExt, World};
use typst_bundle::Bundle;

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

fn main() {
    let mut text = String::new();
    let n = 7;
    for k in 1..=n {
        if k < n {
            text.push_str(&format!(
                r#"
#document("s{k}.svg")[
  #set page(width: 320pt, height: 60pt, margin: 0pt)
  #context {{
    let nxt = query(<a{next}>)
    let x = if nxt.len() == 0 {{ 100pt }} else {{ nxt.first().location().position().x - 10pt }}
    place(dx: x, dy: 20pt)[#metadata((s: {k})) <a{k}> tick{k}]
  }}
]
"#,
                next = k + 1
            ));
        } else {
            text.push_str(&format!(
                r#"
#document("s{k}.svg")[
  #set page(width: 320pt, height: 60pt, margin: 0pt)
  #place(dx: 200pt, dy: 20pt)[#metadata((s: {k})) <a{k}> tick{k}]
]
"#
            ));
        }
    }

    let world = ProbeWorld::new(&text);
    let warned = typst::compile::<Bundle>(&world);
    println!("warnings: {}", warned.warnings.len());
    for w in warned.warnings.iter() {
        println!("WARNING: {}", w.message);
    }
    match warned.output {
        Ok(_) => println!("compiled OK (possibly unconverged)"),
        Err(errors) => {
            for e in errors.iter() {
                println!("ERROR: {:?}", e.message);
            }
        }
    }
}
