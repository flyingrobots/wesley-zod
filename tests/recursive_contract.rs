use wesley_zod::{
    ContractDefinition, ContractSchema as Shape, LengthBounds, emit_contract_document_zod,
    emit_contract_document_zod_with_types,
};

#[test]
fn a_productive_alternative_does_not_make_an_alias_cycle_safe() {
    let definitions = [
        ContractDefinition {
            name: "First",
            schema: Shape::AnyOf(&[Shape::String, Shape::Reference("Second")]),
        },
        ContractDefinition {
            name: "Second",
            schema: Shape::Reference("First"),
        },
    ];
    let result = emit_contract_document_zod_with_types(
        "Value",
        &Shape::Reference("First"),
        &definitions,
        None,
        "./types.js",
    );
    assert!(
        result.as_ref().is_err_and(|e| e
            .to_string()
            .contains("Recursive contract reference \"First\"")),
        "{result:?}"
    );
}

#[test]
fn guarded_references_require_a_type_module() {
    let definitions = [ContractDefinition {
        name: "List",
        schema: Shape::Array {
            element: &Shape::Reference("List"),
            bounds: LengthBounds::default(),
        },
    }];
    let result = emit_contract_document_zod("Value", &Shape::Reference("List"), &definitions, None);
    assert!(
        result.as_ref().is_err_and(|e| e
            .to_string()
            .contains("Recursive contract requires a type module")),
        "{result:?}"
    );
}

#[test]
fn providing_types_does_not_change_an_acyclic_module() {
    let definitions = [ContractDefinition {
        name: "Text",
        schema: Shape::String,
    }];
    let schema = Shape::Reference("Text");
    let old = emit_contract_document_zod("Value", &schema, &definitions, None);
    let new =
        emit_contract_document_zod_with_types("Value", &schema, &definitions, None, "./types.js");
    assert!(old.is_ok() && new.is_ok(), "{old:?}, {new:?}");
    assert_eq!(old.ok(), new.ok());
}
