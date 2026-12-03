use std::io::{self, Write};

use wesley_zod::{
    ContractDefinition, ContractField, ContractLiteral, ContractSchema as Shape, FieldPresence,
    LengthBounds, ObjectClosure, emit_contract_document_zod_with_types,
};

const fn required(name: &'static str, schema: Shape<'static>) -> ContractField<'static> {
    ContractField {
        name,
        schema,
        presence: FieldPresence::Required,
        nullable: false,
    }
}

const fn closed(fields: &'static [ContractField<'static>]) -> Shape<'static> {
    Shape::Object {
        fields,
        closure: ObjectClosure::Closed,
    }
}

const fn literal(value: &'static str) -> Shape<'static> {
    Shape::Literal(ContractLiteral::String(value))
}

const fn list(element: &'static Shape<'static>) -> Shape<'static> {
    Shape::Array {
        element,
        bounds: LengthBounds {
            minimum: None,
            maximum: None,
        },
    }
}

const MAPPING: Shape<'static> = closed(&[
    required("kind", literal("mapping")),
    required("entries", list(&Shape::Reference("Entry"))),
]);
const SEQUENCE: Shape<'static> = closed(&[
    required("kind", literal("sequence")),
    required("items", list(&Shape::Reference("Value"))),
]);
const ENTRY: ContractDefinition<'static> = ContractDefinition {
    name: "Entry",
    schema: closed(&[
        required("key", Shape::String),
        required("value", Shape::Reference("Value")),
    ]),
};
const STRING_VALUE: Shape<'static> = closed(&[
    required("kind", literal("value")),
    required("value", Shape::String),
]);
const UNRESTRICTED_VALUE: Shape<'static> = closed(&[
    required("kind", literal("value")),
    ContractField {
        nullable: true,
        ..required("value", Shape::Reference("Unrestricted"))
    },
]);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let unrestricted = std::env::args().nth(1).as_deref() == Some("unrestricted");
    let shapes = [
        if unrestricted {
            UNRESTRICTED_VALUE
        } else {
            STRING_VALUE
        },
        MAPPING,
        SEQUENCE,
    ];
    let mut definitions = vec![
        ContractDefinition {
            name: "Value",
            schema: Shape::OneOf(&shapes),
        },
        ENTRY,
    ];
    if unrestricted {
        definitions.push(ContractDefinition {
            name: "Unrestricted",
            schema: Shape::Unknown,
        });
    }
    let types = if unrestricted {
        "./recursive-unrestricted.types.js"
    } else {
        "./recursive-contract.types.js"
    };
    let output = emit_contract_document_zod_with_types(
        "ConfigValue",
        &Shape::Reference("Value"),
        &definitions,
        None,
        types,
    )?;
    let mut stdout = io::stdout().lock();
    stdout.write_all(output.as_bytes())?;
    stdout.flush()?;
    Ok(())
}
