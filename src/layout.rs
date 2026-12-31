//! What stands where on the finished pages: one walk over a [`Document`].
//!
//! The walk reports and judges nothing. Whether a word is too wide, a signature stands alone or
//! a missing letter matters is for the caller.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use typst::introspection::{Location, PagedPosition, Tag};
use typst::layout::{Abs, Frame, FrameItem, Inherit, Point, Size, Transform};
use typst::model::Destination;
use typst::pdf::ArtifactElem;
use typst::text::{FontStyle as TypstStyle, Tag as FontTag, TextItem};
use typst::visualize::Geometry;

use crate::{Document, Engine, Error, Result};

/// A box in points (1 pt = 1/72 in) from the top left corner of its page, the bleed not included.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Rect {
    /// Left edge.
    pub x_pt: f64,
    /// Top edge.
    pub y_pt: f64,
    /// Width.
    pub width_pt: f64,
    /// Height.
    pub height_pt: f64,
}

/// The labelled elements, the runs of text and the links of a document, as the pages hold them.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Layout {
    /// The pages, in order.
    pub pages: Vec<LayoutPage>,
    /// Every labelled element, in the order in which the pages first name them. Two elements
    /// may carry the same label; each has its own entry. So a label inside a running header
    /// gives one element for every page.
    pub elements: Vec<Element>,
}

impl Layout {
    /// The elements that carry `label` (written `<label>` in the source, given without the
    /// angle brackets).
    pub fn labelled<'a>(&'a self, label: &'a str) -> impl Iterator<Item = &'a Element> {
        self.elements
            .iter()
            .filter(move |element| element.label == label)
    }
}

/// One page.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LayoutPage {
    /// Width of the page in points.
    pub width_pt: f64,
    /// Height of the page in points.
    pub height_pt: f64,
    /// Every run of text, in the order in which the page holds them.
    pub text: Vec<TextRun>,
    /// Every area that can be clicked, as Typst draws them: at least one for each line a link
    /// runs over, and more where the text of one line is set in several pieces.
    pub links: Vec<PageLink>,
}

/// One area of a link.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PageLink {
    /// The area that can be clicked.
    pub bounds: Rect,
    /// Where it leads.
    pub target: LinkTarget,
}

/// Where a link leads.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum LinkTarget {
    /// An address outside the document, as the source writes it.
    Address(String),
    /// A point in the document: what `#link(<label>)`, a reference, an outline entry or a
    /// footnote mark leads to.
    ///
    /// Read it with `..`: a later release may say more about the place.
    #[non_exhaustive]
    Point {
        /// Zero-based page.
        page: usize,
        /// Distance from the left edge in points.
        x_pt: f64,
        /// Distance from the top edge in points.
        y_pt: f64,
    },
}

/// One labelled element.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Element {
    /// Its label, without the angle brackets.
    pub label: String,
    /// The Typst name of the element that carries the label, such as `par`, `heading`,
    /// `table`, `cell`, `text` or `sequence`.
    pub kind: &'static str,
    /// Where it stands: one box for each page it touches, in page order. A footnote has a
    /// second box on its page for the note at the foot, apart from the mark in the text. Empty
    /// for an element that draws nothing and has no size of its own.
    ///
    /// The box of a `block` or `box` is its whole frame; the box of anything else is what it
    /// draws (glyphs by the ascender and descender of their font, shapes with their strokes,
    /// pictures). Content that sticks out of a container is inside the box of the element that
    /// holds it, so a table cell is as wide as what is in it, not as its column.
    pub boxes: Vec<PageBox>,
}

/// The box of an element on one page.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct PageBox {
    /// Zero-based page, as [`Engine::svg_page`] takes it.
    pub page: usize,
    /// The box on that page.
    pub bounds: Rect,
}

/// The style of a font face.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum FontStyle {
    /// Upright.
    Normal,
    /// Italic.
    Italic,
    /// Oblique.
    Oblique,
}

/// One word of a run.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Word {
    /// Which bytes of [`TextRun::text`] it is.
    pub range: Range<usize>,
    /// Its box: as high as that of the run, and as wide as the glyphs of the word.
    pub bounds: Rect,
}

/// One run of text: glyphs of one font and size on one line.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TextRun {
    /// From the ascender to the descender of the font, over the advance of the glyphs.
    pub bounds: Rect,
    /// Distance from the top edge of the page to the point the run is set from, on its
    /// baseline, in points, with the transforms around it applied: where other text has to
    /// stand to lie on this one.
    pub baseline_pt: f64,
    /// The characters of the run.
    pub text: String,
    /// The parts of `text` between its white space, in their order there, each with its place on
    /// the page. In a justified line the spaces are wider than the font has them, so the places
    /// cannot be worked out from `bounds` and the text. A word that is set in two fonts, or with
    /// a hyphen at the end of a line, is in more than one run and has a part in each.
    pub words: Vec<Word>,
    /// Family of the font that set it, which is not the family asked for when another font had
    /// to fill in.
    pub font_family: String,
    /// Weight of the face, 100 to 900.
    pub font_weight: u16,
    /// Style of the face.
    pub font_style: FontStyle,
    /// Font size in points.
    pub font_size_pt: f64,
    /// Characters of `text` the font has no glyph for, each once, in their order. They are
    /// drawn as the font's `.notdef` sign, usually an empty box. Text inside an SVG picture is
    /// not part of the pages' text and is not checked.
    pub missing: Vec<char>,
    /// The labelled elements this run belongs to, as positions in [`Layout::elements`],
    /// outermost first.
    pub inside: Vec<usize>,
}

impl Engine {
    /// Walk the finished pages of `document` and report every labelled element, every run of
    /// text and every link with where it stands. The source needs nothing but the labels.
    ///
    /// Typst carries a label to the pages for what it lays out as an element: paragraphs
    /// (`#par[..] <p>`), content in brackets (`#[..] <s>`, inside a sentence too, without
    /// keeping it on one line), headings, lists, tables and their cells, figures, pictures,
    /// blocks, boxes, footnotes and metadata. A label after a bare string (`#"word" <w>`) or
    /// after plain markup text is not carried: put the text in brackets.
    ///
    /// Headers, footers, backgrounds, the footnote separator, line numbers and whatever
    /// `pdf.artifact` marks count only for the elements inside them, not for those around
    /// them or running over the page. A page's foreground cannot be told apart from its body.
    /// A float or a part of a broken table cell counts for the elements around the place where
    /// it is written, not for those it happens to lie in.
    ///
    /// # Errors
    ///
    /// [`Error::Limit`] when the walk would take more steps than
    /// [`Limits::max_layout_items`](crate::Limits::max_layout_items).
    pub fn layout(&self, document: &Document) -> Result<Layout> {
        walk(document, self.max_layout_items())
    }
}

fn walk(document: &Document, max_items: usize) -> Result<Layout> {
    let mut walker = Walker {
        document,
        steps: 0,
        max_steps: max_items,
        elements: Vec::new(),
        index: HashMap::new(),
        open: Vec::new(),
        held: HashMap::new(),
        around: HashMap::new(),
        boxes: Vec::new(),
        on_page: HashMap::new(),
        text: Vec::new(),
        links: Vec::new(),
        artifacts: Vec::new(),
        page: 0,
    };
    // First every labelled element: a part that floats to the top of a page is met in the
    // frames before the tag that names it.
    for page in document.pages() {
        walker.register(&page.frame)?;
    }
    walker.open.clear();
    walker.artifacts.clear();
    let mut pages = Vec::new();
    for (number, page) in document.pages().iter().enumerate() {
        walker.page = number;
        walker.on_page.clear();
        walker.walk(&page.frame, Transform::identity())?;
        let size = page.frame.size();
        pages.push(LayoutPage {
            width_pt: size.x.to_pt(),
            height_pt: size.y.to_pt(),
            text: std::mem::take(&mut walker.text),
            links: std::mem::take(&mut walker.links),
        });
    }
    let mut elements = walker.elements;
    for collected in walker.boxes {
        elements[collected.element].boxes.push(PageBox {
            page: collected.page,
            bounds: rect(collected.corners),
        });
    }
    Ok(Layout { pages, elements })
}

/// An element whose start tag has been met and whose end tag has not.
#[derive(Clone, Copy, PartialEq)]
struct Open {
    element: usize,
    /// Its content here is the note at the foot, which has a box of its own.
    apart: bool,
}

/// The box of one element on one page while it grows: left, top, right, bottom.
struct Growing {
    element: usize,
    page: usize,
    corners: [f64; 4],
}

struct Walker<'a> {
    /// For the places that links inside the document lead to.
    document: &'a Document,
    steps: usize,
    max_steps: usize,
    elements: Vec<Element>,
    index: HashMap<Location, usize>,
    open: Vec<Open>,
    /// What opened inside one frame of a part that is broken over several (a table cell over two
    /// pages) and goes on in its next frame.
    held: HashMap<Location, Vec<Open>>,
    boxes: Vec<Growing>,
    /// Which of `boxes` belongs to an element on the page being walked, the notes at the foot
    /// apart. A lookup, so that a page with very many labels costs no more per item.
    on_page: HashMap<(usize, bool), usize>,
    text: Vec<TextRun>,
    links: Vec<PageLink>,
    /// For each tag that opened inside labelled elements, those elements: what a part that
    /// stands elsewhere in the frames (a float, a broken cell) belongs to.
    around: HashMap<Location, Vec<Open>>,
    /// Artifacts being walked, with what was open outside them.
    artifacts: Vec<(Location, Vec<Open>)>,
    page: usize,
}

impl Walker<'_> {
    /// Every visited item and every box it widens is one step, so that neither a huge document
    /// nor a deeply labelled one can make the walk run or grow without end.
    fn charge(&mut self, steps: usize) -> Result<()> {
        self.steps = self.steps.saturating_add(steps);
        if self.steps > self.max_steps {
            return Err(Error::Limit {
                resource: "layout walk".to_owned(),
                limit_name: "layout items",
                actual: self.steps,
                maximum: self.max_steps,
            });
        }
        Ok(())
    }

    /// The first pass: name every labelled element and note what stands around each tag.
    fn register(&mut self, frame: &Frame) -> Result<()> {
        for (_, item) in frame.items() {
            self.charge(1)?;
            match item {
                FrameItem::Group(group) => {
                    let Some(parent) = group.parent else {
                        self.register(&group.frame)?;
                        continue;
                    };
                    let outside = self.open.clone();
                    self.enter(parent.location, parent.inherit);
                    self.register(&group.frame)?;
                    self.open = outside;
                }
                FrameItem::Tag(tag) => {
                    if let Tag::Start(content, _) = tag
                        && let Some(location) = content.location()
                    {
                        if let Some(label) = content.label()
                            && !self.index.contains_key(&location)
                        {
                            self.index.insert(location, self.elements.len());
                            self.elements.push(Element {
                                label: label.resolve().as_str().to_owned(),
                                kind: content.elem().name(),
                                boxes: Vec::new(),
                            });
                        }
                        if !self.open.is_empty() {
                            self.charge(self.open.len())?;
                            self.around.insert(location, self.open.clone());
                        }
                    }
                    self.tag(tag);
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Open what the content of a part with a logical parent belongs to.
    fn enter(&mut self, parent: Location, inherit: Inherit) {
        // A note at the foot belongs to the footnote alone: the paragraph that holds the mark
        // must not stretch down to it.
        let apart = inherit == Inherit::No;
        self.open = if apart {
            Vec::new()
        } else {
            self.around.get(&parent).cloned().unwrap_or_default()
        };
        if let Some(&element) = self.index.get(&parent) {
            self.open.push(Open { element, apart });
        }
    }

    fn walk(&mut self, frame: &Frame, transform: Transform) -> Result<()> {
        for (position, item) in frame.items() {
            self.charge(1)?;
            let position = *position;
            match item {
                FrameItem::Tag(tag) => self.tag(tag),
                FrameItem::Group(group) => {
                    let inner = transform
                        .pre_concat(Transform::translate(position.x, position.y))
                        .pre_concat(group.transform);
                    // A block or a box labels its frame: its box is that frame, empty room
                    // included.
                    if let Some(label) = group.label {
                        let label = label.resolve();
                        let own = self
                            .open
                            .iter()
                            .rev()
                            .find(|open| self.elements[open.element].label == label.as_str());
                        if let Some(&own) = own {
                            let size = group.frame.size();
                            self.widen(own, corners(Point::zero(), size, inner))?;
                        }
                    }
                    let Some(parent) = group.parent else {
                        self.walk(&group.frame, inner)?;
                        continue;
                    };
                    // The content of this group belongs to an element that stands elsewhere in
                    // the frames: a cell that goes over pages, a float, a note at the foot.
                    let outside = self.open.clone();
                    self.enter(parent.location, parent.inherit);
                    let own = self.open.len();
                    self.charge(own)?;
                    let held = self.held.remove(&parent.location).unwrap_or_default();
                    self.open.extend(held);
                    self.walk(&group.frame, inner)?;
                    let left: Vec<Open> = self.open.iter().skip(own).copied().collect();
                    if !left.is_empty() {
                        self.held.insert(parent.location, left);
                    }
                    self.open = outside;
                }
                FrameItem::Text(item) => self.run(item, position, transform)?,
                // Measuring a shape walks its whole curve, and Typst may put one curve on many
                // pages: measure only when an element is open to take the box, and count the
                // segments against the limit first.
                FrameItem::Shape(shape, _) if !self.open.is_empty() => {
                    if let Geometry::Curve(curve) = &shape.geometry {
                        self.charge(curve.0.len() / 16)?;
                    }
                    let bounds = shape.bbox(true);
                    let size = Size::new(bounds.max.x - bounds.min.x, bounds.max.y - bounds.min.y);
                    self.draw(corners(position + bounds.min, size, transform))?;
                }
                FrameItem::Shape(..) => {}
                FrameItem::Image(_, size, _) => {
                    self.draw(corners(position, *size, transform))?;
                }
                // An area to click is not something drawn: it widens no element.
                FrameItem::Link(destination, size) => {
                    self.link(destination, corners(position, *size, transform))?;
                }
            }
        }
        Ok(())
    }

    fn link(&mut self, destination: &Destination, area: [f64; 4]) -> Result<()> {
        let point = |position: PagedPosition| LinkTarget::Point {
            page: position.page.get() - 1,
            x_pt: position.point.x.to_pt(),
            y_pt: position.point.y.to_pt(),
        };
        let target = match destination {
            Destination::Url(url) => {
                // Each area gets its own copy, and an address can be thousands of bytes.
                self.charge(url.as_str().len() / 256)?;
                LinkTarget::Address(url.as_str().to_owned())
            }
            Destination::Position(position) => point(*position),
            // A location the pages do not hold leads to the top of the first page, as in the PDF.
            Destination::Location(location) => point(
                self.document
                    .introspector()
                    .position(*location)
                    .unwrap_or(PagedPosition::ORIGIN),
            ),
        };
        self.links.push(PageLink {
            bounds: rect(area),
            target,
        });
        Ok(())
    }

    fn tag(&mut self, tag: &Tag) {
        match tag {
            Tag::Start(content, _) => {
                let Some(location) = content.location() else {
                    return;
                };
                // What Typst marks as an artifact is not content of what surrounds it.
                if content.to_packed::<ArtifactElem>().is_some() {
                    let outside = std::mem::take(&mut self.open);
                    self.artifacts.push((location, outside));
                }
                if let Some(&element) = self.index.get(&location) {
                    self.open.push(Open {
                        element,
                        apart: false,
                    });
                }
            }
            Tag::End(location, ..) => {
                if self.artifacts.last().is_some_and(|(l, _)| l == location) {
                    if let Some((_, outside)) = self.artifacts.pop() {
                        self.open = outside;
                    }
                } else if let Some(&element) = self.index.get(location)
                    && let Some(at) = self.open.iter().rposition(|open| open.element == element)
                {
                    self.open.remove(at);
                }
            }
        }
    }

    fn run(&mut self, item: &TextItem, position: Point, transform: Transform) -> Result<()> {
        // A run is read glyph by glyph and its text is copied into the result, and Typst may
        // repeat one long run on many pages: count its length against the limit before the work.
        self.charge((item.glyphs.len() + item.text.len()) / 32)?;
        let metrics = item.font.metrics();
        let up = metrics.ascender.at(item.size);
        // The descender is negative: below the baseline.
        let down = -metrics.descender.at(item.size);
        let corner = Point::new(position.x, position.y - up);
        let area = corners(corner, Size::new(item.width(), up + down), transform);
        self.draw(area)?;

        let words = words(item, corner, up + down, transform);
        // Short words make many boxes out of few bytes.
        self.charge(words.len() / 4)?;

        let mut missing = Vec::new();
        let mut seen = HashSet::new();
        // Glyph 0 is `.notdef`, what a shaper gives when the font has nothing for a character.
        for glyph in item.glyphs.iter().filter(|glyph| glyph.id == 0) {
            let range: Range<usize> = glyph.range();
            for c in item.text.get(range).unwrap_or_default().chars() {
                if seen.insert(c) {
                    missing.push(c);
                }
            }
        }
        let info = item.font.font().info();
        // A variable font is one face with many weights: the one used is in its variations.
        let weight = item
            .font
            .variations()
            .0
            .iter()
            .find(|(tag, _)| *tag == FontTag::from_bytes(b"wght"))
            .map_or_else(
                || info.variant.weight.to_number(),
                |(_, value)| {
                    // Axis values of `wght` run from 1 to 1000.
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let weight = value.0.round().clamp(1.0, 1000.0) as u16;
                    weight
                },
            );
        self.text.push(TextRun {
            bounds: rect(area),
            words,
            baseline_pt: position.transform(transform).y.to_pt(),
            text: item.text.to_string(),
            font_family: info.family.clone(),
            font_weight: weight,
            font_style: match info.variant.style {
                TypstStyle::Normal => FontStyle::Normal,
                TypstStyle::Italic => FontStyle::Italic,
                TypstStyle::Oblique => FontStyle::Oblique,
            },
            font_size_pt: item.size.to_pt(),
            missing,
            inside: self.open.iter().map(|open| open.element).collect(),
        });
        Ok(())
    }

    /// Something drawn belongs to every element that is open.
    fn draw(&mut self, area: [f64; 4]) -> Result<()> {
        for at in 0..self.open.len() {
            self.widen(self.open[at], area)?;
        }
        Ok(())
    }

    fn widen(&mut self, open: Open, area: [f64; 4]) -> Result<()> {
        self.charge(1)?;
        if let Some(&at) = self.on_page.get(&(open.element, open.apart)) {
            let c = &mut self.boxes[at].corners;
            *c = [
                c[0].min(area[0]),
                c[1].min(area[1]),
                c[2].max(area[2]),
                c[3].max(area[3]),
            ];
        } else {
            self.on_page
                .insert((open.element, open.apart), self.boxes.len());
            self.boxes.push(Growing {
                element: open.element,
                page: self.page,
                corners: area,
            });
        }
        Ok(())
    }
}

/// The words of a run whose box has its top left corner at `corner`, before `transform`.
///
/// A word is as wide as the glyphs that stand for its characters. They are asked for their
/// characters and not counted, for a run from right to left holds its glyphs in the order in
/// which they stand on the page, and a ligature stands for several characters.
fn words(item: &TextItem, corner: Point, height: Abs, transform: Transform) -> Vec<Word> {
    let text = item.text.as_str();
    let mut ranges = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices() {
        match start {
            None if !c.is_whitespace() => start = Some(at),
            Some(from) if c.is_whitespace() => {
                ranges.push(from..at);
                start = None;
            }
            _ => {}
        }
    }
    ranges.extend(start.map(|from| from..text.len()));
    // Left and right edge of each, from the start of the run.
    let mut edges: Vec<Option<(Abs, Abs)>> = vec![None; ranges.len()];
    let mut x = Abs::zero();
    for glyph in &item.glyphs {
        let end = x + glyph.x_advance.at(item.size);
        let first = glyph.range().start;
        let at = ranges.partition_point(|range| range.end <= first);
        if ranges.get(at).is_some_and(|range| range.start <= first) {
            let edge = edges[at].get_or_insert((x, end));
            *edge = (edge.0.min(x), edge.1.max(end));
        }
        x = end;
    }
    ranges
        .into_iter()
        .zip(edges)
        .filter_map(|(range, edge)| {
            let (left, right) = edge?;
            let origin = Point::new(corner.x + left, corner.y);
            Some(Word {
                range,
                bounds: rect(corners(origin, Size::new(right - left, height), transform)),
            })
        })
        .collect()
}

/// A box from its left, top, right and bottom.
fn rect([x0, y0, x1, y1]: [f64; 4]) -> Rect {
    Rect {
        x_pt: x0,
        y_pt: y0,
        width_pt: x1 - x0,
        height_pt: y1 - y0,
    }
}

/// Left, top, right and bottom in points of a rectangle at `origin`, after `transform`.
fn corners(origin: Point, size: Size, transform: Transform) -> [f64; 4] {
    let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (dx, dy) in [(false, false), (true, false), (false, true), (true, true)] {
        let corner = Point::new(
            origin.x + if dx { size.x } else { Abs::zero() },
            origin.y + if dy { size.y } else { Abs::zero() },
        )
        .transform(transform);
        let (x, y) = (corner.x.to_pt(), corner.y.to_pt());
        out = [out[0].min(x), out[1].min(y), out[2].max(x), out[3].max(y)];
    }
    out
}
