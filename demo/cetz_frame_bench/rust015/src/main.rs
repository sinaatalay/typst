use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use std::{fs::File, io::BufWriter};

use clap::{Parser, ValueEnum};
use typst::diag::FileResult;
use typst::foundations::{Bytes, Datetime, Dict, IntoValue};
use typst::layout::{Frame, FrameItem};
use typst::syntax::{FileId, RootedPath, Source, Span, SpanKind, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::{Library, LibraryExt, World};
use typst_kit::downloader::SystemDownloader;
use typst_kit::files::{FileStore, FsRoot, SystemFiles};
use typst_kit::fonts::{self, FontStore};
use typst_kit::packages::SystemPackages;
use typst_layout::PagedDocument;
use typst_utils::LazyHash;

#[derive(Parser)]
struct Args {
    #[arg(long, default_value_t = 30)]
    frames: usize,
    #[arg(long, default_value_t = 5)]
    warmup: usize,
    #[arg(long, default_value = "../scene.typ")]
    input: PathBuf,
    #[arg(long)]
    constant_frame: Option<usize>,
    #[arg(long)]
    trace_json: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = FrameMode::Input)]
    frame_mode: FrameMode,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum FrameMode {
    /// Pass frame through sys.inputs.frame. This matches normal CLI usage.
    Input,
    /// Keep Library stable and replace __FRAME__ in the main source.
    Source,
}

struct BenchEnv {
    main: FileId,
    files: Arc<FileStore<SystemFiles>>,
    fonts: Arc<FontStore>,
    source_template: Option<Arc<String>>,
    frame_mode: FrameMode,
}

impl BenchEnv {
    fn new(input: PathBuf, frame_mode: FrameMode) -> Self {
        let input = input.canonicalize().expect("input path must exist");
        let source_template = if matches!(frame_mode, FrameMode::Source) {
            let text = fs::read_to_string(&input).expect("input source must be utf8");
            assert!(
                text.contains("__FRAME__"),
                "--frame-mode source requires the main source to contain __FRAME__"
            );
            Some(Arc::new(text))
        } else {
            None
        };
        let project_root = input.parent().expect("input must have a parent").to_path_buf();
        let main_path = input
            .file_name()
            .expect("input must have a file name")
            .to_string_lossy()
            .to_string();

        let packages = SystemPackages::new(SystemDownloader::new("typst-video-layout-bench/0.1"));
        let files = Arc::new(FileStore::new(SystemFiles::new(
            FsRoot::new(project_root),
            packages,
        )));

        let mut fonts = FontStore::new();
        fonts.extend(fonts::embedded());

        Self {
            main: RootedPath::new(
                VirtualRoot::Project,
                VirtualPath::new(&main_path).expect("valid main virtual path"),
            )
            .intern(),
            files,
            fonts: Arc::new(fonts),
            source_template,
            frame_mode,
        }
    }

    fn world(&self, frame: usize) -> BenchWorld {
        let library = match self.frame_mode {
            FrameMode::Input => {
                let mut inputs = Dict::new();
                inputs.insert("frame".into(), frame.to_string().into_value());
                Library::builder().with_inputs(inputs).build()
            }
            FrameMode::Source => Library::builder().build(),
        };

        BenchWorld {
            main: self.main,
            library: LazyHash::new(library),
            files: self.files.clone(),
            fonts: self.fonts.clone(),
            source_template: self.source_template.clone(),
            frame_mode: self.frame_mode,
            frame,
        }
    }
}

struct BenchWorld {
    main: FileId,
    library: LazyHash<Library>,
    files: Arc<FileStore<SystemFiles>>,
    fonts: Arc<FontStore>,
    source_template: Option<Arc<String>>,
    frame_mode: FrameMode,
    frame: usize,
}

impl World for BenchWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.book()
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if matches!(self.frame_mode, FrameMode::Source) && id == self.main {
            let template = self.source_template.as_ref().expect("source template exists");
            return Ok(Source::new(
                id,
                template.replace("__FRAME__", &self.frame.to_string()),
            ));
        }
        self.files.source(id)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if matches!(self.frame_mode, FrameMode::Source) && id == self.main {
            let template = self.source_template.as_ref().expect("source template exists");
            return Ok(Bytes::from_string(
                template.replace("__FRAME__", &self.frame.to_string()),
            ));
        }
        self.files.file(id)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.font(index)
    }

    fn today(&self, _: Option<typst::foundations::Duration>) -> Option<Datetime> {
        Some(Datetime::from_ymd(1970, 1, 1).unwrap())
    }
}

fn count_frame(frame: &Frame) -> (usize, usize) {
    let mut items = 0;
    let mut shapes = 0;

    for (_, item) in frame.items() {
        items += 1;
        match item {
            FrameItem::Group(group) => {
                let (child_items, child_shapes) = count_frame(&group.frame);
                items += child_items;
                shapes += child_shapes;
            }
            FrameItem::Shape(..) => shapes += 1,
            FrameItem::Text(_)
            | FrameItem::Image(..)
            | FrameItem::Link(..)
            | FrameItem::Tag(_) => {}
        }
    }

    (items, shapes)
}

fn compile_frame(env: &BenchEnv, frame: usize) -> (f64, usize, usize, usize) {
    let world = env.world(frame);

    let start = Instant::now();
    let warned = typst::compile::<PagedDocument>(&world);
    let elapsed = start.elapsed().as_secs_f64();

    let document = warned.output.unwrap_or_else(|errors| {
        for error in errors {
            eprintln!("{error:?}");
        }
        panic!("Typst compile failed");
    });

    let pages = document.pages().len();
    let (frame_items, shapes) = document.pages().iter().map(|page| count_frame(&page.frame)).fold(
        (0, 0),
        |(total_items, total_shapes), (items, shapes)| {
            (total_items + items, total_shapes + shapes)
        },
    );

    (elapsed, pages, frame_items, shapes)
}

fn summarize_document(document: &PagedDocument) -> (usize, usize, usize) {
    let pages = document.pages().len();
    let (frame_items, shapes) = document.pages().iter().map(|page| count_frame(&page.frame)).fold(
        (0, 0),
        |(total_items, total_shapes), (items, shapes)| {
            (total_items + items, total_shapes + shapes)
        },
    );

    (pages, frame_items, shapes)
}

fn resolve_span(world: &BenchWorld, span: Span) -> Option<(String, u32)> {
    let (id, line) = match span.get() {
        SpanKind::Detached => return None,
        SpanKind::Number { id, num } => {
            let source = world.source(id).ok()?;
            let range = source.range(num, None)?;
            let line = source.lines().byte_to_line(range.start)?;
            (id, line)
        }
        SpanKind::Range { id, range } => {
            let file = world.file(id).ok()?;
            let lines = file.lines().ok()?;
            let line = lines.byte_to_line(range.start)?;
            (id, line)
        }
    };
    Some((format!("{id:?}"), line as u32 + 1))
}

fn main() {
    let args = Args::parse();
    let input = if args.input.is_absolute() {
        args.input
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(args.input)
    };
    let env = BenchEnv::new(input, args.frame_mode);

    if let Some(path) = args.trace_json {
        for frame in 0..args.warmup {
            compile_frame(&env, args.constant_frame.unwrap_or(frame));
        }

        typst_timing::enable();
        typst_timing::clear();
        let traced_frame = args.constant_frame.unwrap_or(args.warmup);
        let world = env.world(traced_frame);

        let start = Instant::now();
        let warned = typst::compile::<PagedDocument>(&world);
        let elapsed = start.elapsed().as_secs_f64();
        let document = warned.output.unwrap_or_else(|errors| {
            for error in errors {
                eprintln!("{error:?}");
            }
            panic!("Typst compile failed");
        });
        let (pages, frame_items, shapes) = summarize_document(&document);

        let file = File::create(&path).expect("failed to create trace json");
        let writer = BufWriter::with_capacity(1 << 20, file);
        typst_timing::export_json(writer, |span| {
            resolve_span(&world, Span::from_raw(span))
                .unwrap_or_else(|| ("unknown".to_string(), 0))
        })
        .expect("failed to export trace json");
        println!(
            "{}",
            serde_json::json!({
                "trace_json": path,
                "traced_frame": traced_frame,
                "frame_mode": format!("{:?}", args.frame_mode),
                "elapsed_ms": elapsed * 1000.0,
                "pages": pages,
                "recursive_frame_items": frame_items,
                "recursive_shape_items": shapes,
            })
        );
        return;
    }

    for frame in 0..args.warmup {
        compile_frame(&env, args.constant_frame.unwrap_or(frame));
    }

    let mut samples = Vec::with_capacity(args.frames);
    let mut pages = 0;
    let mut frame_items = 0;
    let mut shapes = 0;
    for i in 0..args.frames {
        let frame = args.constant_frame.unwrap_or(args.warmup + i);
        let (elapsed, p, items, shape_count) = compile_frame(&env, frame);
        samples.push(elapsed);
        pages = p;
        frame_items = items;
        shapes = shape_count;
    }

    samples.sort_by(|a, b| a.total_cmp(b));
    let sum = samples.iter().sum::<f64>();
    let mean = sum / samples.len() as f64;
    let median = if samples.len() % 2 == 0 {
        (samples[samples.len() / 2 - 1] + samples[samples.len() / 2]) / 2.0
    } else {
        samples[samples.len() / 2]
    };

    println!(
        "{}",
        serde_json::json!({
            "typst": "0.15.0",
            "cetz": "0.5.2",
            "frame_mode": format!("{:?}", args.frame_mode),
            "frames": args.frames,
            "warmup": args.warmup,
            "constant_frame": args.constant_frame,
            "output": "PagedDocument only; no svg/png/pdf export",
            "pages": pages,
            "recursive_frame_items": frame_items,
            "recursive_shape_items": shapes,
            "mean_ms": mean * 1000.0,
            "median_ms": median * 1000.0,
            "min_ms": samples.first().unwrap() * 1000.0,
            "max_ms": samples.last().unwrap() * 1000.0,
            "fps_from_mean": 1.0 / mean,
            "fps_from_median": 1.0 / median,
        })
    );
}
