use wesley_zod::{
    ContractField, ContractLiteral, ContractSchema, FieldPresence, LengthBounds, NumberBounds,
    NumberKind, ObjectClosure, Pattern, emit_contract_zod,
};

#[test]
fn invalid_constraints_name_the_rejected_rule() {
    for (schema, expected) in [
        (ContractSchema::Enum(&[]), "enum must contain"),
        (
            ContractSchema::Enum(&["same", "same"]),
            "duplicate enum value",
        ),
        (
            ContractSchema::Literal(ContractLiteral::Number(f64::INFINITY)),
            "numeric literal must be finite",
        ),
        (
            ContractSchema::Number {
                kind: NumberKind::Integer,
                bounds: NumberBounds {
                    minimum: Some(f64::NAN),
                    maximum: None,
                },
            },
            "number bounds must be finite",
        ),
        (
            ContractSchema::Number {
                kind: NumberKind::Number,
                bounds: NumberBounds {
                    minimum: Some(2.0),
                    maximum: Some(1.0),
                },
            },
            "number minimum exceeds maximum",
        ),
        (
            ContractSchema::Text {
                pattern: None,
                bounds: LengthBounds {
                    minimum: Some(2),
                    maximum: Some(1),
                },
            },
            "text minimum length exceeds maximum",
        ),
        (
            ContractSchema::Text {
                pattern: Some(Pattern {
                    source: "[",
                    flags: "u",
                }),
                bounds: LengthBounds::default(),
            },
            "Invalid ECMAScript text pattern",
        ),
        (
            ContractSchema::Text {
                pattern: Some(Pattern {
                    source: "abc",
                    flags: "gg",
                }),
                bounds: LengthBounds::default(),
            },
            "Invalid ECMAScript text pattern",
        ),
        (
            ContractSchema::Array {
                element: &ContractSchema::String,
                bounds: LengthBounds {
                    minimum: Some(2),
                    maximum: Some(1),
                },
            },
            "array minimum length exceeds maximum",
        ),
        (
            ContractSchema::Object {
                fields: &[ContractField {
                    name: "status",
                    schema: ContractSchema::Nullable(&ContractSchema::String),
                    presence: FieldPresence::Required,
                    nullable: false,
                }],
                closure: ObjectClosure::Closed,
            },
            "Use the nullable setting on field \"status\"",
        ),
    ] {
        let result = emit_contract_zod("Invalid", &schema);
        assert!(
            result
                .as_ref()
                .is_err_and(|error| error.to_string().contains(expected)),
            "{result:?}"
        );
    }
}

#[test]
fn accepts_constructor_pattern_values_without_literal_delimiters() {
    for source in ["", "/", "\n", r"\p{Letter}"] {
        let schema = ContractSchema::Text {
            pattern: Some(Pattern { source, flags: "u" }),
            bounds: LengthBounds::default(),
        };
        assert!(emit_contract_zod("Valid", &schema).is_ok(), "{source:?}");
    }
}
