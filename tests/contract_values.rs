use wesley_zod::{
    ContractField, ContractLiteral, ContractSchema, FieldPresence, LengthBounds, NumberBounds,
    NumberKind, ObjectClosure, Pattern, ValidatedPattern, emit_contract_zod,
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
fn pattern_validation_uses_the_exact_source_flags_and_diagnostic() {
    let pattern = Pattern {
        source: r"\p{Letter}",
        flags: "ui",
    };
    let checked = ValidatedPattern::new(pattern, |value| {
        assert_eq!(value.source, pattern.source);
        assert_eq!(value.flags, pattern.flags);
        Ok(())
    })
    .and_then(|checked| {
        emit_contract_zod(
            "Valid",
            &ContractSchema::Text {
                pattern: Some(checked),
                bounds: LengthBounds::default(),
            },
        )
    });
    assert!(
        checked
            .as_ref()
            .is_ok_and(|output| output.contains(r#"globalThis.RegExp("\\p{Letter}", "ui")"#)),
        "{checked:?}"
    );

    let refused =
        ValidatedPattern::new(pattern, |_| Err("runtime rejects this pattern".to_owned()));
    assert!(refused.is_err_and(|error| error.to_string().contains("runtime rejects this pattern")));
}
