#![allow(clippy::expect_used, reason = "test code fails loudly")]

use wesley_zod::{
    ContractDefinition, ContractField, ContractLiteral, ContractSchema as Shape, FieldPresence,
    ObjectClosure, emit_contract_document_zod, emit_contract_zod,
};

const fn field<'a>(name: &'a str, schema: Shape<'a>) -> ContractField<'a> {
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

const fn literal(value: &str) -> Shape<'_> {
    Shape::Literal(ContractLiteral::String(value))
}

const CIRCLE: Shape<'static> = closed(&[field("kind", literal("circle"))]);

fn refusal(members: &[Shape<'_>]) -> String {
    let schema = Shape::Discriminated {
        key: "kind",
        members,
    };
    emit_contract_zod("Model", &schema)
        .expect_err("the members cannot be told apart")
        .to_string()
}

#[test]
#[ignore = "flyingrobots/wesley-zod#17 is not implemented"]
fn a_union_without_members_is_refused() {
    assert_eq!(refusal(&[]), "Empty contract discriminated union");
}

#[test]
#[ignore = "flyingrobots/wesley-zod#17 is not implemented"]
fn a_member_that_is_no_object_is_refused() {
    for member in [Shape::String, Shape::Reference("Circle")] {
        assert_eq!(
            refusal(&[CIRCLE, member]),
            "A member of the union on \"kind\" is not an object"
        );
    }
}

#[test]
#[ignore = "flyingrobots/wesley-zod#17 is not implemented"]
fn a_member_without_a_required_literal_is_refused() {
    let optional = ContractField {
        presence: FieldPresence::Optional,
        ..field("kind", literal("square"))
    };
    let nullable = ContractField {
        nullable: true,
        ..field("kind", literal("square"))
    };
    for fields in [
        &[field("side", literal("square"))][..],
        &[field("kind", Shape::String)][..],
        &[optional][..],
        &[nullable][..],
    ] {
        assert_eq!(
            refusal(&[CIRCLE, closed(fields)]),
            "A member of the union on \"kind\" does not require a literal there"
        );
    }
}

#[test]
#[ignore = "flyingrobots/wesley-zod#17 is not implemented"]
fn a_repeated_literal_is_refused() {
    let described = Shape::Described {
        shape: &CIRCLE,
        text: "Another circle",
    };
    assert_eq!(
        refusal(&[CIRCLE, described]),
        "Two members of the union on \"kind\" have the same literal"
    );
}

#[test]
#[ignore = "flyingrobots/wesley-zod#17 is not implemented"]
fn a_description_cannot_hide_a_nullable_field() {
    let fields = [field(
        "label",
        Shape::Described {
            shape: &Shape::Nullable(&Shape::String),
            text: "A label",
        },
    )];
    let result = emit_contract_zod("Model", &closed(&fields));
    assert!(
        result.as_ref().is_err_and(|error| error
            .to_string()
            .contains("Use the nullable setting on field \"label\"")),
        "{result:?}"
    );
}

#[test]
#[ignore = "flyingrobots/wesley-zod#17 is not implemented"]
fn a_reference_inside_a_member_is_resolved() {
    let fields = [
        field("kind", literal("group")),
        field(
            "first",
            Shape::Described {
                shape: &Shape::Reference("Missing"),
                text: "The first shape",
            },
        ),
    ];
    let schema = Shape::Discriminated {
        key: "kind",
        members: &[closed(&fields)],
    };
    let unknown = emit_contract_document_zod("Model", &schema, &[], None);
    assert!(
        unknown.as_ref().is_err_and(|error| error
            .to_string()
            .contains("Unknown contract reference \"Missing\"")),
        "{unknown:?}"
    );
    let definitions = [ContractDefinition {
        name: "Missing",
        schema,
    }];
    let recursive = emit_contract_document_zod("Model", &schema, &definitions, None);
    assert!(
        recursive.as_ref().is_err_and(|error| error
            .to_string()
            .contains("Recursive contract requires a type module")),
        "{recursive:?}"
    );
}
