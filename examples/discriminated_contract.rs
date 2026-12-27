use std::io::{self, Write};

use wesley_zod::{
    ContractField, ContractLiteral, ContractSchema as Shape, FieldPresence, LengthBounds,
    NumberBounds, NumberKind, ObjectClosure, emit_contract_zod,
};

const fn required<'a>(name: &'a str, schema: Shape<'a>) -> ContractField<'a> {
    ContractField {
        name,
        schema,
        presence: FieldPresence::Required,
        nullable: false,
    }
}

const fn closed<'a>(fields: &'a [ContractField<'a>]) -> Shape<'a> {
    Shape::Object {
        fields,
        closure: ObjectClosure::Closed,
    }
}

const fn described<'a>(shape: &'a Shape<'a>, text: &'a str) -> Shape<'a> {
    Shape::Described { shape, text }
}

const fn literal(value: &str) -> Shape<'_> {
    Shape::Literal(ContractLiteral::String(value))
}

const LENGTH: Shape<'static> = Shape::Number {
    kind: NumberKind::Number,
    bounds: NumberBounds {
        minimum: Some(0.5),
        maximum: Some(6.0),
    },
};
const CIRCLE: Shape<'static> = closed(&[
    required("kind", literal("circle")),
    required("radius", described(&LENGTH, "From the center to the edge")),
]);
const SQUARE: Shape<'static> = closed(&[
    required("kind", literal("square")),
    required("side", LENGTH),
    ContractField {
        presence: FieldPresence::Optional,
        nullable: true,
        ..required("note", described(&Shape::String, "Text on the square"))
    },
]);
const DRAWING: Shape<'static> = closed(&[required(
    "shapes",
    described(
        &Shape::Array {
            element: &Shape::Discriminated {
                key: "kind",
                members: &[described(&CIRCLE, "A round shape"), SQUARE],
            },
            bounds: LengthBounds {
                minimum: Some(1),
                maximum: Some(3),
            },
        },
        "Drawn in this order",
    ),
)]);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    io::stdout()
        .lock()
        .write_all(emit_contract_zod("Drawing", &DRAWING)?.as_bytes())?;
    Ok(())
}
