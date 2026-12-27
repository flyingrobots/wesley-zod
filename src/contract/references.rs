use std::collections::{BTreeMap, BTreeSet};

use super::{ContractPredicate, ContractSchema};
use crate::{EmitError, graphql_name, invalid};

type Edges<'a> = BTreeMap<&'a str, BTreeSet<&'a str>>;

pub(super) struct ReferencePlan<'a> {
    pub(super) recursive: BTreeSet<&'a str>,
    pub(super) facts: BTreeMap<&'a str, ReferenceFacts>,
}

pub(super) struct ReferenceFacts {
    accepts_null: bool,
    unrestricted: bool,
}

pub(super) fn plan<'a>(
    definitions: &BTreeMap<&'a str, ContractSchema<'a>>,
) -> Result<ReferencePlan<'a>, EmitError> {
    let mut all = BTreeMap::new();
    let mut same_value = BTreeMap::new();
    for (&name, schema) in definitions {
        let mut refs = BTreeMap::new();
        schema_refs(schema, false, &mut refs);
        for &reference in refs.keys() {
            if !graphql_name(reference) {
                return Err(invalid(format!("Invalid contract reference {reference:?}")));
            }
            if !definitions.contains_key(reference) {
                return Err(invalid(format!("Unknown contract reference {reference:?}")));
            }
        }
        same_value.insert(
            name,
            refs.iter()
                .filter_map(|(&name, &guarded)| (!guarded).then_some(name))
                .collect(),
        );
        all.insert(name, refs.into_keys().collect());
    }

    let mut facts = BTreeMap::new();
    let mut active = BTreeSet::new();
    for &name in definitions.keys() {
        resolve_facts(name, &same_value, definitions, &mut active, &mut facts)?;
    }
    Ok(ReferencePlan {
        recursive: recursive_names(&all),
        facts,
    })
}

fn schema_refs<'a>(schema: &ContractSchema<'a>, guarded: bool, refs: &mut BTreeMap<&'a str, bool>) {
    match schema {
        ContractSchema::Reference(name) => {
            // A same-value edge takes precedence if both paths reach this name.
            refs.entry(name)
                .and_modify(|all_guarded| *all_guarded &= guarded)
                .or_insert(guarded);
        }
        ContractSchema::Nullable(inner) | ContractSchema::Described { shape: inner, .. } => {
            schema_refs(inner, guarded, refs);
        }
        ContractSchema::Array { element, .. } | ContractSchema::UniqueArray { element, .. } => {
            schema_refs(element, true, refs);
        }
        ContractSchema::Object { fields, .. } => {
            for field in *fields {
                schema_refs(&field.schema, true, refs);
            }
        }
        ContractSchema::AnyOf(items)
        | ContractSchema::OneOf(items)
        | ContractSchema::AllOf(items)
        | ContractSchema::Discriminated { members: items, .. } => {
            for item in *items {
                schema_refs(item, guarded, refs);
            }
        }
        ContractSchema::Constrained { shape, predicate } => {
            schema_refs(shape, guarded, refs);
            predicate_refs(predicate, guarded, refs);
        }
        _ => {}
    }
}

fn predicate_refs<'a>(
    predicate: &ContractPredicate<'a>,
    guarded: bool,
    refs: &mut BTreeMap<&'a str, bool>,
) {
    match predicate {
        ContractPredicate::Schema(schema) => schema_refs(schema, guarded, refs),
        ContractPredicate::Field { schema, .. } => schema_refs(schema, true, refs),
        ContractPredicate::Not(rule) => predicate_refs(rule, guarded, refs),
        ContractPredicate::All(rules)
        | ContractPredicate::Any(rules)
        | ContractPredicate::One(rules) => {
            for rule in *rules {
                predicate_refs(rule, guarded, refs);
            }
        }
        ContractPredicate::If {
            condition,
            then,
            otherwise,
        } => {
            predicate_refs(condition, guarded, refs);
            predicate_refs(then, guarded, refs);
            if let Some(rule) = otherwise {
                predicate_refs(rule, guarded, refs);
            }
        }
        ContractPredicate::Present(_) | ContractPredicate::Absent(_) => {}
    }
}

fn resolve_facts<'a>(
    name: &'a str,
    same_value: &Edges<'a>,
    definitions: &BTreeMap<&'a str, ContractSchema<'a>>,
    active: &mut BTreeSet<&'a str>,
    known: &mut BTreeMap<&'a str, ReferenceFacts>,
) -> Result<(), EmitError> {
    if known.contains_key(name) {
        return Ok(());
    }
    if !active.insert(name) {
        return Err(invalid(format!(
            "Recursive contract reference {name:?} without consuming an object field or array element"
        )));
    }
    if let Some(edges) = same_value.get(name) {
        for &target in edges {
            resolve_facts(target, same_value, definitions, active, known)?;
        }
    }
    let schema = definitions
        .get(name)
        .ok_or_else(|| invalid(format!("Unknown contract reference {name:?}")))?;
    let facts = ReferenceFacts {
        accepts_null: accepts_null(schema, known),
        unrestricted: is_unrestricted(schema, known),
    };
    known.insert(name, facts);
    active.remove(name);
    Ok(())
}

pub(super) fn is_unrestricted(
    schema: &ContractSchema<'_>,
    known: &BTreeMap<&str, ReferenceFacts>,
) -> bool {
    match schema {
        ContractSchema::Unknown => true,
        ContractSchema::Described { shape, .. } => is_unrestricted(shape, known),
        ContractSchema::Reference(name) => known.get(name).is_some_and(|facts| facts.unrestricted),
        _ => false,
    }
}

pub(super) fn accepts_null(
    schema: &ContractSchema<'_>,
    known: &BTreeMap<&str, ReferenceFacts>,
) -> bool {
    match schema {
        ContractSchema::Unknown | ContractSchema::Nullable(_) => true,
        ContractSchema::Described { shape, .. } => accepts_null(shape, known),
        ContractSchema::Reference(name) => known.get(name).is_some_and(|facts| facts.accepts_null),
        ContractSchema::AnyOf(items) => items.iter().any(|item| accepts_null(item, known)),
        ContractSchema::OneOf(items) => {
            items
                .iter()
                .filter(|item| accepts_null(item, known))
                .take(2)
                .count()
                == 1
        }
        ContractSchema::AllOf(items) => items.iter().all(|item| accepts_null(item, known)),
        ContractSchema::Constrained { shape, predicate } => {
            accepts_null(shape, known) && predicate_accepts_null(predicate, known)
        }
        _ => false,
    }
}

fn predicate_accepts_null(
    predicate: &ContractPredicate<'_>,
    known: &BTreeMap<&str, ReferenceFacts>,
) -> bool {
    match predicate {
        ContractPredicate::Schema(schema) => accepts_null(schema, known),
        ContractPredicate::All(rules) => {
            rules.iter().all(|rule| predicate_accepts_null(rule, known))
        }
        ContractPredicate::Any(rules) => {
            rules.iter().any(|rule| predicate_accepts_null(rule, known))
        }
        ContractPredicate::One(rules) => {
            rules
                .iter()
                .filter(|rule| predicate_accepts_null(rule, known))
                .take(2)
                .count()
                == 1
        }
        ContractPredicate::Not(rule) => !predicate_accepts_null(rule, known),
        ContractPredicate::If {
            condition,
            then,
            otherwise,
        } => {
            if predicate_accepts_null(condition, known) {
                predicate_accepts_null(then, known)
            } else {
                otherwise.is_none_or(|rule| predicate_accepts_null(rule, known))
            }
        }
        ContractPredicate::Present(_)
        | ContractPredicate::Absent(_)
        | ContractPredicate::Field { .. } => false,
    }
}

/// Visit a graph once in each direction to find the names in recursive components.
fn recursive_names<'a>(all: &Edges<'a>) -> BTreeSet<&'a str> {
    let mut order = Vec::new();
    let mut visited = BTreeSet::new();
    let mut reversed = BTreeMap::<_, BTreeSet<_>>::new();
    for (&name, edges) in all {
        finish(name, all, &mut visited, &mut order);
        for &target in edges {
            reversed.entry(target).or_default().insert(name);
        }
    }

    visited.clear();
    let mut recursive = BTreeSet::new();
    for name in order.into_iter().rev() {
        if visited.contains(name) {
            continue;
        }
        let mut component = Vec::new();
        finish(name, &reversed, &mut visited, &mut component);
        let self_reference = all.get(name).is_some_and(|edges| edges.contains(name));
        if component.len() > 1 || self_reference {
            recursive.extend(component);
        }
    }
    recursive
}

fn finish<'a>(
    name: &'a str,
    graph: &Edges<'a>,
    visited: &mut BTreeSet<&'a str>,
    order: &mut Vec<&'a str>,
) {
    if visited.insert(name) {
        if let Some(edges) = graph.get(name) {
            for &target in edges {
                finish(target, graph, visited, order);
            }
        }
        order.push(name);
    }
}
