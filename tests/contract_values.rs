use wesley_zod::{
    ContractLiteral, ContractSchema, LengthBounds, NumberBounds, NumberKind, emit_contract_zod,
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
    ] {
        let error = emit_contract_zod("Invalid", &schema).expect_err("invalid contract refused");
        assert!(error.to_string().contains(expected), "{error}");
    }
}
