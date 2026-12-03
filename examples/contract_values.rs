use std::io::{self, Write};

use wesley_zod::{
    ContractField, ContractLiteral, ContractSchema, EmitError, FieldPresence, LengthBounds,
    NumberBounds, NumberKind, ObjectClosure, Pattern, emit_contract_zod,
};

const SHORT_TEXT: ContractSchema<'static> = ContractSchema::Text {
    pattern: None,
    bounds: LengthBounds {
        minimum: Some(1),
        maximum: None,
    },
};

const PATTERNED_COMMIT: ContractSchema<'static> = ContractSchema::StringMatching(Pattern {
    source: "^(?:[0-9a-f]{40}|[0-9a-f]{64})$",
    flags: "u",
});

fn required<'a>(name: &'a str, schema: ContractSchema<'a>) -> ContractField<'a> {
    ContractField {
        name,
        schema,
        presence: FieldPresence::Required,
        nullable: false,
    }
}

fn optional<'a>(name: &'a str, schema: ContractSchema<'a>) -> ContractField<'a> {
    ContractField {
        presence: FieldPresence::Optional,
        ..required(name, schema)
    }
}

fn closed<'a>(fields: &'a [ContractField<'a>]) -> ContractSchema<'a> {
    ContractSchema::Object {
        fields,
        closure: ObjectClosure::Closed,
    }
}

fn config(as_array: bool) -> Result<String, EmitError> {
    let read = [
        required("path", SHORT_TEXT),
        required(
            "line",
            ContractSchema::Number {
                kind: NumberKind::Integer,
                bounds: NumberBounds {
                    minimum: Some(1.0),
                    maximum: None,
                },
            },
        ),
    ];
    let read_schema = closed(&read);
    let mentions = [
        required(
            "status",
            ContractSchema::Enum(&["available", "partial", "unavailable"]),
        ),
        required(
            "files",
            ContractSchema::Array {
                element: &SHORT_TEXT,
                bounds: LengthBounds::default(),
            },
        ),
    ];
    let evidence = [
        required("name", SHORT_TEXT),
        required("kind", ContractSchema::Enum(&["environment", "flag"])),
        required("novelty", ContractSchema::Enum(&["new", "unconfirmed"])),
        required(
            "reads",
            ContractSchema::Array {
                element: &read_schema,
                bounds: LengthBounds {
                    minimum: Some(1),
                    maximum: None,
                },
            },
        ),
        required("mentions", closed(&mentions)),
    ];
    let evidence_schema = closed(&evidence);
    let limitation = [
        required(
            "stage",
            ContractSchema::Enum(&["added", "base", "mentions"]),
        ),
        required("reason", SHORT_TEXT),
        optional("path", SHORT_TEXT),
    ];
    let limitation_schema = closed(&limitation);
    let fields = [
        required("range", SHORT_TEXT),
        ContractField {
            nullable: true,
            ..required("base_commit", PATTERNED_COMMIT)
        },
        ContractField {
            nullable: true,
            ..required("head_commit", PATTERNED_COMMIT)
        },
        required(
            "names",
            ContractSchema::Array {
                element: &evidence_schema,
                bounds: LengthBounds::default(),
            },
        ),
        required(
            "limitations",
            ContractSchema::Array {
                element: &limitation_schema,
                bounds: LengthBounds::default(),
            },
        ),
        optional("markdown", ContractSchema::String),
    ];
    let schema = closed(&fields);
    if as_array {
        emit_contract_zod(
            "ConfigList",
            &ContractSchema::Array {
                element: &schema,
                bounds: LengthBounds {
                    minimum: None,
                    maximum: Some(1),
                },
            },
        )
    } else {
        emit_contract_zod("ConfigurationNames", &schema)
    }
}

fn controls() -> Result<String, EmitError> {
    let nullable_boolean = ContractSchema::Nullable(&ContractSchema::Boolean);
    let fields = [
        required("enabled", ContractSchema::Boolean),
        required(
            "mode",
            ContractSchema::Literal(ContractLiteral::String("clean")),
        ),
        required(
            "exact",
            ContractSchema::Literal(ContractLiteral::Number(-65536.0)),
        ),
        required(
            "stable",
            ContractSchema::Literal(ContractLiteral::Boolean(false)),
        ),
        required(
            "text",
            ContractSchema::Text {
                pattern: Some(Pattern {
                    source: "(?:🧳|é)",
                    flags: "iu",
                }),
                bounds: LengthBounds {
                    minimum: Some(2),
                    maximum: Some(2),
                },
            },
        ),
        required(
            "share",
            ContractSchema::Number {
                kind: NumberKind::Number,
                bounds: NumberBounds {
                    minimum: Some(-0.25),
                    maximum: Some(1.5),
                },
            },
        ),
        required(
            "items",
            ContractSchema::Array {
                element: &nullable_boolean,
                bounds: LengthBounds {
                    minimum: Some(1),
                    maximum: Some(2),
                },
            },
        ),
    ];
    emit_contract_zod("ValueControls", &closed(&fields))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = match std::env::args().nth(1).as_deref() {
        Some("controls") => controls()?,
        Some("array") => config(true)?,
        _ => config(false)?,
    };
    let mut stdout = io::stdout().lock();
    stdout.write_all(output.as_bytes())?;
    stdout.flush()?;
    Ok(())
}
