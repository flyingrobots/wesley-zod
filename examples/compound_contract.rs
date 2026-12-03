use std::io::{self, Write};

use wesley_zod::{
    ContractDefinition, ContractField, ContractFormat, ContractLiteral, ContractPredicate,
    ContractSchema, FieldPresence, LengthBounds, NumberBounds, NumberKind, ObjectClosure,
    emit_contract_document_zod,
};

use ContractPredicate as Rule;
use ContractSchema as Shape;

const INTEGER: Shape<'static> = Shape::Number {
    kind: NumberKind::Integer,
    bounds: NumberBounds {
        minimum: Some(0.0),
        maximum: None,
    },
};
const TEXT: Shape<'static> = Shape::Text {
    pattern: None,
    bounds: LengthBounds {
        minimum: Some(1),
        maximum: None,
    },
};
const ENABLED: Shape<'static> = Shape::Literal(ContractLiteral::Boolean(true));
const DISABLED: Shape<'static> = Shape::Literal(ContractLiteral::Boolean(false));

const fn field<'a>(name: &'a str, schema: Shape<'a>, presence: FieldPresence) -> ContractField<'a> {
    ContractField {
        name,
        schema,
        presence,
        nullable: false,
    }
}

const fn required<'a>(name: &'a str, schema: Shape<'a>) -> ContractField<'a> {
    field(name, schema, FieldPresence::Required)
}

const fn optional<'a>(name: &'a str, schema: Shape<'a>) -> ContractField<'a> {
    field(name, schema, FieldPresence::Optional)
}

const fn closed<'a>(fields: &'a [ContractField<'a>]) -> Shape<'a> {
    Shape::Object {
        fields,
        closure: ObjectClosure::Closed,
    }
}

const fn literal(value: &str) -> Shape<'_> {
    Shape::Literal(ContractLiteral::String(value))
}

const fn matches<'a>(name: &'a str, schema: &'a Shape<'a>, presence: FieldPresence) -> Rule<'a> {
    Rule::Field {
        name,
        schema,
        presence,
    }
}

const STACK: Shape<'static> = Shape::UniqueArray {
    element: &Shape::Reference("StackEntry"),
    bounds: LengthBounds {
        minimum: Some(1),
        maximum: None,
    },
};
const OVERLAP_FIELDS: [ContractField<'static>; 3] = [
    required("available", Shape::Boolean),
    optional("reason", TEXT),
    optional("stack", STACK),
];
const STACK_RULES: [Rule<'static>; 2] = [
    Rule::If {
        condition: &matches("available", &DISABLED, FieldPresence::Required),
        then: &Rule::All(&[Rule::Present("reason"), Rule::Absent("stack")]),
        otherwise: Some(&Rule::Present("stack")),
    },
    Rule::Not(&Rule::All(&[
        Rule::Present("reason"),
        Rule::Present("stack"),
    ])),
];
const OVERLAP: Shape<'static> = Shape::Constrained {
    shape: &closed(&OVERLAP_FIELDS),
    predicate: &Rule::All(&STACK_RULES),
};
const LEXICAL_FIELDS: [ContractField<'static>; 2] = [
    optional("available", Shape::Boolean),
    optional("files_scanned", INTEGER),
];
const LEXICAL: Shape<'static> = Shape::Constrained {
    shape: &closed(&LEXICAL_FIELDS),
    predicate: &Rule::If {
        condition: &matches("available", &ENABLED, FieldPresence::Required),
        then: &Rule::Present("files_scanned"),
        otherwise: None,
    },
};
const HUNKS: Shape<'static> = Shape::Constrained {
    shape: &closed(&[optional("path", TEXT), optional("lexical", TEXT)]),
    predicate: &Rule::Any(&[Rule::Present("path"), Rule::Present("lexical")]),
};
const REVERT: Shape<'static> = Shape::OneOf(&[
    closed(&[
        required("status", literal("clean")),
        required("commit", TEXT),
    ]),
    closed(&[
        required("status", literal("conflicted")),
        required("files", INTEGER),
    ]),
    closed(&[
        required("status", literal("unavailable")),
        required("reason", TEXT),
    ]),
]);
const DOCUMENT: Shape<'static> = closed(&[
    required("overlap", OVERLAP),
    optional("lexical", LEXICAL),
    required("hunk", HUNKS),
    required("checkpoint", REVERT),
    required("url", Shape::Formatted(ContractFormat::Uri)),
    required("observed_at", Shape::Formatted(ContractFormat::DateTime)),
    required(
        "fingerprints",
        Shape::UniqueArray {
            element: &Shape::AnyOf(&[Shape::String, INTEGER]),
            bounds: LengthBounds {
                minimum: None,
                maximum: None,
            },
        },
    ),
    required(
        "exclusive",
        Shape::OneOf(&[Shape::String, literal("ambiguous")]),
    ),
    required(
        "intersection",
        Shape::AllOf(&[
            Shape::Object {
                fields: &[required("left", INTEGER)],
                closure: ObjectClosure::Open,
            },
            Shape::Object {
                fields: &[required("right", TEXT)],
                closure: ObjectClosure::Open,
            },
        ]),
    ),
    optional(
        "closed_intersection",
        Shape::AllOf(&[
            closed(&[required("left", INTEGER)]),
            closed(&[required("right", TEXT)]),
        ]),
    ),
    optional(
        "gated",
        Shape::Constrained {
            shape: &closed(&[
                optional("enabled", Shape::Boolean),
                optional("message", TEXT),
            ]),
            predicate: &Rule::If {
                condition: &matches("enabled", &ENABLED, FieldPresence::Optional),
                then: &Rule::Present("message"),
                otherwise: None,
            },
        },
    ),
    optional(
        "guard",
        Shape::Constrained {
            shape: &closed(&[optional("left", TEXT), optional("right", TEXT)]),
            predicate: &Rule::One(&[Rule::Present("left"), Rule::Present("right")]),
        },
    ),
    optional(
        "policy",
        Shape::Constrained {
            shape: &Shape::String,
            predicate: &Rule::Not(&Rule::Schema(&literal("blocked"))),
        },
    ),
    optional(
        "exclusive_nullable_branches",
        Shape::OneOf(&[
            Shape::Nullable(&Shape::String),
            Shape::Nullable(&Shape::Boolean),
        ]),
    ),
    optional(
        "deep",
        Shape::UniqueArray {
            element: &Shape::AnyOf(&[
                Shape::Object {
                    fields: &[],
                    closure: ObjectClosure::Open,
                },
                Shape::Array {
                    element: &Shape::Nullable(&Shape::String),
                    bounds: LengthBounds {
                        minimum: None,
                        maximum: None,
                    },
                },
            ]),
            bounds: LengthBounds {
                minimum: None,
                maximum: None,
            },
        },
    ),
]);
const DEFINITIONS: [ContractDefinition<'static>; 2] = [
    ContractDefinition {
        name: "StackEntry",
        schema: closed(&[
            required("kind", Shape::Enum(&["text", "number"])),
            required("payload", Shape::Reference("Payload")),
        ]),
    },
    ContractDefinition {
        name: "Payload",
        schema: Shape::AnyOf(&[Shape::String, INTEGER]),
    },
];

const OPEN_REFERENCE: ContractDefinition<'static> = ContractDefinition {
    name: "OpenRecord",
    schema: Shape::Object {
        fields: &[],
        closure: ObjectClosure::Open,
    },
};

const SHARED_BRANCHES: [ContractDefinition<'static>; 4] = [
    ContractDefinition {
        name: "Format",
        schema: Shape::Formatted(ContractFormat::Uri),
    },
    ContractDefinition {
        name: "Repeated",
        schema: Shape::AllOf(&[Shape::Reference("Format"), Shape::Reference("Format")]),
    },
    ContractDefinition {
        name: "Left",
        schema: Shape::AllOf(&[Shape::Reference("Repeated"), Shape::String]),
    },
    ContractDefinition {
        name: "Right",
        schema: Shape::AllOf(&[Shape::Reference("Repeated"), Shape::String]),
    },
];
const SHARED: Shape<'static> = Shape::AllOf(&[Shape::Reference("Left"), Shape::Reference("Right")]);
const MIXED: Shape<'static> = closed(&[
    required("flattened", SHARED),
    required("standalone", Shape::Reference("Repeated")),
]);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const CHECKER: Option<&str> = Some("./contract-formats.js");
    let output = match std::env::args().nth(1).as_deref() {
        Some("open") => emit_contract_document_zod(
            "OpenContract",
            &Shape::Reference("OpenRecord"),
            &[OPEN_REFERENCE],
            None,
        )?,
        Some("shared") => {
            emit_contract_document_zod("SharedContract", &SHARED, &SHARED_BRANCHES, CHECKER)?
        }
        Some("mixed") => {
            emit_contract_document_zod("MixedContract", &MIXED, &SHARED_BRANCHES, CHECKER)?
        }
        _ => emit_contract_document_zod("CompoundContract", &DOCUMENT, &DEFINITIONS, CHECKER)?,
    };
    let mut stdout = io::stdout().lock();
    stdout.write_all(output.as_bytes())?;
    stdout.flush()?;
    Ok(())
}
