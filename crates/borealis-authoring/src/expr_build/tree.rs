//! The All of / Any of / None of tree the three boolean builders share (spec 6.3), and its exact mapping to
//! `borealis_content::expr::BoolExpr`.

use borealis_content::expr::{BoolExpr, WrittenExpr};
use serde::{Deserialize, Serialize};

/// How a group joins its items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GroupMode {
    /// Every item holds (`a&&b`).
    All,
    /// At least one item holds (`a||b`).
    Any,
    /// No item holds (`!(a||b)`; one item: `!a`).
    None,
}

/// One node of a builder tree: a row (a chip) or a group of nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "node", rename_all = "camelCase")]
pub enum Node<R> {
    /// One row.
    Row {
        /// The row.
        row: R,
    },
    /// A group.
    Group {
        /// How the items join.
        mode: GroupMode,
        /// The items; an empty group writes nothing.
        items: Vec<Node<R>>,
    },
}

impl<R> Node<R> {
    /// A row node.
    #[must_use]
    pub fn row(row: R) -> Self {
        Self::Row { row }
    }

    /// A group node.
    #[must_use]
    pub fn group(mode: GroupMode, items: Vec<Self>) -> Self {
        Self::Group { mode, items }
    }

    /// The empty tree (no condition).
    #[must_use]
    pub fn empty() -> Self {
        Self::group(GroupMode::All, Vec::new())
    }

    /// True when the tree writes nothing (no rows anywhere).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Row { .. } => false,
            Self::Group { items, .. } => items.iter().all(Self::is_empty),
        }
    }

    /// Every row with its path (`items.0.items.2`), left to right.
    #[must_use]
    pub fn rows(&self) -> Vec<(String, &R)> {
        let mut out = Vec::new();
        self.collect_rows(String::new(), &mut out);
        out
    }

    fn collect_rows<'a>(&'a self, path: String, out: &mut Vec<(String, &'a R)>) {
        match self {
            Self::Row { row } => out.push((path, row)),
            Self::Group { items, .. } => {
                for (i, item) in items.iter().enumerate() {
                    let p = if path.is_empty() {
                        format!("items.{i}")
                    } else {
                        format!("{path}.items.{i}")
                    };
                    item.collect_rows(p, out);
                }
            }
        }
    }

    /// The expression tree this node means; `None` for a tree without rows. Single-item groups disappear (`All` and
    /// `Any` of one item are the item), so the result is exactly what the content parser builds from the text.
    pub(crate) fn to_bool<L>(&self, leaf: &dyn Fn(&R) -> BoolExpr<L>) -> Option<BoolExpr<L>> {
        match self {
            Self::Row { row } => Some(leaf(row)),
            Self::Group { mode, items } => {
                let mut parts: Vec<BoolExpr<L>> =
                    items.iter().filter_map(|i| i.to_bool(leaf)).collect();
                if parts.is_empty() {
                    return None;
                }
                Some(match mode {
                    GroupMode::All => BoolExpr::and(parts),
                    GroupMode::Any => BoolExpr::or(parts),
                    GroupMode::None if parts.len() == 1 => BoolExpr::Not(Box::new(parts.remove(0))),
                    GroupMode::None => BoolExpr::Not(Box::new(BoolExpr::or(parts))),
                })
            }
        }
    }

    /// The builder tree of a parsed expression. `negated` turns `!leaf` into one row when the language has a row
    /// for it (`!ID_X` is "Doesn't have X").
    pub(crate) fn from_bool<L>(
        expr: &BoolExpr<L>,
        leaf: &dyn Fn(&L) -> R,
        negated: &dyn Fn(&L) -> Option<R>,
    ) -> Self {
        let all = |items: &[BoolExpr<L>], mode| {
            Self::group(
                mode,
                items
                    .iter()
                    .map(|e| Self::from_bool(e, leaf, negated))
                    .collect(),
            )
        };
        match expr {
            BoolExpr::Leaf(l) => Self::row(leaf(l)),
            BoolExpr::And(items) => all(items, GroupMode::All),
            BoolExpr::Or(items) => all(items, GroupMode::Any),
            BoolExpr::Not(inner) => match inner.as_ref() {
                BoolExpr::Leaf(l) => negated(l).map_or_else(
                    || Self::group(GroupMode::None, vec![Self::row(leaf(l))]),
                    Self::row,
                ),
                BoolExpr::Or(items) => all(items, GroupMode::None),
                other => Self::group(GroupMode::None, vec![Self::from_bool(other, leaf, negated)]),
            },
        }
    }

    /// [`Node::from_bool`] for a whole expression: the root is always a group, so the creator always shows an
    /// All of / Any of / None of heading.
    pub(crate) fn root_from_bool<L>(
        expr: Option<&BoolExpr<L>>,
        leaf: &dyn Fn(&L) -> R,
        negated: &dyn Fn(&L) -> Option<R>,
    ) -> Self {
        match expr.map(|e| Self::from_bool(e, leaf, negated)) {
            None => Self::empty(),
            Some(row @ Self::Row { .. }) => Self::group(GroupMode::All, vec![row]),
            Some(group) => group,
        }
    }
}

impl<R> Node<R> {
    /// The builder tree of an expression as written ([`Node::write`] writes it back): every pair of parentheses is a
    /// group, so a group of one item survives the text (`(Small)` is an Any of group of one test, the mode "Add
    /// group" starts with; an All of group of one writes the same text). `negated` as for [`Node::from_bool`].
    pub(crate) fn from_written<L>(
        expr: &WrittenExpr<L>,
        leaf: &dyn Fn(&L) -> R,
        negated: &dyn Fn(&L) -> Option<R>,
    ) -> Self {
        let all = |items: &[WrittenExpr<L>], mode| {
            Self::group(
                mode,
                items
                    .iter()
                    .map(|e| Self::from_written(e, leaf, negated))
                    .collect(),
            )
        };
        match expr {
            WrittenExpr::Leaf(l) => Self::row(leaf(l)),
            WrittenExpr::And(items) => all(items, GroupMode::All),
            WrittenExpr::Or(items) => all(items, GroupMode::Any),
            WrittenExpr::Paren(inner) => match inner.as_ref() {
                WrittenExpr::And(_) | WrittenExpr::Or(_) => {
                    Self::from_written(inner, leaf, negated)
                }
                one => Self::group(GroupMode::Any, vec![Self::from_written(one, leaf, negated)]),
            },
            WrittenExpr::Not(inner) => match inner.as_ref() {
                WrittenExpr::Leaf(l) => negated(l).map_or_else(
                    || Self::group(GroupMode::None, vec![Self::row(leaf(l))]),
                    Self::row,
                ),
                WrittenExpr::Paren(p) => match p.as_ref() {
                    WrittenExpr::Or(items) => all(items, GroupMode::None),
                    one => Self::group(
                        GroupMode::None,
                        vec![Self::from_written(one, leaf, negated)],
                    ),
                },
                one => Self::group(
                    GroupMode::None,
                    vec![Self::from_written(one, leaf, negated)],
                ),
            },
        }
    }

    /// [`Node::from_written`] for a whole expression. The root is always an All of or Any of group: a text written
    /// in one pair of parentheses, or negated as a whole, is the one item of an All of root (else a lone None of
    /// group would come back as the root, and a test added at the top would land inside it, negated).
    pub(crate) fn root_from_written<L>(
        expr: Option<&WrittenExpr<L>>,
        leaf: &dyn Fn(&L) -> R,
        negated: &dyn Fn(&L) -> Option<R>,
    ) -> Self {
        let Some(expr) = expr else {
            return Self::empty();
        };
        match (expr, Self::from_written(expr, leaf, negated)) {
            (_, row @ Self::Row { .. }) => Self::group(GroupMode::All, vec![row]),
            (WrittenExpr::Paren(_) | WrittenExpr::Not(_), one) => {
                Self::group(GroupMode::All, vec![one])
            }
            (_, group) => group,
        }
    }

    /// The tree's text, every group below the root in parentheses so [`Node::root_from_written`] reads the same
    /// groups back: `,` or `&&` (`and_sep`) joins All of, `||` or `|` (`or_sep`) Any of; None of is `!x` for one test
    /// and `!(a||b)` otherwise. Groups without rows write nothing; `None` when the whole tree writes nothing.
    pub(crate) fn write(
        &self,
        leaf: &dyn Fn(&R) -> String,
        and_sep: &str,
        or_sep: &str,
    ) -> Option<String> {
        self.write_part(leaf, and_sep, or_sep, true)
    }

    fn write_part(
        &self,
        leaf: &dyn Fn(&R) -> String,
        and_sep: &str,
        or_sep: &str,
        root: bool,
    ) -> Option<String> {
        let (mode, items) = match self {
            Self::Row { row } => return Some(leaf(row)),
            Self::Group { mode, items } => (mode, items),
        };
        let kept: Vec<&Self> = items.iter().filter(|i| !i.is_empty()).collect();
        let parts: Vec<String> = kept
            .iter()
            .filter_map(|i| i.write_part(leaf, and_sep, or_sep, false))
            .collect();
        if parts.is_empty() {
            return None;
        }
        Some(match mode {
            GroupMode::None if matches!(kept.as_slice(), [Self::Row { .. }]) => {
                format!("!{}", parts[0])
            }
            GroupMode::None => format!("!({})", parts.join(or_sep)),
            GroupMode::All if root => parts.join(and_sep),
            GroupMode::Any if root => parts.join(or_sep),
            GroupMode::All => format!("({})", parts.join(and_sep)),
            GroupMode::Any => format!("({})", parts.join(or_sep)),
        })
    }
}
