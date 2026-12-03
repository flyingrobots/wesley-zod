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

const DEFINITIONS: [ContractDefinition<'static>; 2] = [
    ContractDefinition {
        name: "Value",
        schema: Shape::OneOf(&[
            closed(&[
                required("kind", literal("value")),
                required("value", Shape::String),
            ]),
            closed(&[
                required("kind", literal("mapping")),
                required("entries", list(&Shape::Reference("Entry"))),
            ]),
            closed(&[
                required("kind", literal("sequence")),
                required("items", list(&Shape::Reference("Value"))),
            ]),
        ]),
    },
    ContractDefinition {
        name: "Entry",
        schema: closed(&[
            required("key", Shape::String),
            required("value", Shape::Reference("Value")),
        ]),
    },
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = emit_contract_document_zod_with_types(
        "ConfigValue",
        &Shape::Reference("Value"),
        &DEFINITIONS,
        None,
        "./recursive-contract.types.js",
    )?;
    let mut stdout = io::stdout().lock();
    stdout.write_all(output.as_bytes())?;
    stdout.flush()?;
    Ok(())
}
