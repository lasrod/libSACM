//! The read limits (LIB-SEC-003, LIB-SEC-007, LIB-SEC-022, LIB-SEC-023, LIB-SEC-033; ADR
//! 0041 D1, D2, amendments 1, 2, 4, 5 and 7).
//!
//! - **[`Limits`] and [`Limit`].** What a caller sets, and which limit a refusal names.
//! - **The pre-parse scan.** It checks the nesting depth, the namespace bindings in
//!   scope, the namespace copies, the attributes and the namespace URI length of each
//!   element before roxmltree parses.
//! - **The [`Budget`].** What a read keeps besides the parsed tree.
//! - **The written form's check** ([`check_written`]). Once a read has built its
//!   document, the same per-element checks, the copies aside, run on the tolerant write
//!   of it, without indentation, piece by piece (LIB-COMPAT-024, ADR 0041 D11).
//!
//! The scan is one linear pass in document order.
//!
//! - **It skips** comments, CDATA sections, processing instructions (the XML
//!   declaration included), quoted attribute values and character data.
//! - **At each start tag** it runs the checks below, in order. A self-closing tag pops
//!   at once.
//! - **It stops without refusing** at `<!` other than a comment or a CDATA section (a
//!   DOCTYPE, which the parser refuses), at a construct that is not closed, and at an
//!   end tag with nothing open. The parser refuses what is left.
//!
//! The checks at a start tag:
//!
//! 1. The depth.
//! 2. The distinct bindings in scope.
//! 3. The running total of bindings in scope at the elements that declare one. roxmltree
//!    0.21 copies these into its namespace table, and they count against the node limit.
//! 4. The element's attributes, the first namespace declaration of each prefix not
//!    counted.
//! 5. The longest namespace URI the tag declares, in bytes as written.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::Hash;

use super::input::{is_xml_space, locate};
use super::output::{self, Layout, Sink};
use super::{Mode, ReadError};
use crate::diagnostic::template::{self, Template};
use crate::diagnostic::{Argument, Details, Diagnostic, SourceLocation};
use crate::model::{Document, ElementId};

/// Bounds on what [`read`](super::read) accepts, so that a hostile or broken
/// file is refused instead of exhausting memory (LIB-SEC-003).
///
/// A breach is [`ReadError::LimitExceeded`] (SACM-SEC-003). Both modes apply them.
///
/// | Limit | Default | Checked |
/// |---|---|---|
/// | [`max_input_bytes`](Self::max_input_bytes) | 33,554,432 (32 MiB) | on the input's bytes, first; and, in one budget, on what the read keeps besides the parsed tree: each element and attribute preserved content keeps, 240 and 96 bytes and their namespace text, as each is kept, and each diagnostic, 160 bytes and its text, where it is emitted |
/// | [`max_depth`](Self::max_depth) | 256 | by a scan before parsing, at each start tag; the document element is depth 1. And as resolved, once every root is read: a root that a same-file proxy moves takes the proxy's depth, and its tree shifts with it (SACM23-XMI-030). And on the written form, at each written start tag |
/// | [`max_nodes`](Self::max_nodes) | 1,000,000 | by the parser, for its nodes; by the scan, for the bindings in scope at the elements that declare one |
/// | [`max_namespace_bindings`](Self::max_namespace_bindings) | 256 | by the scan, at each start tag: one per prefix in scope, the default namespace counted, `xml` not. And on the written form, after the depth |
/// | [`max_attributes`](Self::max_attributes) | 256 | by the scan, at each start tag, after the bindings and copies: every attribute but the first namespace declaration of each prefix. And on the written form, after the bindings |
/// | [`max_namespace_uri_bytes`](Self::max_namespace_uri_bytes) | 512 | by the scan, at each start tag, after the attributes: the longest value of an `xmlns` or `xmlns:p`, as written. And on the written form, after the attributes |
///
/// - **The written form.** Once a read has built its document, it checks the
///   tolerant write of it, unindented, as the scan checks the input. A breach
///   refuses the read, in both modes, at the input start tag of the element written.
/// - **So what a read accepts** reads back under the same depth, binding,
///   attribute and namespace URI limits (LIB-COMPAT-024, ADR 0041 D11, D18).
/// - **The size and node limits are each file's own,** namespace copies
///   included: a written file can be larger, and reads back under limits that
///   admit it (ADR 0041 D3).
/// - **Memory.** The size, depth, binding and node limits bound the parsed tree and the SACM
///   elements read from it, and the budget below bounds what a read keeps besides them. The
///   bindings in scope that the parser copies count against the node limit.
/// - **Time.** The size, attribute and namespace URI limits bound it. The parser checks each
///   attribute of an element against the earlier ones, at most 255 at the default
///   (LIB-SEC-007), and compares the whole namespace URIs of two with the same local name,
///   at most 512 bytes each (LIB-SEC-033).
/// - **So read time is linear** in the input's size, but a file made of such attributes
///   takes about four times the time of plain Claims of its size.
/// - **One budget** holds what the read keeps besides the parsed tree and the SACM
///   elements, as listed below. It counts against the size limit, apart from the
///   input's own size (ADR 0041 D2, amendment 1).
/// - **Kept content** (`SACM-SEC-003/kept-content`): 240 bytes for each element preserved
///   content keeps and 96 for each attribute, about the size of what holds each, and the
///   namespace URIs their names hold and `prefix + URI + 10` for each binding an element declares.
/// - **Counted as one sum** as each element, with its attributes, or each attribute is kept. So
///   a read keeps at most 139,810 preserved elements, or 349,525 attributes, at the defaults
///   (LIB-SEC-023, ADR 0041 amendment 5).
/// - **Kept namespace text** (`SACM-SEC-003/kept-namespaces`): the namespace of a subclass
///   type (LIB-COMPAT-017), and `prefix + URI + 10` for each binding a preserved element
///   gains where it is written (LIB-COMPAT-022), counted where it is added.
/// - **Kept diagnostics** (`SACM-SEC-003/kept-text`): 160 bytes for each emitted diagnostic, about
///   the size of a [`Diagnostic`] itself, and the bytes of its text arguments and of its affected
///   ids, counted as one sum where it is emitted. So a read keeps at most `max_input_bytes / 160`
///   diagnostics, 209,715 at the defaults (LIB-SEC-022, ADR 0041 amendment 4).
/// - **Not counted on its own:** a diagnostic's rendered message, which repeats
///   those arguments, escaped, up to six times their size. A few templates
///   render an argument twice.
/// - **Refused where the budget passes the limit,** in both modes: at the
///   element, attribute or diagnostic. So neither grows with elements times
///   bindings, or with ids times diagnostics, unchecked.
///
/// # Memory
///
/// The peak memory of a read at the defaults is recorded in
/// [`read`](super::read#limits).
///
/// # Examples
///
/// ```
/// use sacm::xmi::{self, Limit, Limits, ReadError, ReadOptions};
///
/// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="p">
///   <argumentElement xmi:type="sacm:Claim" xmi:id="c1"><name content="C1"/></argumentElement>
/// </sacm:ArgumentPackage>"#;
/// // The package is depth 1, the Claim 2 and its name 3.
/// let options = ReadOptions::default().with_limits(Limits::default().with_max_depth(2));
/// let error = xmi::read(input, &options).unwrap_err();
/// assert!(matches!(error, ReadError::LimitExceeded { limit: Limit::Depth, max: 2, .. }));
/// assert_eq!(error.location().map(|at| (at.line(), at.column())), Some((3, 54)));
/// assert_eq!(error.to_string(), "an element is nested deeper than the depth limit of 2 at line 3, column 54");
///
/// // With the default limits it reads.
/// assert!(xmi::read(input, &ReadOptions::default()).is_ok());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[expect(
    clippy::struct_field_names,
    reason = "each field is a maximum, named as its getter and setter are"
)]
pub struct Limits {
    /// The most bytes of input, and of what a read keeps besides the parsed
    /// tree.
    max_input_bytes: u64,
    /// The deepest element.
    max_depth: u64,
    /// The most XML nodes, and namespace copies.
    max_nodes: u64,
    /// The most bindings in scope at one element.
    max_namespace_bindings: u64,
    /// The most attributes on one element, the first namespace declaration
    /// of each prefix not counted.
    max_attributes: u64,
    /// The longest namespace URI one declaration may give, in bytes as written.
    max_namespace_uri_bytes: u64,
}

impl Default for Limits {
    /// 33,554,432 bytes (32 MiB), depth 256, 1,000,000 nodes, 256 bindings, 256
    /// attributes and namespace URIs of 512 bytes.
    ///
    /// M6 decision Q9, with the size and node limits as the maintainer lowered
    /// them on 2026-11-19; the attributes by ADR 0041 amendment 2;
    /// the URI length by ADR 0041 amendment 7.
    fn default() -> Self {
        Self {
            max_input_bytes: 33_554_432,
            max_depth: 256,
            max_nodes: 1_000_000,
            max_namespace_bindings: 256,
            max_attributes: 256,
            max_namespace_uri_bytes: 512,
        }
    }
}

impl Limits {
    /// These limits, refusing input of more than `bytes` bytes.
    ///
    /// What the read keeps besides the parsed tree is counted against the same
    /// limit, in one budget: each element and attribute of preserved content,
    /// 240 and 96 bytes and their namespace text (LIB-SEC-023), and each
    /// diagnostic, 160 bytes and its text (LIB-SEC-022).
    ///
    /// # Examples
    ///
    /// ```
    /// use sacm::xmi::{self, Limits, ReadOptions};
    ///
    /// // Ten preserved `<x/>`: each counts 240 bytes for the element and 178
    /// // for its diagnostic, 160 and its 18 bytes of text: `x`,
    /// // `ArgumentPackage`, and `p` twice.
    /// let input = format!(
    ///     r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
    ///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="p">{}</sacm:ArgumentPackage>"#,
    ///     "<x/>".repeat(10)
    /// );
    /// let under = |bytes| ReadOptions::default().with_limits(Limits::default().with_max_input_bytes(bytes));
    /// let error = xmi::read(input.as_bytes(), &under(4_179)).unwrap_err();
    /// assert_eq!(error.template(), "SACM-SEC-003/kept-text");
    /// let output = xmi::read(input.as_bytes(), &under(4_180))?;
    /// assert_eq!(output.diagnostics().len(), 10);
    /// # Ok::<(), sacm::xmi::ReadError>(())
    /// ```
    #[must_use]
    pub fn with_max_input_bytes(mut self, bytes: u64) -> Self {
        self.max_input_bytes = bytes;
        self
    }

    /// These limits, refusing an element nested deeper than `depth`; the
    /// document element is depth 1.
    #[must_use]
    pub fn with_max_depth(mut self, depth: u64) -> Self {
        self.max_depth = depth;
        self
    }

    /// These limits, refusing input of more than `nodes` XML nodes, and
    /// namespace copies beyond it.
    ///
    /// - **A node** is the document node, an element, a text, a comment or a
    ///   processing instruction.
    /// - **At 4,294,967,295 or more,** the parser's own capacity applies
    ///   (SACM-SEC-002).
    #[must_use]
    pub fn with_max_nodes(mut self, nodes: u64) -> Self {
        self.max_nodes = nodes;
        self
    }

    /// These limits, refusing an element with more than `bindings` namespace
    /// bindings in scope.
    ///
    /// One per prefix: the default namespace is counted, `xml` is not.
    #[must_use]
    pub fn with_max_namespace_bindings(mut self, bindings: u64) -> Self {
        self.max_namespace_bindings = bindings;
        self
    }

    /// These limits, refusing an element with more than `attributes` attributes
    /// in its start tag.
    ///
    /// - **Not counted:** the first declaration of each prefix (`xmlns` or
    ///   `xmlns:p`), because the bindings limit bounds it. A declaration that
    ///   repeats one earlier in the same start tag is counted.
    /// - **Raise it only for trusted input.** The parser compares each attribute
    ///   of an element with the earlier ones, so an element's read time grows
    ///   with the square of its attributes.
    /// - **Above 65,535,** the parser's own capacity applies: roxmltree refuses an
    ///   element with more attributes, which is
    ///   [`ReadError::Unsupported`](super::ReadError::Unsupported)
    ///   (SACM-SEC-002).
    ///
    /// # Examples
    ///
    /// ```
    /// use sacm::xmi::{self, Limit, Limits, ReadError, ReadOptions};
    ///
    /// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
    ///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:v="urn:v"
    ///     xmi:id="p" v:a="1" v:b="2"/>"#;
    /// // Three attributes; the three namespace declarations do not count.
    /// let tight = ReadOptions::default().with_limits(Limits::default().with_max_attributes(2));
    /// let error = xmi::read(input, &tight).unwrap_err();
    /// assert!(matches!(error, ReadError::LimitExceeded { limit: Limit::Attributes, max: 2, .. }));
    /// assert_eq!(error.template(), "SACM-SEC-003/attributes");
    /// assert_eq!(error.to_string(), "an element has more attributes than the limit of 2 at line 1, column 1");
    /// assert_eq!(Limits::default().max_attributes(), 256);
    /// assert!(xmi::read(input, &ReadOptions::default()).is_ok());
    /// ```
    #[must_use]
    pub fn with_max_attributes(mut self, attributes: u64) -> Self {
        self.max_attributes = attributes;
        self
    }

    /// These limits, refusing an element that declares a namespace URI longer than
    /// `bytes` bytes, as written (LIB-SEC-033).
    ///
    /// - **What is measured.** The value of each `xmlns` and `xmlns:p` in a start tag, as
    ///   written between its quotes, in UTF-8 bytes: `&amp;` is five. `xmlns:xml` and a
    ///   repeated declaration are measured too.
    /// - **The written form is measured too.** A write escapes `"`, `&`, `<`, `>` and line
    ///   ends, so a URI can be written longer than it was read; a read refuses it then.
    /// - **Below 37** every SACM document is refused: the SACM 2.3 namespace that a write
    ///   declares has 37 bytes.
    /// - **Raise it only for trusted input.** The parser compares the whole URIs of
    ///   attributes with the same local name, so read time grows with their length.
    ///
    /// # Examples
    ///
    /// ```
    /// use sacm::xmi::{self, Limit, Limits, ReadError, ReadOptions};
    ///
    /// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
    ///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="p"/>"#;
    /// let under = |bytes| {
    ///     ReadOptions::default().with_limits(Limits::default().with_max_namespace_uri_bytes(bytes))
    /// };
    /// let error = xmi::read(input, &under(36)).unwrap_err();
    /// assert!(matches!(error, ReadError::LimitExceeded { limit: Limit::NamespaceUriBytes, max: 36, .. }));
    /// assert_eq!(error.template(), "SACM-SEC-003/namespace-uri-bytes");
    /// assert_eq!(
    ///     error.to_string(),
    ///     "an element declares a namespace URI longer than the limit of 36 bytes at line 1, column 1"
    /// );
    /// assert!(xmi::read(input, &under(37)).is_ok());
    /// ```
    #[must_use]
    pub fn with_max_namespace_uri_bytes(mut self, bytes: u64) -> Self {
        self.max_namespace_uri_bytes = bytes;
        self
    }

    /// The most bytes of input, and of what a read keeps besides the parsed tree.
    ///
    /// What it keeps is each element and attribute of preserved content, 240
    /// and 96 bytes and their namespace text (LIB-SEC-023), and each
    /// diagnostic, 160 bytes and its text (LIB-SEC-022).
    #[must_use]
    pub fn max_input_bytes(&self) -> u64 {
        self.max_input_bytes
    }

    /// The deepest an element may be nested; the document element is depth
    /// 1.
    #[must_use]
    pub fn max_depth(&self) -> u64 {
        self.max_depth
    }

    /// The most XML nodes the parser builds, and the most namespace bindings
    /// it copies.
    #[must_use]
    pub fn max_nodes(&self) -> u64 {
        self.max_nodes
    }

    /// The most namespace bindings in scope at one element.
    #[must_use]
    pub fn max_namespace_bindings(&self) -> u64 {
        self.max_namespace_bindings
    }

    /// The most attributes one element may have, the first namespace
    /// declaration of each prefix not counted.
    #[must_use]
    pub fn max_attributes(&self) -> u64 {
        self.max_attributes
    }

    /// The most bytes one namespace URI may have where an element declares it, as written.
    #[must_use]
    pub fn max_namespace_uri_bytes(&self) -> u64 {
        self.max_namespace_uri_bytes
    }

    /// The node limit to give roxmltree: `max_nodes`, at most `u32::MAX`.
    pub(super) fn parser_nodes(&self) -> u32 {
        u32::try_from(self.max_nodes).unwrap_or(u32::MAX)
    }

    /// Whether the node limit is below the parser's own capacity, so that
    /// the parser's node error is this limit's.
    pub(super) fn bounds_the_parser(&self) -> bool {
        self.max_nodes < u64::from(u32::MAX)
    }
}

/// Which of the [`Limits`] an input went over, as [`ReadError::LimitExceeded`]
/// reports it.
///
/// # Examples
///
/// ```
/// use sacm::xmi::{self, Limit, Limits, ReadError, ReadOptions};
///
/// let options = ReadOptions::default().with_limits(Limits::default().with_max_input_bytes(8));
/// let error = xmi::read(b"<a><b/></a>", &options).unwrap_err();
/// assert!(matches!(error, ReadError::LimitExceeded { limit: Limit::InputBytes, max: 8, .. }));
/// assert_eq!(Limit::InputBytes.to_string(), "input bytes");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub enum Limit {
    /// [`Limits::max_input_bytes`]: the input's size, and what the read keeps
    /// besides the parsed tree.
    InputBytes,
    /// [`Limits::max_depth`].
    Depth,
    /// [`Limits::max_nodes`]: the parser's nodes, and the namespace bindings
    /// it copies.
    Nodes,
    /// [`Limits::max_namespace_bindings`].
    NamespaceBindings,
    /// [`Limits::max_attributes`]: the attributes of one element, the first
    /// namespace declaration of each prefix not counted.
    Attributes,
    /// [`Limits::max_namespace_uri_bytes`].
    NamespaceUriBytes,
}

impl fmt::Display for Limit {
    /// `input bytes`, `depth`, `nodes`, `namespace bindings`, `attributes` or
    /// `namespace URI bytes`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InputBytes => "input bytes",
            Self::Depth => "depth",
            Self::Nodes => "nodes",
            Self::NamespaceBindings => "namespace bindings",
            Self::Attributes => "attributes",
            Self::NamespaceUriBytes => "namespace URI bytes",
        })
    }
}

/// The refusal for `limit`, whose value is `max`, at `location`, with the
/// message of `template`: its `max`, after `size` for the input's size.
pub(super) fn exceeded(
    limit: Limit,
    max: u64,
    location: Option<SourceLocation>,
    template: &'static Template,
    size: Option<u64>,
) -> ReadError {
    let mut arguments = Vec::new();
    if let Some(size) = size {
        arguments.push(Argument::count("size", size));
    }
    arguments.push(Argument::count("max", max));
    ReadError::LimitExceeded {
        limit,
        max,
        location,
        details: Details::new(template, arguments),
    }
}

/// Refuses `input` if it is longer than the size limit: the first check of a
/// read, on the bytes.
pub(super) fn check_size(input: &[u8], limits: &Limits) -> Result<(), ReadError> {
    let size = u64::try_from(input.len()).unwrap_or(u64::MAX);
    if size > limits.max_input_bytes {
        return Err(exceeded(
            Limit::InputBytes,
            limits.max_input_bytes,
            None,
            &template::SEC_003_INPUT_BYTES,
            Some(size),
        ));
    }
    Ok(())
}

/// What each diagnostic a read keeps counts against the budget besides its
/// text: 160 bytes, the size of a [`Diagnostic`] on a 64-bit target
/// (LIB-SEC-022, ADR 0041 amendment 4). A constant, not `size_of`, so that a
/// read keeps or refuses the same input on every target.
const DIAGNOSTIC_BYTES: u64 = 160;

/// What each element that preserved content keeps counts against the budget besides its
/// namespace text: 240 bytes, the two events that hold its start and its end, 120 bytes
/// each on a 64-bit target (LIB-SEC-023, ADR 0041 amendment 5). A constant, as
/// [`DIAGNOSTIC_BYTES`] is.
const KEPT_ELEMENT_BYTES: u64 = 240;

/// What each attribute that preserved content keeps counts against the budget besides its
/// namespace text: 96 bytes, the size of what holds it on a 64-bit target (LIB-SEC-023,
/// ADR 0041 amendment 5).
const KEPT_ATTRIBUTE_BYTES: u64 = 96;

/// What a read keeps besides the parsed tree, counted in one budget against
/// the size limit (LIB-SEC-003, LIB-SEC-022, LIB-SEC-023; ADR 0041 D2,
/// amendments 1, 4 and 5): each element and attribute of preserved content,
/// [`KEPT_ELEMENT_BYTES`] and [`KEPT_ATTRIBUTE_BYTES`] and their namespace
/// text, as each is kept; the namespace text kept apart from them, each URI
/// and binding as it is kept; and every diagnostic as it is emitted:
/// [`DIAGNOSTIC_BYTES`] and the bytes of its text arguments and of its
/// affected ids. A
/// diagnostic's rendered message repeats its text arguments and is not
/// counted on its own; a few templates render an argument twice. The count
/// never decreases.
pub(super) struct Budget<'t> {
    /// The text the read is of, which a refusal is located in.
    text: &'t str,
    /// The size limit.
    max: u64,
    /// The bytes kept so far.
    kept: Cell<u64>,
}

impl<'t> Budget<'t> {
    /// Nothing kept yet, in a read of `text` under `limits`.
    pub(super) fn new(text: &'t str, limits: &Limits) -> Self {
        Self {
            text,
            max: limits.max_input_bytes,
            kept: Cell::new(0),
        }
    }

    /// Counts what preserved content keeps at byte `offset`: `elements`
    /// elements and `attributes` attributes, at their fixed costs, and
    /// `namespace_text` bytes of their namespace text, as one sum. Refuses it
    /// there (`SACM-SEC-003/kept-content`) once the budget passes the limit.
    pub(super) fn keep_content(
        &self,
        elements: u64,
        attributes: u64,
        namespace_text: u64,
        offset: usize,
    ) -> Result<(), ReadError> {
        let bytes = elements
            .saturating_mul(KEPT_ELEMENT_BYTES)
            .saturating_add(attributes.saturating_mul(KEPT_ATTRIBUTE_BYTES))
            .saturating_add(namespace_text);
        self.keep(bytes, offset, &template::SEC_003_KEPT_CONTENT)
    }

    /// Counts `bytes` of namespace text that preserved content keeps apart
    /// from a kept element or attribute at byte `offset`: the namespace of a
    /// subclass type (LIB-COMPAT-017) and the bindings a preserved element
    /// gains where it is written (LIB-COMPAT-022). Refuses it there
    /// (`SACM-SEC-003/kept-namespaces`) once the budget passes the limit.
    pub(super) fn keep_namespace_text(&self, bytes: u64, offset: usize) -> Result<(), ReadError> {
        self.keep(bytes, offset, &template::SEC_003_KEPT_NAMESPACES)
    }

    /// Counts `diagnostic`, emitted at byte `offset`: [`DIAGNOSTIC_BYTES`]
    /// and its text, as one sum. Refuses it there (`SACM-SEC-003/kept-text`)
    /// once the budget passes the limit.
    pub(super) fn keep_diagnostic(
        &self,
        diagnostic: &Diagnostic,
        offset: usize,
    ) -> Result<(), ReadError> {
        let bytes = DIAGNOSTIC_BYTES.saturating_add(text_bytes(diagnostic));
        self.keep(bytes, offset, &template::SEC_003_KEPT_TEXT)
    }

    /// Adds `bytes` at byte `offset`, refusing with `template` once the
    /// budget passes the limit.
    fn keep(
        &self,
        bytes: u64,
        offset: usize,
        template: &'static Template,
    ) -> Result<(), ReadError> {
        let kept = self.kept.get().saturating_add(bytes);
        self.kept.set(kept);
        if kept > self.max {
            return Err(exceeded(
                Limit::InputBytes,
                self.max,
                locate(self.text, offset),
                template,
                None,
            ));
        }
        Ok(())
    }

    /// The bytes kept so far.
    #[cfg(test)]
    pub(super) fn kept(&self) -> u64 {
        self.kept.get()
    }
}

/// The text of `diagnostic` that counts against the budget: the bytes of its
/// Text and Prose arguments and of its affected ids.
fn text_bytes(diagnostic: &Diagnostic) -> u64 {
    let arguments = diagnostic
        .arguments()
        .iter()
        .filter_map(|argument| {
            let value = argument.value();
            value.as_text().or_else(|| value.as_prose())
        })
        .map(str::len);
    let affected = diagnostic.affected().iter().map(|id| id.as_str().len());
    let length = arguments
        .chain(affected)
        .fold(0_usize, usize::saturating_add);
    u64::try_from(length).unwrap_or(u64::MAX)
}

/// The namespace bindings in scope during a scan: how many declarations of
/// each prefix are open, and how many prefixes have one, kept as each
/// declaration opens and closes. A prefix `P` is `None` for the default
/// namespace.
struct Scope<P> {
    /// The open declarations of each prefix.
    open: HashMap<P, u32>,
    /// The prefixes with at least one open declaration.
    distinct: u64,
}

impl<P: Eq + Hash + Clone> Scope<P> {
    /// No declaration open.
    fn new() -> Self {
        Self {
            open: HashMap::new(),
            distinct: 0,
        }
    }

    /// Opens a declaration of `prefix`.
    fn declare(&mut self, prefix: &P) {
        // A prefix already counted is not copied again.
        let count = match self.open.get_mut(prefix) {
            Some(count) => count,
            None => self.open.entry(prefix.clone()).or_insert(0),
        };
        if *count == 0 {
            self.distinct += 1;
        }
        *count = count.saturating_add(1);
    }

    /// Closes a declaration of `prefix`.
    fn undeclare(&mut self, prefix: &P) {
        if let Some(count) = self.open.get_mut(prefix) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.distinct = self.distinct.saturating_sub(1);
            }
        }
    }
}

/// A limit a start tag passes: which, its value, and the template of the
/// refusal.
type Breach = (Limit, u64, &'static Template);

/// The per-element checks a scan runs, the same on the input and on a
/// read's written form: the depth, the bindings and the copies so far.
struct Checks<'l, P> {
    limits: &'l Limits,
    /// The prefixes each open element declared, innermost last.
    frames: Vec<Vec<P>>,
    scope: Scope<P>,
    /// The bindings in scope at each element that declared one, so far.
    ///
    /// `None` on the written form, whose copies are its own file's (ADR 0041
    /// D3, D11).
    copies: Option<u64>,
}

impl<'l, P: Eq + Hash + Clone> Checks<'l, P> {
    /// Nothing open yet, under `limits`, counting the copies if `copies`.
    fn new(limits: &'l Limits, copies: bool) -> Self {
        Self {
            limits,
            frames: Vec::new(),
            scope: Scope::new(),
            copies: copies.then_some(0),
        }
    }

    /// Checks the element whose start tag declares `declared` and has
    /// `attributes` other attributes and namespace URIs of at most
    /// `longest_uri` bytes, then opens it: its depth, then the bindings in
    /// scope at it, then the copies, then its attributes, then the URI
    /// length. The first limit it passes is the breach.
    fn open(&mut self, declared: Vec<P>, attributes: u64, longest_uri: u64) -> Result<(), Breach> {
        let limits = self.limits;
        let depth = u64::try_from(self.frames.len())
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        if depth > limits.max_depth {
            return Err((Limit::Depth, limits.max_depth, &template::SEC_003_DEPTH));
        }
        for prefix in &declared {
            self.scope.declare(prefix);
        }
        if self.scope.distinct > limits.max_namespace_bindings {
            return Err((
                Limit::NamespaceBindings,
                limits.max_namespace_bindings,
                &template::SEC_003_NAMESPACE_BINDINGS,
            ));
        }
        if let Some(copies) = &mut self.copies {
            if !declared.is_empty() {
                *copies = copies.saturating_add(self.scope.distinct);
                if *copies > limits.max_nodes {
                    return Err((
                        Limit::Nodes,
                        limits.max_nodes,
                        &template::SEC_003_NAMESPACE_COPIES,
                    ));
                }
            }
        }
        if attributes > limits.max_attributes {
            return Err((
                Limit::Attributes,
                limits.max_attributes,
                &template::SEC_003_ATTRIBUTES,
            ));
        }
        if longest_uri > limits.max_namespace_uri_bytes {
            return Err((
                Limit::NamespaceUriBytes,
                limits.max_namespace_uri_bytes,
                &template::SEC_003_NAMESPACE_URI_BYTES,
            ));
        }
        self.frames.push(declared);
        Ok(())
    }

    /// Closes the innermost open element; `false` if none is open.
    fn close(&mut self) -> bool {
        let Some(declared) = self.frames.pop() else {
            return false;
        };
        for prefix in &declared {
            self.scope.undeclare(prefix);
        }
        true
    }
}

/// What a scan does at each tag of the text it walks ([`walk`]).
trait Tags<'t> {
    /// Checks and opens the element whose start tag `tag` is at byte
    /// `offset` of the text.
    fn open(&mut self, offset: usize, tag: StartTag<'t>) -> Result<(), ReadError>;

    /// Closes the innermost open element; `false` if none is open.
    fn close(&mut self) -> bool;
}

/// The scan of the input, [`scan`]: a breach refuses at the `<` of its
/// start tag.
struct Scan<'t, 'l> {
    text: &'t str,
    checks: Checks<'l, Option<&'t str>>,
}

impl<'t> Tags<'t> for Scan<'t, '_> {
    fn open(&mut self, offset: usize, tag: StartTag<'t>) -> Result<(), ReadError> {
        self.checks
            .open(tag.declared, tag.attributes, tag.longest_uri)
            .map_err(|(limit, max, template)| {
                exceeded(limit, max, locate(self.text, offset), template, None)
            })
    }

    fn close(&mut self) -> bool {
        self.checks.close()
    }
}

/// Checks the depth, the namespace bindings in scope, the namespace copies,
/// the attributes and the namespace URI length of each element of `text`
/// against `limits`, before it is parsed, as the module docs describe.
pub(super) fn scan(text: &str, limits: &Limits) -> Result<(), ReadError> {
    let mut scan = Scan {
        text,
        checks: Checks::new(limits, true),
    };
    walk(text, &mut scan)
}

/// Where a read's elements start in its input, so that a breach on its
/// written form is located at the input start tag of the element it is
/// written for (LIB-COMPAT-024).
pub(super) struct Places {
    /// The byte offset of the document element's `<`: `xmi:XMI` when the
    /// input is wrapped.
    document: usize,
    /// Each element held, with the byte offset of its start tag's `<`.
    elements: Vec<(ElementId, usize)>,
}

impl Places {
    /// No element yet, in an input whose document element starts at byte
    /// `document`.
    pub(super) fn new(document: usize) -> Self {
        Self {
            document,
            elements: Vec::new(),
        }
    }

    /// Records that the element `id` starts at byte `at`.
    pub(super) fn push(&mut self, id: ElementId, at: usize) {
        self.elements.push((id, at));
    }

    /// The byte offset of the start tag of `owner`, or of the document
    /// element for `None` or an element not recorded. A linear search: it
    /// runs only for a refusal.
    fn offset(&self, owner: Option<&ElementId>) -> usize {
        owner
            .and_then(|owner| self.elements.iter().find(|(id, _)| id == owner))
            .map_or(self.document, |&(_, at)| at)
    }
}

/// The scan of a read's written form ([`check_written`]): the element
/// checks, without the copies, over the pieces the writer emits.
struct Written<'t, 'p, 'l> {
    /// The input, which a refusal is located in.
    text: &'t str,
    places: &'p Places,
    checks: Checks<'l, Option<String>>,
}

/// One piece of the written form, written for `owner`, as [`walk`] scans it.
struct Piece<'w, 't, 'p, 'l, 'o> {
    written: &'w mut Written<'t, 'p, 'l>,
    owner: Option<&'o ElementId>,
}

impl<'s> Tags<'s> for Piece<'_, '_, '_, '_, '_> {
    fn open(&mut self, _: usize, tag: StartTag<'s>) -> Result<(), ReadError> {
        let declared = tag
            .declared
            .into_iter()
            .map(|prefix| prefix.map(str::to_owned))
            .collect();
        let written = &mut *self.written;
        written
            .checks
            .open(declared, tag.attributes, tag.longest_uri)
            .map_err(|(limit, max, template)| {
                let at = written.places.offset(self.owner);
                exceeded(limit, max, locate(written.text, at), template, None)
            })
    }

    fn close(&mut self) -> bool {
        self.written.checks.close()
    }
}

impl Sink for Written<'_, '_, '_> {
    type Stop = ReadError;

    fn take(&mut self, owner: Option<&ElementId>, out: &mut String) -> Result<(), ReadError> {
        let scanned = walk(
            out,
            &mut Piece {
                written: self,
                owner,
            },
        );
        out.clear();
        scanned
    }
}

/// Checks the written form of `document`, which a read of `text` built,
/// against the depth, binding, attribute and namespace URI limits of `limits`,
/// as [`scan`] checks the input (LIB-COMPAT-024, ADR 0041 D11, D18).
///
/// - **The form** is the tolerant write's, which a strict write's equals
///   wherever it succeeds, without indentation, scanned piece by piece. If
///   the tolerant write refuses the document, there is nothing to check.
/// - **Each written start tag:** the depth, then the bindings in scope, then
///   the attributes, then the namespace URIs. The size and node limits and
///   the copies are each file's own (ADR 0041 D3).
///
/// # Errors
///
/// [`ReadError::LimitExceeded`] for the first breach, with the template of
/// its limit, at the input start tag of the element it is written for in
/// `places`, or of the document element for what is written outside every
/// element.
pub(super) fn check_written(
    text: &str,
    document: &Document,
    places: &Places,
    limits: &Limits,
) -> Result<(), ReadError> {
    let Ok(plan) = output::plan(document, Mode::Tolerant) else {
        return Ok(());
    };
    let mut written = Written {
        text,
        places,
        checks: Checks::new(limits, false),
    };
    output::emit(document, &plan, Layout::Flat, &mut written).map(drop)
}

/// Walks `text` in document order, as the module docs describe, handing
/// each start tag and end tag to `tags`.
fn walk<'t>(text: &'t str, tags: &mut impl Tags<'t>) -> Result<(), ReadError> {
    let mut offset = 0;
    while let Some(rest) = text.get(offset..).filter(|rest| !rest.is_empty()) {
        let length = if rest.starts_with("<!--") {
            past(rest, "<!--", "-->")
        } else if rest.starts_with("<![CDATA[") {
            past(rest, "<![CDATA[", "]]>")
        } else if rest.starts_with("<!") {
            // A DOCTYPE, which the parser refuses.
            None
        } else if rest.starts_with("<?") {
            past(rest, "<?", "?>")
        } else if rest.starts_with("</") {
            if tags.close() {
                rest.find('>').map(|end| end + 1)
            } else {
                None
            }
        } else if rest.starts_with('<') {
            match start_tag(rest) {
                Some(tag) => {
                    let (length, empty) = (tag.length, tag.empty);
                    tags.open(offset, tag)?;
                    if empty {
                        tags.close();
                    }
                    Some(length)
                }
                None => None,
            }
        } else {
            Some(rest.find('<').unwrap_or(rest.len()))
        };
        // Every length is at least 1.
        let Some(length) = length else {
            break;
        };
        offset += length;
    }
    Ok(())
}

/// The length of the construct at the start of `rest`, which opens with
/// `open`, through the first `close` after it; `None` if it is not closed.
fn past(rest: &str, open: &str, close: &str) -> Option<usize> {
    let body = rest.get(open.len()..)?;
    body.find(close).map(|end| open.len() + end + close.len())
}

/// A start tag as the scan reads it.
#[derive(Debug, PartialEq, Eq)]
struct StartTag<'t> {
    /// Its length through its `>`.
    length: usize,
    /// The prefixes it declares, each once: `None` for the default
    /// namespace; `xml` left out.
    declared: Vec<Option<&'t str>>,
    /// Its attributes, the first namespace declaration of each prefix not
    /// counted, repeats included.
    attributes: u64,
    /// The bytes of the longest namespace URI it declares, as written between
    /// its quotes; `xmlns:xml` and repeats included, 0 without a declaration.
    longest_uri: u64,
    /// Whether it is self-closing.
    empty: bool,
}

/// The start tag at the start of `rest`. `None` if it is not a well-formed
/// tag the scan can follow, which the parser then refuses.
fn start_tag(rest: &str) -> Option<StartTag<'_>> {
    let after = rest.get(1..)?;
    let name = after
        .find(|c: char| is_xml_space(c) || matches!(c, '/' | '>'))
        .unwrap_or(after.len());
    if name == 0 {
        return None;
    }
    let mut index = 1 + name;
    let mut declared = Vec::new();
    // The prefixes this tag has declared, `xml` included.
    let mut seen = HashSet::new();
    let mut attributes: u64 = 0;
    let mut longest_uri: u64 = 0;
    loop {
        let tail = rest.get(index..)?;
        let trimmed = tail.trim_start_matches(is_xml_space);
        index += tail.len() - trimmed.len();
        if trimmed.starts_with('>') {
            return Some(StartTag {
                length: index + 1,
                declared,
                attributes,
                longest_uri,
                empty: false,
            });
        }
        if trimmed.starts_with("/>") {
            return Some(StartTag {
                length: index + 2,
                declared,
                attributes,
                longest_uri,
                empty: true,
            });
        }
        let length = trimmed.find(|c: char| is_xml_space(c) || matches!(c, '=' | '/' | '>'))?;
        if length == 0 {
            return None;
        }
        let attribute = trimmed.get(..length)?;
        index += length;
        let tail = rest.get(index..)?;
        let trimmed = tail.trim_start_matches(is_xml_space);
        index += tail.len() - trimmed.len();
        if !trimmed.starts_with('=') {
            return None;
        }
        index += 1;
        let tail = rest.get(index..)?;
        let trimmed = tail.trim_start_matches(is_xml_space);
        index += tail.len() - trimmed.len();
        let quote = trimmed
            .chars()
            .next()
            .filter(|&c| matches!(c, '"' | '\''))?;
        let value = trimmed.get(1..)?.find(quote)?;
        index += value + 2;
        let declaration = if attribute == "xmlns" {
            Some(None)
        } else {
            attribute.strip_prefix("xmlns:").map(Some)
        };
        if declaration.is_some() {
            longest_uri = longest_uri.max(u64::try_from(value).unwrap_or(u64::MAX));
        }
        match declaration {
            // The first declaration of its prefix in this tag.
            Some(prefix) if seen.insert(prefix) => {
                if prefix != Some("xml") {
                    declared.push(prefix);
                }
            }
            // An attribute, or a declaration that repeats one in this tag.
            _ => attributes = attributes.saturating_add(1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Limits, StartTag, scan, start_tag};

    #[test]
    fn a_start_tag_gives_its_length_declarations_and_whether_it_is_empty() {
        assert_eq!(
            start_tag("<a xmlns='u' xmlns:b=\">\" c=\"1\"/>x"),
            Some(StartTag {
                length: 32,
                declared: vec![None, Some("b")],
                attributes: 1,
                longest_uri: 1,
                empty: true,
            })
        );
        assert_eq!(
            start_tag("<a xmlns:xml=\"u\">"),
            Some(StartTag {
                length: 17,
                declared: vec![],
                attributes: 0,
                longest_uri: 1,
                empty: false,
            })
        );
        // An `xml:` attribute and a repeated one count, each time.
        assert_eq!(
            start_tag("<a xml:lang=\"en\" b=\"1\" b=\"2\">"),
            Some(StartTag {
                length: 29,
                declared: vec![],
                attributes: 3,
                longest_uri: 0,
                empty: false,
            })
        );
        // The first declaration of each prefix, `xml` included, is not
        // counted, and is declared once; each repeat counts.
        assert_eq!(
            start_tag(
                "<a xmlns=\"\" xmlns:xml=\"x\" xmlns:p=\"u\" xmlns=\"\" xmlns:xml=\"x\" \
                 xmlns:p=\"u\" xmlns:p=\"u\" b=\"1\"/>"
            ),
            Some(StartTag {
                length: 92,
                declared: vec![None, Some("p")],
                attributes: 5,
                longest_uri: 1,
                empty: true,
            })
        );
        assert_eq!(start_tag("<a b>"), None);
        assert_eq!(start_tag("< a>"), None);
        assert_eq!(start_tag("<a b=\"1>"), None);
    }

    #[test]
    fn the_scan_stops_without_refusing_where_the_parser_refuses() {
        let tight = Limits::default().with_max_depth(1);
        for text in [
            "<a></b></c><d><e/></d>",
            "<a><!-- x",
            "<!DOCTYPE a><a><b/></a>",
            "<a b>",
        ] {
            assert!(scan(text, &tight).is_ok(), "{text}");
        }
        assert!(scan("<a/><b><c/></b>", &tight).is_err());
    }

    #[test]
    fn only_the_elements_that_declare_a_binding_add_copies() {
        // `r` declares one: 1 copy; `x` and `y` declare none, so add none.
        let one = Limits::default().with_max_nodes(1);
        assert!(scan("<r xmlns:a=\"u\"><x/><y/></r>", &one).is_ok());
        assert!(scan("<r xmlns:a=\"u\"><x xmlns:b=\"v\"/></r>", &one).is_err());
    }

    #[test]
    fn a_declaration_repeats_only_within_its_own_start_tag() {
        // `b` declares again what `a` and its sibling declared: in its own
        // tag that is a first declaration, so `b` has 1 attribute.
        let one = Limits::default().with_max_attributes(1);
        for text in [
            "<a xmlns=\"\" xmlns:xml=\"x\" xmlns:p=\"u\"><b xmlns=\"\" xmlns:xml=\"x\" xmlns:p=\"u\" c=\"1\"/></a>",
            "<r><a xmlns=\"\" xmlns:p=\"u\"/><b xmlns=\"\" xmlns:p=\"u\" c=\"1\"/></r>",
        ] {
            assert!(scan(text, &one).is_ok(), "{text}");
        }
        // Each repeat in one tag counts, so 2 attributes are over 1.
        for text in [
            "<a xmlns=\"\" xmlns=\"\" c=\"1\"/>",
            "<a xmlns:xml=\"x\" xmlns:xml=\"x\" c=\"1\"/>",
            "<a xmlns:p=\"u\" xmlns:p=\"u\" c=\"1\"/>",
        ] {
            assert_eq!(
                scan(text, &one).err().map(|e| e.template()),
                Some("SACM-SEC-003/attributes"),
                "{text}"
            );
        }
    }

    #[test]
    fn the_depth_is_checked_before_the_bindings_and_those_before_the_copies() {
        let template = |text: &str, limits: &Limits| scan(text, limits).err().map(|e| e.template());
        let both = "<a xmlns:b=\"u\"><c xmlns:d=\"v\"/></a>";
        let tight = Limits::default()
            .with_max_depth(1)
            .with_max_namespace_bindings(1)
            .with_max_nodes(1);
        assert_eq!(template(both, &tight), Some("SACM-SEC-003/depth"));
        assert_eq!(
            template(both, &tight.with_max_depth(2)),
            Some("SACM-SEC-003/namespace-bindings")
        );
        assert_eq!(
            template(
                both,
                &tight.with_max_depth(2).with_max_namespace_bindings(2)
            ),
            Some("SACM-SEC-003/namespace-copies")
        );
    }

    #[test]
    fn the_attributes_are_checked_after_the_depth_the_bindings_and_the_copies() {
        let template = |text: &str, limits: &Limits| scan(text, limits).err().map(|e| e.template());
        // `c` is depth 2, has 2 bindings in scope, takes the copies to 3, and
        // has 2 attributes besides its declaration.
        let all = "<a xmlns:b=\"u\"><c xmlns:d=\"v\" e=\"1\" f=\"2\"/></a>";
        let tight = Limits::default()
            .with_max_depth(1)
            .with_max_namespace_bindings(1)
            .with_max_nodes(1)
            .with_max_attributes(1);
        assert_eq!(template(all, &tight), Some("SACM-SEC-003/depth"));
        let tight = tight.with_max_depth(2);
        assert_eq!(
            template(all, &tight),
            Some("SACM-SEC-003/namespace-bindings")
        );
        let tight = tight.with_max_namespace_bindings(2);
        assert_eq!(template(all, &tight), Some("SACM-SEC-003/namespace-copies"));
        let tight = tight.with_max_nodes(3);
        assert_eq!(template(all, &tight), Some("SACM-SEC-003/attributes"));
        assert_eq!(template(all, &tight.with_max_attributes(2)), None);
    }

    #[test]
    fn a_diagnostics_text_is_its_text_arguments_and_affected_ids() {
        use crate::diagnostic::template;
        use crate::diagnostic::{Argument, Diagnostic, Severity};
        use crate::model::ElementId;
        let diagnostic = Diagnostic::emit(
            &template::XMI_003_ELEMENT_KEPT,
            Severity::Warning,
            "LIB-COMPAT-003",
            vec![
                Argument::text("element", "v:x"),
                Argument::text("holder_class", "Claim"),
                Argument::text("holder_id", "c1"),
            ],
        )
        .set_affected([ElementId::new("c1")]);
        assert_eq!(super::text_bytes(&diagnostic), 3 + 5 + 2 + 2);
        // A count argument is no text.
        let counted = Diagnostic::emit(
            &template::SEC_003_KEPT_TEXT,
            Severity::Error,
            "LIB-SEC-003",
            vec![Argument::count("max", 123_456)],
        );
        assert_eq!(super::text_bytes(&counted), 0);
        // A prose argument is text (LIB-DIAG-004); no diagnostic template
        // has one yet, so this one is built by hand.
        let prose = Diagnostic::emit(
            &template::SEC_002_UNHELD_OUTSIDE,
            Severity::Error,
            "LIB-SEC-002",
            vec![Argument::prose("error", "four")],
        );
        assert_eq!(super::text_bytes(&prose), 4);
        // The budget counts a diagnostic's 160 bytes and its text as one sum,
        // and refuses at the first count that passes the limit.
        let text = "<a/>";
        let budget = super::Budget::new(text, &Limits::default().with_max_input_bytes(172));
        assert!(budget.keep_diagnostic(&diagnostic, 0).is_ok());
        assert!(budget.keep_namespace_text(1, 0).is_err());
        assert_eq!(budget.kept(), 173);
    }

    /// The fixed costs of kept content are constants, so a read keeps or
    /// refuses the same input on every target; on a 64-bit target they are
    /// two events, a kept element's start and end, and the size of what holds
    /// a kept attribute (LIB-SEC-023, ADR 0041 amendment 5 D15).
    #[test]
    fn the_fixed_costs_are_two_events_and_an_attribute_on_64_bit_targets() {
        use crate::model::{Attr, Event};
        assert_eq!(
            (super::KEPT_ELEMENT_BYTES, super::KEPT_ATTRIBUTE_BYTES),
            (240, 96),
            "LIB-SEC-023: a change is a decision on the charge (ADR 0041 amendment 5)"
        );
        if cfg!(target_pointer_width = "64") {
            assert_eq!(
                (
                    2 * std::mem::size_of::<Event>(),
                    std::mem::size_of::<Attr>()
                ),
                (240, 96),
                "LIB-SEC-023: a change is a decision on the charge (ADR 0041 amendment 5)"
            );
        }
    }

    /// A kept element, its attributes and their namespace text are counted
    /// as one sum, and refused with `SACM-SEC-003/kept-content` once the
    /// budget passes the limit (LIB-SEC-023).
    #[test]
    fn kept_content_is_its_elements_attributes_and_namespace_text_as_one_sum() {
        let text = "<a/>";
        let budget = super::Budget::new(text, &Limits::default().with_max_input_bytes(341));
        assert!(budget.keep_content(1, 1, 5, 0).is_ok());
        assert_eq!(budget.kept(), 240 + 96 + 5);
        let refused = budget.keep_content(0, 0, 1, 0).err();
        assert_eq!(
            refused.as_ref().map(crate::xmi::ReadError::template),
            Some("SACM-SEC-003/kept-content")
        );
        assert_eq!(budget.kept(), 342);
        // The sum, not each part, is checked: one more byte of namespace
        // text with the element passes a limit its parts each stay within.
        let budget = super::Budget::new(text, &Limits::default().with_max_input_bytes(340));
        let refused = budget.keep_content(1, 1, 5, 0).err();
        assert_eq!(
            refused.as_ref().map(crate::xmi::ReadError::template),
            Some("SACM-SEC-003/kept-content")
        );
        assert_eq!(budget.kept(), 341);
    }

    /// A document the tolerant write refuses has no written form to check,
    /// and a breach for no element, or for one not recorded, is located at
    /// the document element (LIB-COMPAT-024).
    #[test]
    fn the_written_form_check_passes_what_the_writer_refuses_and_falls_back_to_the_document() {
        use super::{Places, check_written};
        use crate::model::{Document, ElementId};
        let none = Limits::default()
            .with_max_depth(0)
            .with_max_namespace_bindings(0)
            .with_max_attributes(0);
        // No root: the tolerant write refuses it (`WriteError::NoRoot`).
        assert!(check_written("<a/>", &Document::new(), &Places::new(0), &none).is_ok());
        let mut places = Places::new(3);
        places.push(ElementId::new("e"), 7);
        assert_eq!(places.offset(Some(&ElementId::new("e"))), 7);
        assert_eq!(places.offset(Some(&ElementId::new("f"))), 3);
        assert_eq!(places.offset(None), 3);
    }

    /// A preserved child written in its holder's scope is located at the
    /// holder's start tag, whether it is placed before a typed child or
    /// written after the last, as the holder closes before a sibling
    /// (LIB-COMPAT-024). `r1`, which a proxy moves into `r0`, is written
    /// under `r0`'s binding of `v0`, so its `foo` has 4 bindings in scope.
    #[test]
    fn a_preserved_child_written_for_its_holder_is_located_at_the_holder() {
        use crate::xmi::{Limit, Mode, ReadError, ReadOptions, read};
        let h = "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                 xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"";
        let r0 = "<sacm:AssuranceCasePackage xmi:id=\"r0\" xmlns:v0=\"urn:v0\" v0:a=\"1\">\
                  <assuranceCasePackage xmi:idref=\"r1\"/>";
        let r1 = "<sacm:AssuranceCasePackage xmi:id=\"r1\"><foo xmlns:w=\"urn:w\"/>";
        let end = "</sacm:AssuranceCasePackage>";
        let child = "<assuranceCasePackage xmi:id=\"r2\"/>";
        let inputs = [
            // `foo` placed before the typed child `r2`.
            format!("<xmi:XMI {h}>{r0}{end}{r1}{child}{end}</xmi:XMI>"),
            // `foo` written as `r1` closes, before its sibling `r2`.
            format!("<xmi:XMI {h}>{r0}{child}{end}{r1}{end}</xmi:XMI>"),
        ];
        let three = Limits::default().with_max_namespace_bindings(3);
        let options = ReadOptions::default()
            .with_mode(Mode::Tolerant)
            .with_limits(three);
        for input in &inputs {
            let column = input.find(r1).and_then(|at| u32::try_from(at + 1).ok());
            let refused = read(input.as_bytes(), &options).err();
            let found = refused.as_ref().map(|error| {
                let limit = match error {
                    ReadError::LimitExceeded { limit, max, .. } => Some((*limit, *max)),
                    _ => None,
                };
                let at = error.location().map(|at| (at.line(), at.column()));
                (limit, error.template(), at)
            });
            assert_eq!(
                found,
                Some((
                    Some((Limit::NamespaceBindings, 3)),
                    "SACM-SEC-003/namespace-bindings",
                    column.map(|column| (1, column))
                )),
                "LIB-COMPAT-024: {input}"
            );
            let four = options
                .clone()
                .with_limits(three.with_max_namespace_bindings(4));
            assert!(
                read(input.as_bytes(), &four).is_ok(),
                "LIB-COMPAT-024: {input}"
            );
        }
    }

    #[test]
    fn a_node_limit_of_u32_max_or_more_is_the_parsers_capacity() {
        let at = |nodes: u64| Limits::default().with_max_nodes(nodes);
        let below = u64::from(u32::MAX) - 1;
        assert!(at(below).bounds_the_parser());
        assert_eq!(at(below).parser_nodes(), u32::MAX - 1);
        assert!(!at(u64::from(u32::MAX)).bounds_the_parser());
        assert!(!at(u64::MAX).bounds_the_parser());
        assert_eq!(at(u64::MAX).parser_nodes(), u32::MAX);
    }
}
