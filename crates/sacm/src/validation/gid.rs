//! Rules about `gid`s (formal/23-05-08 §8.2).

use std::collections::BTreeMap;

use super::Findings;
use crate::diagnostic::template::ID_003_DUPLICATE_GID;
use crate::diagnostic::{Argument, Diagnostic, Severity, Specification};
use crate::model::SacmElement;

/// SACM23-VAL-002: each non-empty `gid` that two or more elements hold, of
/// any kind, is one SACM-ID-003 Error, because §8.2 gives `gid` as "a unique
/// identifier that is unique within the scope of the model instance" (D-SEV).
/// It affects every holder in document order. An absent or empty gid is not
/// compared, and values compare exactly (D-GID-EMPTY).
///
/// The rule needs the whole document: it collects each element's gid during
/// the walk ([`collect`](Self::collect)) and reports after it
/// ([`report`](Self::report)).
#[derive(Debug, Default)]
pub(super) struct DuplicateGid<'a> {
    /// The holders of each non-empty gid, ordered by value, so the findings
    /// come out the same every time; each value's holders in document order.
    holders: BTreeMap<&'a str, Vec<SacmElement<'a>>>,
}

impl<'a> DuplicateGid<'a> {
    /// Notes the gid of `element`, the next element of the walk, if it has a
    /// non-empty one.
    pub(super) fn collect(&mut self, element: SacmElement<'a>) {
        if let Some(gid) = element.gid().filter(|gid| !gid.is_empty()) {
            self.holders.entry(gid).or_default().push(element);
        }
    }

    /// Adds one finding per gid two or more of the collected elements hold.
    pub(super) fn report(self, found: &mut Findings) {
        for (gid, elements) in self.holders {
            if elements.len() < 2 {
                continue;
            }
            found.add(|| {
                let listed: Vec<String> = elements
                    .iter()
                    .map(|element| format!("{} {:?}", element.kind().name(), element.id().as_str()))
                    .collect();
                let arguments = vec![
                    Argument::count_of("count", elements.len()),
                    Argument::text("gid", gid),
                    Argument::text("elements", listed.join(", ")),
                ];
                Diagnostic::emit(
                    &ID_003_DUPLICATE_GID,
                    Severity::Error,
                    "SACM23-VAL-002",
                    arguments,
                )
                .set_clause(Specification::Sacm23, "8.2")
                .set_affected(elements.iter().map(|element| element.id().clone()))
            });
        }
    }
}
