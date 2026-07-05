use std::collections::BTreeMap;

use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use typst_core::diag::{FileError, FileResult};
use typst_core::foundations::{Bytes, Datetime, Label};
use typst_core::layout::{Abs, Frame, FrameItem, Point, Rect, Transform};
use typst_core::syntax::{FileId, Source};
use typst_core::text::{Font, FontBook};
use typst_core::utils::LazyHash;
use typst_core::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

#[pyclass(name = "Fr", module = "typst")]
#[derive(Clone, Debug)]
struct PyFr {
    #[pyo3(get)]
    weight: f64,
}

#[pymethods]
impl PyFr {
    #[new]
    #[pyo3(signature = (weight = 1.0))]
    fn new(weight: f64) -> Self {
        Self { weight }
    }
}

#[pyclass(name = "Page", module = "typst")]
#[derive(Clone, Debug)]
struct PyPage {
    document: DocumentSpec,
}

#[pyclass(name = "Box", module = "typst")]
#[derive(Clone, Debug)]
struct PyBoxNode {
    node: NodeSpec,
}

#[pyclass(name = "Grid", module = "typst")]
#[derive(Clone, Debug)]
struct PyGridNode {
    node: NodeSpec,
}

#[pyclass(name = "LayoutBox", module = "typst")]
#[derive(Clone, Debug)]
struct PyLayoutBox {
    #[pyo3(get)]
    key: String,
    #[pyo3(get)]
    body: String,
    #[pyo3(get)]
    fill: String,
    #[pyo3(get)]
    x: f64,
    #[pyo3(get)]
    y: f64,
    #[pyo3(get)]
    width: f64,
    #[pyo3(get)]
    height: f64,
}

#[pyclass(name = "LayoutFrame", module = "typst")]
#[derive(Clone, Debug)]
struct PyLayoutFrame {
    #[pyo3(get)]
    width: f64,
    #[pyo3(get)]
    height: f64,
    boxes: Vec<PyLayoutBox>,
}

#[pymethods]
impl PyLayoutFrame {
    #[getter]
    fn boxes(&self) -> Vec<PyLayoutBox> {
        self.boxes.clone()
    }
}

#[pyfunction]
#[pyo3(signature = (weight = 1.0))]
fn fr(weight: f64) -> PyFr {
    PyFr { weight }
}

#[pyfunction]
#[pyo3(name = "box", signature = (body, *, key = None, fill = "#d8ebff".to_string(), width = None, height = None))]
fn typst_box(
    py: Python<'_>,
    body: String,
    key: Option<String>,
    fill: String,
    width: Option<Py<PyAny>>,
    height: Option<Py<PyAny>>,
) -> PyResult<PyBoxNode> {
    let key = key.unwrap_or_else(|| default_key(&body));
    Ok(PyBoxNode {
        node: NodeSpec::Box {
            key,
            body,
            fill,
            width: parse_optional_size(py, width)?,
            height: parse_optional_size(py, height)?,
        },
    })
}

#[pyfunction]
#[pyo3(signature = (columns, rows, children, *, column_gutter = 0.0, row_gutter = 0.0, width = None, height = None))]
fn grid(
    py: Python<'_>,
    columns: Vec<Py<PyAny>>,
    rows: Vec<Py<PyAny>>,
    children: Vec<Py<PyAny>>,
    column_gutter: f64,
    row_gutter: f64,
    width: Option<Py<PyAny>>,
    height: Option<Py<PyAny>>,
) -> PyResult<PyGridNode> {
    let children = children
        .iter()
        .map(|child| extract_node_spec(py, child))
        .collect::<PyResult<_>>()?;

    Ok(PyGridNode {
        node: NodeSpec::Grid {
            columns: parse_track_list(py, columns)?,
            rows: parse_track_list(py, rows)?,
            children,
            column_gutter,
            row_gutter,
            width: parse_optional_size(py, width)?,
            height: parse_optional_size(py, height)?,
        },
    })
}

#[pyfunction]
#[pyo3(signature = (body, *, width, height, margin = 0.0))]
fn page(
    py: Python<'_>,
    body: Py<PyAny>,
    width: f64,
    height: f64,
    margin: f64,
) -> PyResult<PyPage> {
    Ok(PyPage {
        document: DocumentSpec {
            body: extract_node_spec(py, &body)?,
            width,
            height,
            margin,
        },
    })
}

#[pyfunction]
#[pyo3(signature = (document))]
fn layout(py: Python<'_>, document: Py<PyAny>) -> PyResult<PyLayoutFrame> {
    let document = document
        .bind(py)
        .extract::<PyRef<'_, PyPage>>()
        .map_err(|_| PyTypeError::new_err("layout expects a typst.Page"))?;
    layout_impl(&document.document)
}

#[pymodule]
fn typst(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyFr>()?;
    module.add_class::<PyPage>()?;
    module.add_class::<PyBoxNode>()?;
    module.add_class::<PyGridNode>()?;
    module.add_class::<PyLayoutBox>()?;
    module.add_class::<PyLayoutFrame>()?;
    module.add_function(wrap_pyfunction!(fr, module)?)?;
    module.add_function(wrap_pyfunction!(typst_box, module)?)?;
    module.add_function(wrap_pyfunction!(grid, module)?)?;
    module.add_function(wrap_pyfunction!(page, module)?)?;
    module.add_function(wrap_pyfunction!(layout, module)?)?;
    Ok(())
}

#[derive(Clone, Debug)]
struct DocumentSpec {
    body: NodeSpec,
    width: f64,
    height: f64,
    margin: f64,
}

#[derive(Clone, Debug)]
enum NodeSpec {
    Box {
        key: String,
        body: String,
        fill: String,
        width: Option<SizeSpec>,
        height: Option<SizeSpec>,
    },
    Grid {
        columns: Vec<SizeSpec>,
        rows: Vec<SizeSpec>,
        children: Vec<NodeSpec>,
        column_gutter: f64,
        row_gutter: f64,
        width: Option<SizeSpec>,
        height: Option<SizeSpec>,
    },
}

#[derive(Copy, Clone, Debug)]
enum SizeSpec {
    Auto,
    Fixed { value: f64 },
    Fr { weight: f64 },
}

#[derive(Clone, Debug)]
struct BoxMeta {
    body: String,
    fill: String,
}

#[derive(Clone, Debug)]
struct BoxRect {
    key: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Default)]
struct Bounds {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
    initialized: bool,
}

impl Bounds {
    fn include_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        let max_x = x + width;
        let max_y = y + height;

        if !self.initialized {
            self.min_x = x;
            self.min_y = y;
            self.max_x = max_x;
            self.max_y = max_y;
            self.initialized = true;
        } else {
            self.min_x = self.min_x.min(x);
            self.min_y = self.min_y.min(y);
            self.max_x = self.max_x.max(max_x);
            self.max_y = self.max_y.max(max_y);
        }
    }

    fn to_box(&self, key: String) -> Option<BoxRect> {
        self.initialized.then(|| BoxRect {
            key,
            x: self.min_x,
            y: self.min_y,
            width: self.max_x - self.min_x,
            height: self.max_y - self.min_y,
        })
    }
}

struct DemoWorld {
    main: Source,
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

impl DemoWorld {
    fn new(source: String) -> Self {
        let fonts: Vec<_> = typst_assets::fonts()
            .chain(typst_dev_assets::fonts())
            .flat_map(|data| Font::iter(Bytes::new(data)))
            .collect();

        Self {
            main: Source::detached(source),
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
        }
    }
}

impl World for DemoWorld {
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
            Err(FileError::NotFound("only the generated main source is available".into()))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main.id() {
            Ok(Bytes::from_string(self.main.clone()))
        } else {
            Err(FileError::NotFound("no external files in this demo".into()))
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _: Option<typst_core::foundations::Duration>) -> Option<Datetime> {
        Some(Datetime::from_ymd(1970, 1, 1).unwrap())
    }
}

fn parse_optional_size(
    py: Python<'_>,
    value: Option<Py<PyAny>>,
) -> PyResult<Option<SizeSpec>> {
    let Some(value) = value else {
        return Ok(None);
    };

    let value = value.bind(py);
    if value.is_none() {
        return Ok(None);
    }

    parse_size(value).map(Some)
}

fn parse_track_list(py: Python<'_>, values: Vec<Py<PyAny>>) -> PyResult<Vec<SizeSpec>> {
    values
        .into_iter()
        .map(|value| {
            let value = value.bind(py);
            if value.is_none() { Ok(SizeSpec::Auto) } else { parse_size(value) }
        })
        .collect()
}

fn parse_size(value: &Bound<'_, PyAny>) -> PyResult<SizeSpec> {
    if let Ok(fr) = value.extract::<PyRef<'_, PyFr>>() {
        return Ok(SizeSpec::Fr { weight: fr.weight });
    }
    if let Ok(number) = value.extract::<f64>() {
        return Ok(SizeSpec::Fixed { value: number });
    }

    Err(PyTypeError::new_err("size must be None, a number, or typst.Fr"))
}

fn extract_node_spec(py: Python<'_>, value: &Py<PyAny>) -> PyResult<NodeSpec> {
    let value = value.bind(py);

    if let Ok(node) = value.extract::<PyRef<'_, PyBoxNode>>() {
        return Ok(node.node.clone());
    }
    if let Ok(node) = value.extract::<PyRef<'_, PyGridNode>>() {
        return Ok(node.node.clone());
    }

    Err(PyTypeError::new_err("node must be typst.Box or typst.Grid"))
}

fn layout_impl(document: &DocumentSpec) -> PyResult<PyLayoutFrame> {
    let source = typst_source(document);
    let world = DemoWorld::new(source);
    let warned = typst_core::compile::<PagedDocument>(&world);

    let document_result = warned.output.map_err(|errors| {
        let message = errors
            .iter()
            .map(|error| error.message.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        PyRuntimeError::new_err(message)
    })?;

    let page = document_result
        .pages()
        .first()
        .ok_or_else(|| PyRuntimeError::new_err("Typst returned no pages"))?;

    let mut rects = collect_labelled_boxes(&page.frame)
        .into_iter()
        .map(|rect| (rect.key.clone(), rect))
        .collect::<BTreeMap<_, _>>();

    let mut keys = Vec::new();
    collect_keys(&document.body, &mut keys);

    let mut metas = BTreeMap::new();
    collect_meta(&document.body, &mut metas);

    let boxes = keys
        .into_iter()
        .filter_map(|key| {
            let rect = rects.remove(&key)?;
            let meta = metas.get(&key);
            Some(PyLayoutBox {
                body: meta.map(|meta| meta.body.clone()).unwrap_or_else(|| key.clone()),
                fill: meta
                    .map(|meta| meta.fill.clone())
                    .unwrap_or_else(|| "#d8ebff".to_string()),
                key,
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            })
        })
        .collect();

    Ok(PyLayoutFrame {
        width: abs_to_px(page.frame.width()),
        height: abs_to_px(page.frame.height()),
        boxes,
    })
}

fn collect_keys(node: &NodeSpec, keys: &mut Vec<String>) {
    match node {
        NodeSpec::Box { key, .. } => keys.push(key.clone()),
        NodeSpec::Grid { children, .. } => {
            for child in children {
                collect_keys(child, keys);
            }
        }
    }
}

fn collect_meta(node: &NodeSpec, metas: &mut BTreeMap<String, BoxMeta>) {
    match node {
        NodeSpec::Box { key, body, fill, .. } => {
            metas.insert(key.clone(), BoxMeta { body: body.clone(), fill: fill.clone() });
        }
        NodeSpec::Grid { children, .. } => {
            for child in children {
                collect_meta(child, metas);
            }
        }
    }
}

fn typst_source(document: &DocumentSpec) -> String {
    let body = node_to_typst(&document.body);
    let width = document.width;
    let height = document.height;
    let margin = document.margin;
    format!(
        r##"
#set page(width: {width}pt, height: {height}pt, margin: {margin}pt)
#set text(size: 30pt, fill: rgb("111827"))

#{body}
"##
    )
}

fn node_to_typst(node: &NodeSpec) -> String {
    match node {
        NodeSpec::Box { key, body, fill, width, height } => format!(
            r##"[#box(
  width: {},
  height: {},
  fill: rgb("{}"),
  stroke: 3pt + rgb("27313a"),
  radius: 8pt,
  inset: 0pt,
)[#align(center + horizon)[{}]] <{}>]"##,
            element_size_to_typst(*width),
            element_size_to_typst(*height),
            typst_color(fill),
            typst_string(body),
            key
        ),
        NodeSpec::Grid {
            columns,
            rows,
            children,
            column_gutter,
            row_gutter,
            width,
            height,
        } => {
            let child_bodies =
                children.iter().map(node_to_typst).collect::<Vec<_>>().join(",\n  ");
            let columns = track_list_to_typst(columns);
            let rows = track_list_to_typst(rows);
            let grid = format!(
                "grid(columns: ({columns}), rows: ({rows}), column-gutter: {column_gutter}pt, row-gutter: {row_gutter}pt,\n  {child_bodies},\n)"
            );

            if width.is_some() || height.is_some() {
                format!(
                    "#box(width: {}, height: {})[{grid}]",
                    element_size_to_typst(*width),
                    element_size_to_typst(*height)
                )
            } else {
                grid
            }
        }
    }
}

fn track_list_to_typst(tracks: &[SizeSpec]) -> String {
    tracks
        .iter()
        .map(|track| match track {
            SizeSpec::Auto => "auto".to_string(),
            SizeSpec::Fixed { value } => format!("{value}pt"),
            SizeSpec::Fr { weight } => format!("{weight}fr"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn element_size_to_typst(size: Option<SizeSpec>) -> String {
    match size {
        Some(SizeSpec::Auto) => "auto".into(),
        Some(SizeSpec::Fixed { value }) => format!("{value}pt"),
        Some(SizeSpec::Fr { weight }) => format!("{weight}fr"),
        None => "100%".into(),
    }
}

fn typst_color(fill: &str) -> String {
    fill.trim_start_matches('#').to_string()
}

fn typst_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn default_key(body: &str) -> String {
    let mut key = String::new();
    let mut last_was_dash = false;

    for ch in body.chars() {
        if ch.is_ascii_alphanumeric() {
            key.push(ch.to_ascii_lowercase());
            last_was_dash = false;
        } else if !last_was_dash && !key.is_empty() {
            key.push('-');
            last_was_dash = true;
        }
    }

    while key.ends_with('-') {
        key.pop();
    }

    if key.is_empty() { "box".into() } else { key }
}

fn collect_labelled_boxes(frame: &Frame) -> Vec<BoxRect> {
    let mut bounds = BTreeMap::<String, Bounds>::new();
    walk_frame(frame, Point::zero(), Transform::identity(), &mut bounds);

    bounds
        .into_iter()
        .filter_map(|(key, bounds)| bounds.to_box(key))
        .collect()
}

fn walk_frame(
    frame: &Frame,
    origin: Point,
    transform: Transform,
    bounds: &mut BTreeMap<String, Bounds>,
) {
    for (pos, item) in frame.items() {
        let item_origin = apply_transform(origin + *pos, transform);

        if let FrameItem::Group(group) = item {
            if let Some(label) = group.label {
                include_key_rect(
                    &label_to_key(&label),
                    item_origin,
                    transform,
                    Rect::from_pos_size(Point::zero(), group.frame.size()),
                    bounds,
                );
            }

            let nested_transform = compose_transform(transform, group.transform);
            walk_frame(&group.frame, item_origin, nested_transform, bounds);
        }
    }
}

fn include_key_rect(
    key: &str,
    origin: Point,
    transform: Transform,
    rect: Rect,
    bounds: &mut BTreeMap<String, Bounds>,
) {
    let corners = [
        rect.min,
        Point::new(rect.max.x, rect.min.y),
        rect.max,
        Point::new(rect.min.x, rect.max.y),
    ];

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for corner in corners {
        let point = apply_transform(origin + corner, transform);
        let x = abs_to_px(point.x);
        let y = abs_to_px(point.y);
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }

    bounds.entry(key.to_string()).or_default().include_rect(
        min_x,
        min_y,
        max_x - min_x,
        max_y - min_y,
    );
}

fn apply_transform(point: Point, transform: Transform) -> Point {
    point.transform(transform)
}

fn compose_transform(outer: Transform, inner: Transform) -> Transform {
    Transform {
        sx: outer.sx * inner.sx + outer.kx * inner.ky,
        kx: outer.sx * inner.kx + outer.kx * inner.sy,
        ky: outer.ky * inner.sx + outer.sy * inner.ky,
        sy: outer.ky * inner.kx + outer.sy * inner.sy,
        tx: outer.sx.of(inner.tx) + outer.kx.of(inner.ty) + outer.tx,
        ty: outer.ky.of(inner.tx) + outer.sy.of(inner.ty) + outer.ty,
    }
}

fn label_to_key(label: &Label) -> String {
    label.resolve().as_str().to_string()
}

fn abs_to_px(value: Abs) -> f64 {
    value.to_pt()
}
