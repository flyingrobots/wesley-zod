use wesley_zod::{ContractDefinition, ContractFormat, ContractSchema, emit_contract_document_zod};

#[test]
fn rejects_missing_ambiguous_unsupported_or_recursive_references() {
    let cases: [(&str, ContractSchema<'_>, &[ContractDefinition<'_>], &str); 5] = [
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
