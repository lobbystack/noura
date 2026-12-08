//! The links on a PDF's pages, its outline, and the places they lead to.
//! A PDF is
//! untrusted, so its links are read with caps on how much of it they
//! visit, and only two kinds lead anywhere: a place in the PDF, and an
//! `http` or `https` address, which opens only when you click. Links that
//! launch files or programs, run scripts or open other PDFs are ignored.
//!
//! Each link lies in the same page space as the page's text: points from
//! the top-left corner of the page as it draws, with its rotation and its
//! crop box applied.

use std::collections::{HashMap, HashSet};

use hayro::{
    hayro_interpret::{
        TransformExt,
        hayro_syntax::{
            Pdf,
            object::{Array, Dict, MaybeRef, Name, Object, ObjectIdentifier, String as PdfString},
            page::{Page, Rotation},
            xref::XRef,
        },
    },
    kurbo::{Affine, Point},
};

use crate::settings::is_web_link;

/// The most annotations Noura looks at on one page.
const MAX_ANNOTATIONS: usize = 4096;

/// The most links Noura keeps for one page.
const MAX_LINKS: usize = 1024;

/// The most areas one link covers.
const MAX_QUADS: usize = 64;

/// How deep a tree of named destinations goes at most, and how many of its
/// nodes and names Noura reads at most.
const MAX_TREE_DEPTH: usize = 32;
const MAX_TREE_NODES: usize = 8192;
const MAX_NAMES: usize = 65_536;

/// The most entries Noura reads from an outline, how deep it nests them,
/// and the most characters of a title it keeps.
const MAX_OUTLINE_ITEMS: usize = 10_000;
const MAX_OUTLINE_DEPTH: usize = 32;
const MAX_TITLE_CHARS: usize = 300;

/// How far a link's area may stray outside its rectangle, in points,
/// before Noura takes the rectangle instead.
const QUAD_SLACK: f64 = 1.0;

/// Where a link in a PDF leads.
#[derive(Debug, Clone, PartialEq)]
pub enum PdfLinkTarget {
    /// A place in the PDF.
    Page(PdfDestination),
    /// A web page, at an `http` or `https` address.
    Web(String),
    /// A page counted from the one that shows.
    Step(PdfPageStep),
}

/// A place in a PDF: a page, from 1, and how far down it the place is, in
/// the page's own points from its top as it draws. `None` is the top of
/// the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfDestination {
    pub page: usize,
    pub down: Option<f32>,
}

/// A page counted from the one that shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfPageStep {
    First,
    Previous,
    Next,
    Last,
}

/// A link on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfLink {
    /// The rectangle around the link: left, top, width and height in the
    /// page's own points from its top-left corner, as it draws.
    pub rect: [f32; 4],
    /// The areas the link covers inside its rectangle, each the corners
    /// of a quadrilateral. Empty when the link covers its rectangle.
    quads: Vec<[[f32; 2]; 4]>,
    pub target: PdfLinkTarget,
}

impl PdfLink {
    /// Whether the point `at`, in the page's own points from its top-left
    /// corner, lies on the link, edges included.
    pub fn contains(&self, at: [f32; 2]) -> bool {
        let [left, top, width, height] = self.rect;
        let inside =
            (left..=left + width).contains(&at[0]) && (top..=top + height).contains(&at[1]);
        inside && (self.quads.is_empty() || self.quads.iter().any(|quad| quad_contains(quad, at)))
    }
}

/// Whether `at` lies in the quadrilateral with the corners `quad`, in any
/// order: in the smallest convex shape around them, which the four
/// triangles three of the corners make cover. PDF writers list a link's
/// corners in more than one order.
fn quad_contains(quad: &[[f32; 2]; 4], at: [f32; 2]) -> bool {
    const TRIANGLES: [[usize; 3]; 4] = [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]];
    TRIANGLES
        .iter()
        .any(|[a, b, c]| triangle_contains(quad[*a], quad[*b], quad[*c], at))
}

fn triangle_contains(a: [f32; 2], b: [f32; 2], c: [f32; 2], at: [f32; 2]) -> bool {
    let cross = |from: [f32; 2], to: [f32; 2], point: [f32; 2]| {
        f64::from(to[0] - from[0]) * f64::from(point[1] - from[1])
            - f64::from(to[1] - from[1]) * f64::from(point[0] - from[0])
    };
    // A triangle with no area holds no point.
    if cross(a, b, c).abs() < 1e-6 {
        return false;
    }
    let sides = [cross(a, b, at), cross(b, c, at), cross(c, a, at)];
    sides.iter().all(|side| *side >= -1e-6) || sides.iter().all(|side| *side <= 1e-6)
}

/// An entry of a PDF's outline, its table of contents.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfOutlineItem {
    pub title: String,
    /// How many entries it sits under: 0 for the outline's first level.
    pub depth: usize,
    /// Where it leads, when Noura follows it.
    pub target: Option<PdfLinkTarget>,
    /// The PDF shows the entries under it at first.
    pub(crate) open: bool,
}

/// Reads the links of a PDF's pages and the places they name.
pub(crate) struct Destinations<'a> {
    pdf: &'a Pdf,
    /// Each page's number, from 1, by the object that holds the page.
    pages: HashMap<ObjectIdentifier, usize>,
    catalog: Option<Dict<'a>>,
    /// The destinations the catalog's tree of names holds, read when a
    /// link first names one.
    names: Option<HashMap<Vec<u8>, Object<'a>>>,
}

impl<'a> Destinations<'a> {
    pub(crate) fn new(pdf: &'a Pdf) -> Self {
        let pages = pdf
            .pages()
            .iter()
            .enumerate()
            .filter_map(|(index, page)| Some((page.raw().obj_id()?, index + 1)))
            .collect();
        let catalog = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id());
        Self {
            pdf,
            pages,
            catalog,
            names: None,
        }
    }

    /// The links on the page `number`, from 1, in the order the page lists
    /// them. A link the page lists later lies over one it lists earlier.
    pub(crate) fn page_links(&mut self, number: usize) -> Vec<PdfLink> {
        let Some(page) = number
            .checked_sub(1)
            .and_then(|index| self.pdf.pages().get(index))
        else {
            return Vec::new();
        };
        let Some(annotations) = page.raw().get::<Array<'_>>(b"Annots") else {
            return Vec::new();
        };
        let transform = page.initial_transform(true).to_kurbo();
        let (width, height) = page.render_dimensions();
        let mut links = Vec::new();
        for annotation in annotations.iter::<Dict<'_>>().take(MAX_ANNOTATIONS) {
            if links.len() == MAX_LINKS {
                break;
            }
            if annotation.get::<Name<'_>>(b"Subtype").as_deref() != Some(b"Link".as_slice()) {
                continue;
            }
            // A hidden annotation does nothing.
            if annotation.get::<u32>(b"F").unwrap_or(0) & 2 != 0 {
                continue;
            }
            let Some(rect) = user_rect(&annotation) else {
                continue;
            };
            let Some(target) = self.link_target(&annotation) else {
                continue;
            };
            let Some(bounds) = page_rect(transform, rect, [width, height]) else {
                continue;
            };
            links.push(PdfLink {
                rect: bounds,
                quads: quads(&annotation, rect, transform),
                target,
            });
        }
        links
    }

    /// Where the link `annotation` leads: its destination, or what its
    /// action does, when Noura follows it.
    fn link_target(&mut self, annotation: &Dict<'a>) -> Option<PdfLinkTarget> {
        if let Some(action) = annotation.get::<Dict<'_>>(b"A") {
            return self.action_target(&action);
        }
        let destination = annotation.get::<Object<'_>>(b"Dest")?;
        self.destination(destination).map(PdfLinkTarget::Page)
    }

    /// What the action `action` does, when Noura follows it.
    pub(crate) fn action_target(&mut self, action: &Dict<'a>) -> Option<PdfLinkTarget> {
        let kind = action.get::<Name<'_>>(b"S");
        match kind.as_deref() {
            Some(b"GoTo") => {
                let destination = action.get::<Object<'_>>(b"D")?;
                self.destination(destination).map(PdfLinkTarget::Page)
            }
            Some(b"URI") => {
                let address = action.get::<PdfString<'_>>(b"URI")?;
                let address = std::str::from_utf8(address.as_bytes()).ok()?.trim();
                if is_web_link(address) {
                    Some(PdfLinkTarget::Web(address.to_owned()))
                } else {
                    tracing::debug!("a PDF link to an address that isn't a web page was ignored");
                    None
                }
            }
            Some(b"Named") => {
                let step = match action.get::<Name<'_>>(b"N").as_deref() {
                    Some(b"FirstPage") => PdfPageStep::First,
                    Some(b"PrevPage") => PdfPageStep::Previous,
                    Some(b"NextPage") => PdfPageStep::Next,
                    Some(b"LastPage") => PdfPageStep::Last,
                    _ => {
                        tracing::debug!(
                            "a PDF link with a named action Noura doesn't take was ignored"
                        );
                        return None;
                    }
                };
                Some(PdfLinkTarget::Step(step))
            }
            _ => {
                tracing::debug!("a PDF link with an action Noura doesn't take was ignored");
                None
            }
        }
    }

    /// The place `destination` names: an array that names a page and a
    /// position on it, a dictionary that holds one, or a name the catalog
    /// lists one under.
    pub(crate) fn destination(&mut self, destination: Object<'a>) -> Option<PdfDestination> {
        let explicit = match destination {
            Object::Array(array) => array,
            Object::Dict(dict) => dict.get::<Array<'_>>(b"D")?,
            Object::Name(name) => self.named(&name)?,
            Object::String(name) => self.named(name.as_bytes())?,
            _ => return None,
        };
        self.explicit(&explicit)
    }

    /// The PDF's outline, entry by entry in reading order, each under the
    /// one before it at a lower depth. A hostile PDF can make the outline
    /// loop, nest deep or run long: Noura reads each entry once, at most
    /// [`MAX_OUTLINE_DEPTH`] deep and [`MAX_OUTLINE_ITEMS`] in all.
    pub(crate) fn outline(&mut self) -> Vec<PdfOutlineItem> {
        let xref = self.pdf.xref();
        let Some(first) = self
            .catalog
            .clone()
            .and_then(|catalog| catalog.get::<Dict<'_>>(b"Outlines"))
            .and_then(|root| root.get_ref(b"First"))
        else {
            return Vec::new();
        };
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        // The entries still to read, the next on top.
        let mut stack = vec![(ObjectIdentifier::from(first), 0)];
        while let Some((id, depth)) = stack.pop() {
            if items.len() == MAX_OUTLINE_ITEMS {
                break;
            }
            if !seen.insert(id) {
                continue;
            }
            let Some(entry) = xref.get::<Dict<'_>>(id) else {
                continue;
            };
            // The entry's next sibling comes after the entries under it.
            if let Some(next) = entry.get_ref(b"Next") {
                stack.push((next.into(), depth));
            }
            if depth + 1 < MAX_OUTLINE_DEPTH
                && let Some(child) = entry.get_ref(b"First")
            {
                stack.push((child.into(), depth + 1));
            }
            let title = entry
                .get::<PdfString<'_>>(b"Title")
                .map(|title| text_string(title.as_bytes()))
                .unwrap_or_default();
            let target = match entry.get::<Dict<'_>>(b"A") {
                Some(action) => self.action_target(&action),
                None => entry
                    .get::<Object<'_>>(b"Dest")
                    .and_then(|destination| self.destination(destination))
                    .map(PdfLinkTarget::Page),
            };
            items.push(PdfOutlineItem {
                title,
                depth,
                target,
                open: entry.get::<i64>(b"Count").is_some_and(|count| count > 0),
            });
        }
        items
    }

    /// The array of the destination the catalog lists under `name`, in its
    /// dictionary of destinations or its tree of names.
    fn named(&mut self, name: &[u8]) -> Option<Array<'a>> {
        let catalog = self.catalog.clone()?;
        let found = catalog
            .get::<Dict<'_>>(b"Dests")
            .and_then(|dests| dests.get::<Object<'_>>(name))
            .or_else(|| self.names().get(name).cloned())?;
        match found {
            Object::Array(array) => Some(array),
            Object::Dict(dict) => dict.get::<Array<'_>>(b"D"),
            _ => None,
        }
    }

    /// The destinations the catalog's tree of names holds, read once.
    fn names(&mut self) -> &HashMap<Vec<u8>, Object<'a>> {
        let catalog = self.catalog.clone();
        let xref = self.pdf.xref();
        self.names.get_or_insert_with(|| {
            let mut names = HashMap::new();
            if let Some(root) = catalog
                .and_then(|catalog| catalog.get::<Dict<'_>>(b"Names"))
                .and_then(|names| names.get::<Dict<'_>>(b"Dests"))
            {
                let mut walk = TreeWalk {
                    xref,
                    nodes: 0,
                    seen: HashSet::new(),
                };
                walk.read(&root, 0, &mut names);
            }
            names
        })
    }

    /// The place the explicit destination `array` names: its page, and for
    /// `XYZ`, `FitH` and `FitBH`, how far down it.
    fn explicit(&self, array: &Array<'a>) -> Option<PdfDestination> {
        let index = match array.raw_iter().next()? {
            MaybeRef::Ref(reference) => *self.pages.get(&ObjectIdentifier::from(reference))?,
            // Some writers give the page's index, from 0, as in a link
            // to another PDF.
            MaybeRef::NotRef(Object::Number(number)) => {
                usize::try_from(number.as_i64()).ok()?.checked_add(1)?
            }
            MaybeRef::NotRef(_) => return None,
        };
        let page = self.pdf.pages().get(index.checked_sub(1)?)?;
        // The page stays a reference, and the rest resolve through the
        // document's table: resolved through the array, a destination on
        // the page that holds the link lost its position.
        let xref = self.pdf.xref();
        let items: Vec<Object<'_>> = array
            .raw_iter()
            .skip(1)
            .take(5)
            .map_while(|item| match item {
                MaybeRef::Ref(reference) => xref.get::<Object<'_>>(reference.into()),
                MaybeRef::NotRef(object) => Some(object),
            })
            .collect();
        let number = |at: usize| match items.get(at) {
            Some(Object::Number(number)) => Some(number.as_f32()).filter(|value| value.is_finite()),
            _ => None,
        };
        let down = match items.first() {
            Some(Object::Name(kind)) => match kind.as_ref() {
                b"XYZ" => down_page(page, number(1), number(2)),
                b"FitH" | b"FitBH" => down_page(page, None, number(1)),
                _ => None,
            },
            _ => None,
        };
        Some(PdfDestination { page: index, down })
    }
}

/// A walk through a tree of names, which a hostile PDF can make deep,
/// wide or circular.
struct TreeWalk<'a> {
    xref: &'a XRef,
    nodes: usize,
    seen: HashSet<ObjectIdentifier>,
}

impl<'a> TreeWalk<'a> {
    fn read(&mut self, node: &Dict<'a>, depth: usize, names: &mut HashMap<Vec<u8>, Object<'a>>) {
        if depth > MAX_TREE_DEPTH || self.nodes >= MAX_TREE_NODES {
            return;
        }
        self.nodes += 1;
        if let Some(pairs) = node.get::<Array<'_>>(b"Names") {
            let mut items = pairs.flex_iter();
            while names.len() < MAX_NAMES {
                let Some(name) = items.next::<PdfString<'_>>() else {
                    break;
                };
                let Some(value) = items.next::<Object<'_>>() else {
                    break;
                };
                // The first of two entries with one name counts.
                names.entry(name.as_bytes().to_vec()).or_insert(value);
            }
        }
        let Some(kids) = node.get::<Array<'_>>(b"Kids") else {
            return;
        };
        for kid in kids.raw_iter() {
            if names.len() >= MAX_NAMES || self.nodes >= MAX_TREE_NODES {
                return;
            }
            let kid = match kid {
                MaybeRef::Ref(reference) => {
                    let id = ObjectIdentifier::from(reference);
                    // A node met before makes a loop.
                    if !self.seen.insert(id) {
                        continue;
                    }
                    self.xref.get::<Dict<'_>>(id)
                }
                MaybeRef::NotRef(Object::Dict(dict)) => Some(dict),
                MaybeRef::NotRef(_) => None,
            };
            if let Some(kid) = kid {
                self.read(&kid, depth + 1, names);
            }
        }
    }
}

/// The text a PDF text string holds: UTF-16 or UTF-8 after a byte order
/// mark, or else PDFDocEncoding. Control characters and runs of spaces
/// read as one space, and the text keeps its first [`MAX_TITLE_CHARS`]
/// characters.
pub(crate) fn text_string(bytes: &[u8]) -> String {
    let decoded: String = if let Some(utf16) = bytes.strip_prefix(&[0xfe, 0xff]) {
        char::decode_utf16(
            utf16
                .chunks(2)
                .map(|pair| u16::from_be_bytes([pair[0], pair.get(1).copied().unwrap_or(0)])),
        )
        .map(|ch| ch.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
    } else if let Some(utf16) = bytes.strip_prefix(&[0xff, 0xfe]) {
        char::decode_utf16(
            utf16
                .chunks(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair.get(1).copied().unwrap_or(0)])),
        )
        .map(|ch| ch.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
    } else if let Some(utf8) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        String::from_utf8_lossy(utf8).into_owned()
    } else {
        bytes.iter().map(|byte| pdf_doc_char(*byte)).collect()
    };
    let mut text = String::new();
    for ch in decoded.chars() {
        if text.chars().count() == MAX_TITLE_CHARS {
            break;
        }
        if ch.is_whitespace() || ch.is_control() {
            if !text.is_empty() && !text.ends_with(' ') {
                text.push(' ');
            }
        } else {
            text.push(ch);
        }
    }
    text.trim_end().to_owned()
}

/// The character `byte` stands for in PDFDocEncoding: Latin-1, but for
/// the accents at 0x18 to 0x1f and the typographic marks at 0x80 to 0xa0.
fn pdf_doc_char(byte: u8) -> char {
    const ACCENTS: [char; 8] = ['˘', 'ˇ', 'ˆ', '˙', '˝', '˛', '˚', '˜'];
    const MARKS: [char; 33] = [
        '•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚',
        '™', 'ﬁ', 'ﬂ', 'Ł', 'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž', '\u{fffd}', '€',
    ];
    match byte {
        0x18..=0x1f => ACCENTS[usize::from(byte - 0x18)],
        0x80..=0xa0 => MARKS[usize::from(byte - 0x80)],
        0xad => '\u{fffd}',
        _ => char::from(byte),
    }
}

/// How far down the page `page`, as it draws, the point `left`, `top` of
/// its user space lies: `None` when the destination leaves the side that
/// runs down the page as it draws unset.
fn down_page(page: &Page<'_>, left: Option<f32>, top: Option<f32>) -> Option<f32> {
    let turned = matches!(
        page.rotation(),
        Rotation::Horizontal | Rotation::FlippedHorizontal
    );
    if turned { left } else { top }?;
    let crop = page.intersected_crop_box();
    let point = page.initial_transform(true).to_kurbo()
        * Point::new(
            left.map_or(crop.x0, f64::from),
            top.map_or(crop.y1, f64::from),
        );
    let (_, height) = page.render_dimensions();
    let down = point.y as f32;
    down.is_finite().then(|| down.clamp(0.0, height))
}

/// The link's rectangle in user space, `x0 y0 x1 y1` with the smaller
/// first.
fn user_rect(annotation: &Dict<'_>) -> Option<[f64; 4]> {
    let values: Vec<f64> = annotation
        .get::<Array<'_>>(b"Rect")?
        .iter::<f64>()
        .take(4)
        .collect();
    let [a, b, c, d] = <[f64; 4]>::try_from(values).ok()?;
    [a, b, c, d]
        .iter()
        .all(|value| value.is_finite())
        .then(|| [a.min(c), b.min(d), a.max(c), b.max(d)])
}

/// The rectangle around `rect` of user space on the page as it draws,
/// within the page `size` points large: left, top, width and height.
/// `None` when none of it shows.
fn page_rect(transform: Affine, [x0, y0, x1, y1]: [f64; 4], size: [f32; 2]) -> Option<[f32; 4]> {
    let corners =
        [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| transform * Point::new(x, y));
    let left = corners
        .iter()
        .map(|point| point.x)
        .fold(f64::INFINITY, f64::min)
        .max(0.0);
    let top = corners
        .iter()
        .map(|point| point.y)
        .fold(f64::INFINITY, f64::min)
        .max(0.0);
    let right = corners
        .iter()
        .map(|point| point.x)
        .fold(f64::NEG_INFINITY, f64::max)
        .min(f64::from(size[0]));
    let bottom = corners
        .iter()
        .map(|point| point.y)
        .fold(f64::NEG_INFINITY, f64::max)
        .min(f64::from(size[1]));
    let shows = right > left
        && bottom > top
        && [left, top, right, bottom]
            .iter()
            .all(|side| side.is_finite());
    shows.then_some([
        left as f32,
        top as f32,
        (right - left) as f32,
        (bottom - top) as f32,
    ])
}

/// The areas the link `annotation` covers, from its `QuadPoints`, on the
/// page as `transform` draws it. Empty when it has none, or when they
/// stray outside the link's rectangle `rect`, which then counts whole.
fn quads(annotation: &Dict<'_>, rect: [f64; 4], transform: Affine) -> Vec<[[f32; 2]; 4]> {
    let Some(points) = annotation.get::<Array<'_>>(b"QuadPoints") else {
        return Vec::new();
    };
    // A link with more areas than Noura reads, or a broken list of them,
    // covers its whole rectangle.
    let values: Vec<f64> = points.iter::<f64>().take(8 * MAX_QUADS + 1).collect();
    if values.is_empty() || !values.len().is_multiple_of(8) {
        return Vec::new();
    }
    let [x0, y0, x1, y1] = rect;
    let within = values.as_chunks::<2>().0.iter().all(|point| {
        point[0].is_finite()
            && point[1].is_finite()
            && (x0 - QUAD_SLACK..=x1 + QUAD_SLACK).contains(&point[0])
            && (y0 - QUAD_SLACK..=y1 + QUAD_SLACK).contains(&point[1])
    });
    if !within {
        return Vec::new();
    }
    values
        .as_chunks::<8>()
        .0
        .iter()
        .map(|quad| {
            std::array::from_fn(|corner| {
                let point = transform * Point::new(quad[2 * corner], quad[2 * corner + 1]);
                [point.x as f32, point.y as f32]
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{PdfLink, PdfLinkTarget, PdfPageStep, quad_contains, text_string};

    #[test]
    fn a_text_string_reads_in_its_encoding() {
        assert_eq!(text_string(b"Chapter 1"), "Chapter 1");
        // PDFDocEncoding: an en dash, Latin-1's é, and the euro sign.
        assert_eq!(text_string(b"1\x85Intro caf\xe9 \xa0"), "1–Intro café €");
        // UTF-16 with its byte order mark, big- and little-endian.
        assert_eq!(text_string(b"\xfe\xff\x00R\x00\xe9\x4e\x2d"), "Ré中");
        assert_eq!(text_string(b"\xff\xfeR\x00\xe9\x00"), "Ré");
        // UTF-8 with its byte order mark.
        assert_eq!(text_string("\u{feff}Résumé".as_bytes()), "Résumé");
        // A lone surrogate reads as a replacement, and a last odd byte as
        // nothing.
        assert_eq!(text_string(b"\xfe\xff\xd8\x00\x00A\x00"), "\u{fffd}A");
        // Line breaks and tabs read as one space, and the ends go.
        assert_eq!(text_string(b"  One\r\n\ttwo  "), "One two");
        assert_eq!(text_string(&[b'a'; 1000]).chars().count(), 300);
    }

    #[test]
    fn a_quad_holds_the_points_inside_it_whatever_order_its_corners_come_in() {
        // A square 10 points a side, corners counter-clockwise, then in
        // the "Z" order many writers use.
        let around = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let zed = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0], [10.0, 10.0]];
        for quad in [around, zed] {
            for inside in [[5.0, 5.0], [0.0, 0.0], [10.0, 10.0], [0.0, 5.0], [9.9, 0.1]] {
                assert!(quad_contains(&quad, inside), "{quad:?} {inside:?}");
            }
            for outside in [[-0.1, 5.0], [10.1, 5.0], [5.0, 10.1], [20.0, 20.0]] {
                assert!(!quad_contains(&quad, outside), "{quad:?} {outside:?}");
            }
        }
        // Corners on one line hold nothing, not even points on that line.
        let flat = [[0.0, 0.0], [5.0, 0.0], [10.0, 0.0], [20.0, 0.0]];
        assert!(!quad_contains(&flat, [5.0, 0.0]));
    }

    #[test]
    fn a_link_with_quads_holds_only_the_points_in_them() {
        let link = PdfLink {
            rect: [0.0, 0.0, 100.0, 40.0],
            quads: vec![
                [[0.0, 0.0], [100.0, 0.0], [0.0, 15.0], [100.0, 15.0]],
                [[0.0, 25.0], [40.0, 25.0], [0.0, 40.0], [40.0, 40.0]],
            ],
            target: PdfLinkTarget::Step(PdfPageStep::Next),
        };
        assert!(link.contains([50.0, 10.0]));
        assert!(link.contains([20.0, 30.0]));
        assert!(!link.contains([50.0, 20.0]), "between the two lines");
        assert!(!link.contains([60.0, 30.0]), "past the end of the second");
        let whole = PdfLink {
            quads: Vec::new(),
            ..link
        };
        assert!(whole.contains([50.0, 20.0]));
        assert!(whole.contains([100.0, 40.0]), "an edge counts");
        assert!(!whole.contains([100.1, 40.0]));
    }
}
