use wesley_zod::{
    ContractDefinition, ContractField, ContractSchema as Shape, FieldPresence, LengthBounds,
    ObjectClosure, emit_contract_document_zod, emit_contract_document_zod_with_types,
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

#[test]
fn one_guarded_path_does_not_hide_a_same_value_loop() {
    let array = Shape::Array {
        element: &Shape::Reference("Value"),
        bounds: LengthBounds::default(),
    };
    let branches = [array, Shape::Reference("Value")];
    let definitions = [ContractDefinition {
        name: "Value",
        schema: Shape::AnyOf(&branches),
    }];
    let result = emit_contract_document_zod_with_types(
        "Root",
        &Shape::Reference("Value"),
        &definitions,
        None,
        "./types.js",
    );
    assert!(
        result.as_ref().is_err_and(|error| error
            .to_string()
            .contains("without consuming an object field or array element")),
        "{result:?}"
    );
}

#[test]
fn nullable_recursive_alias_preserves_the_field_diagnostic() {
    let array = Shape::Array {
        element: &Shape::Reference("Alias"),
        bounds: LengthBounds::default(),
    };
    let definitions = [
        ContractDefinition {
            name: "List",
            schema: Shape::Nullable(&array),
        },
        ContractDefinition {
            name: "Alias",
            schema: Shape::Reference("List"),
        },
    ];
    let fields = [ContractField {
        name: "data",
        schema: Shape::Reference("Alias"),
        presence: FieldPresence::Required,
        nullable: false,
    }];
    let shape = Shape::Object {
        fields: &fields,
        closure: ObjectClosure::Closed,
    };
    let result =
        emit_contract_document_zod_with_types("Root", &shape, &definitions, None, "./types.js");
    assert!(
        result.as_ref().is_err_and(|error| error
            .to_string()
            .contains("Use the nullable setting on field \"data\"")),
        "{result:?}"
    );
}
