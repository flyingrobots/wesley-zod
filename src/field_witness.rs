//! Bounded witnesses for interface field expansion and cycle detection.

#![allow(clippy::expect_used, reason = "test fixtures fail loudly")]

use super::{BTreeSet, Schema};

const DIAMOND: &str = "
interface Entity { id: ID! }
interface Named implements Entity { id: ID!, name: String }
interface Dated implements Entity { id: ID!, date: String }
type Item implements Entity & Named & Dated { id: ID!, name: String!, date: String }
type Query { item: Item }
";

#[test]
fn resolves_shared_ancestors_once_and_preserves_own_overrides() {
    let ir = wesley_core::lower_schema_sdl(DIAMOND).expect("lower small interface fixture");
    let schema = Schema::new(&ir).expect("build schema");
    let item = schema.types.get("Item").expect("find item");
    let fields = schema
        .named_fields(item, &mut BTreeSet::new())
        .expect("resolve item fields");
    assert_eq!(fields.len(), 3);
    assert!(!fields.get("name").expect("find own name").r#type.nullable);
    assert!(
        schema
            .named_fields(item, &mut BTreeSet::new())
            .expect("resolve item again")
            .contains_key("id")
    );
    assert_eq!(
        schema.field_expansions.get(),
        4,
        "each reachable declaration should be expanded exactly once across both reads"
    );
}

#[test]
fn rejects_a_cycle_among_unresolved_interfaces() {
    let mut ir = wesley_core::lower_schema_sdl(DIAMOND).expect("lower small interface fixture");
    ir.types
        .iter_mut()
        .find(|definition| definition.name == "Entity")
        .expect("find root interface")
        .implements
        .push("Dated".to_owned());
    let schema = Schema::new(&ir).expect("build schema");
    let item = schema.types.get("Item").expect("find item");
    let error = schema
        .named_fields(item, &mut BTreeSet::new())
        .expect_err("a cycle must fail");
    assert!(
        error
            .to_string()
            .contains("Cyclic interface implementation")
    );
}
