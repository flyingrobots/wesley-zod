use wesley_zod::{ContractDefinition, ContractFormat, ContractSchema, emit_contract_document_zod};

#[test]
fn rejects_missing_ambiguous_unsupported_or_recursive_references() {
    let cases: [(&str, ContractSchema<'_>, &[ContractDefinition<'_>], &str); 6] = [
        (
            "Valid",
            ContractSchema::Reference("missing"),
            &[],
            "Unknown contract reference \"missing\"",
        ),
        (
            "Valid",
            ContractSchema::Reference("example"),
            &[
                ContractDefinition {
                    name: "example",
                    schema: ContractSchema::String,
                },
                ContractDefinition {
                    name: "example",
                    schema: ContractSchema::Boolean,
                },
            ],
            "Duplicate contract definition \"example\"",
        ),
        (
            "Valid",
            ContractSchema::Reference("https://example.invalid/schema"),
            &[],
            "Invalid contract reference",
        ),
        (
            "Valid",
            ContractSchema::Reference("example"),
            &[ContractDefinition {
                name: "example",
                schema: ContractSchema::Reference("example"),
            }],
            "Recursive contract reference \"example\"",
        ),
        (
            "Valid",
            ContractSchema::Reference("first"),
            &[
                ContractDefinition {
                    name: "first",
                    schema: ContractSchema::Reference("second"),
                },
                ContractDefinition {
                    name: "second",
                    schema: ContractSchema::Reference("first"),
                },
            ],
            "Recursive contract reference \"first\"",
        ),
        (
            "Valid",
            ContractSchema::AllOf(&[ContractSchema::Reference("first")]),
            &[
                ContractDefinition {
                    name: "first",
                    schema: ContractSchema::AllOf(&[
                        ContractSchema::String,
                        ContractSchema::Reference("second"),
                    ]),
                },
                ContractDefinition {
                    name: "second",
                    schema: ContractSchema::Reference("first"),
                },
            ],
            "Recursive contract reference \"first\"",
        ),
    ];
    for (name, schema, definitions, expected) in cases {
        let result = emit_contract_document_zod(name, &schema, definitions, None);
        assert!(
            result
                .as_ref()
                .is_err_and(|error| error.to_string().contains(expected)),
            "{result:?}"
        );
    }
}

#[test]
fn missing_format_checker_and_unknown_mode_are_diagnostics() {
    let unsupported = ContractFormat::try_from("uri-reference");
    assert!(
        unsupported.is_err_and(|error| error.to_string().contains("Unsupported contract format"))
    );
    let missing = emit_contract_document_zod(
        "Valid",
        &ContractSchema::Formatted(ContractFormat::Uri),
        &[],
        None,
    );
    assert!(missing.is_err_and(|error| {
        error
            .to_string()
            .contains("Missing contract format checker module")
    }));
}

#[test]
fn a_reference_cannot_override_field_nullability() {
    let definitions = [ContractDefinition {
        name: "NullableText",
        schema: ContractSchema::Nullable(&ContractSchema::String),
    }];
    let fields = [wesley_zod::ContractField {
        name: "label",
        schema: ContractSchema::Reference("NullableText"),
        presence: wesley_zod::FieldPresence::Required,
        nullable: false,
    }];
    let schema = ContractSchema::Object {
        fields: &fields,
        closure: wesley_zod::ObjectClosure::Closed,
    };
    let result = emit_contract_document_zod("Model", &schema, &definitions, None);
    assert!(
        result.as_ref().is_err_and(|error| error
            .to_string()
            .contains("Use the nullable setting on field \"label\"")),
        "{result:?}"
    );
}

#[test]
fn exclusive_field_schema_checks_exactly_one_nullable_branch() {
    use ContractSchema as Shape;
    let both = [
        Shape::Nullable(&Shape::String),
        Shape::Nullable(&Shape::Boolean),
    ];
    let one = [Shape::Nullable(&Shape::String), Shape::Boolean];
    for (alternatives, valid) in [(&both[..], true), (&one[..], false)] {
        let fields = [wesley_zod::ContractField {
            name: "selected",
            schema: Shape::OneOf(alternatives),
            presence: wesley_zod::FieldPresence::Required,
            nullable: false,
        }];
        let schema = Shape::Object {
            fields: &fields,
            closure: wesley_zod::ObjectClosure::Closed,
        };
        let result = emit_contract_document_zod("Model", &schema, &[], None);
        assert_eq!(result.is_ok(), valid, "{result:?}");
    }
}
