//! Structured emission from consumer-owned normalization.

use std::collections::BTreeSet;

use oxc_allocator::Allocator;
use oxc_ast::ast::Expression;

use crate::syntax::Syntax;
use crate::{EmitError, graphql_name, invalid, nullable};

/// An ECMAScript regular expression supplied by the consumer.
#[derive(Clone, Copy, Debug)]
pub struct Pattern<'a> {
    /// The source passed to the `RegExp` constructor, without literal delimiters.
    pub source: &'a str,
    /// The `RegExp` flags, or an empty string.
    pub flags: &'a str,
}

/// Whether the field may be omitted from its object.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FieldPresence {
    /// The object must contain the field.
    Required,
    /// The object may omit the field.
    Optional,
}

/// How the validator handles additional own string properties.
#[derive(Clone, Copy, Debug)]
pub enum ObjectClosure {
    /// Use a Zod loose object to retain additional properties.
    Open,
    /// Refuse additional properties.
    Closed,
}

/// One named field in an already normalized object.
#[derive(Clone, Copy, Debug)]
pub struct ContractField<'a> {
    /// The property name as it appears in the input object.
    pub name: &'a str,
    /// The schema for the field's non-null value.
    pub schema: ContractSchema<'a>,
    /// Whether absent input is permitted.
    pub presence: FieldPresence,
    /// Whether explicit null is permitted independently of absence.
    pub nullable: bool,
}

/// Inclusive length limits for text or arrays.
#[derive(Clone, Copy, Debug, Default)]
pub struct LengthBounds {
    /// The minimum length, when constrained.
    pub minimum: Option<u32>,
    /// The maximum length, when constrained.
    pub maximum: Option<u32>,
}

/// Inclusive numeric limits.
#[derive(Clone, Copy, Debug, Default)]
pub struct NumberBounds {
    /// The minimum finite value, when constrained.
    pub minimum: Option<f64>,
    /// The maximum finite value, when constrained.
    pub maximum: Option<f64>,
}

/// Which finite numeric values a contract accepts.
#[derive(Clone, Copy, Debug)]
pub enum NumberKind {
    /// All finite numbers within the declared bounds.
    Number,
    /// All finite whole numbers within the declared bounds.
    Integer,
}

/// A JSON scalar literal.
#[derive(Clone, Copy, Debug)]
pub enum ContractLiteral<'a> {
    /// An exact string value.
    String(&'a str),
    /// An exact Boolean value.
    Boolean(bool),
    /// An exact finite numeric value.
    Number(f64),
}

/// A normalized contract shape that the Zod target can emit.
#[derive(Clone, Copy, Debug)]
pub enum ContractSchema<'a> {
    /// An unconstrained string.
    String,
    /// A string checked with the supplied ECMAScript regular expression.
    StringMatching(Pattern<'a>),
    /// Text with an optional pattern and inclusive Unicode code-point length bounds.
    Text {
        /// The exact pattern and flags, when constrained.
        pattern: Option<Pattern<'a>>,
        /// The permitted code-point count.
        bounds: LengthBounds,
    },
    /// Either Boolean value.
    Boolean,
    /// A finite number with optional inclusive bounds.
    Number {
        /// Whether fractional values are accepted.
        kind: NumberKind,
        /// Inclusive numeric limits.
        bounds: NumberBounds,
    },
    /// A single exact value.
    Literal(ContractLiteral<'a>),
    /// One of the supplied distinct string values.
    Enum(&'a [&'a str]),
    /// A list of values with optional inclusive bounds on its length.
    Array {
        /// Validator for an element.
        element: &'a ContractSchema<'a>,
        /// The allowed number of elements.
        bounds: LengthBounds,
    },
    /// The inner value or an explicit null.
    Nullable(&'a ContractSchema<'a>),
    /// An object with consumer-defined field semantics.
    Object {
        /// The fields in declaration order.
        fields: &'a [ContractField<'a>],
        /// The policy for additional own properties.
        closure: ObjectClosure,
    },
}

/// Emit a TypeScript module exporting the normalized contract as a Zod 4 validator.
///
/// The consumer supplies the normalized shape and valid ECMAScript patterns. The target
/// emits the pattern source and flags verbatim as string values. No SDL is involved.
///
/// # Errors
///
/// Returns an error for a name outside the ASCII identifier form, a duplicate field,
/// or the unsupported `__proto__` property.
pub fn emit_contract_zod(name: &str, schema: &ContractSchema<'_>) -> Result<String, EmitError> {
    if !graphql_name(name) {
        return Err(invalid(format!("Invalid contract export name {name:?}")));
    }
    let allocator = Allocator::default();
    let syntax = Syntax::new(&allocator);
    let value = expression(&syntax, schema)?;
    let mut body = syntax.vector();
    body.push(syntax.zod_import());
    if matches!(schema, ContractSchema::Object { .. }) {
        body.push(syntax.contract_own_fields());
    }
    body.push(syntax.constant("$contract", value));
    body.push(syntax.export_alias("$contract", name));
    Ok(syntax.print(body))
}

fn expression<'a>(
    syntax: &Syntax<'a>,
    schema: &ContractSchema<'_>,
) -> Result<Expression<'a>, EmitError> {
    match schema {
        ContractSchema::String => Ok(syntax.zod("string", [])),
        ContractSchema::StringMatching(pattern) => {
            Ok(syntax.string_matching(pattern.source, pattern.flags))
        }
        ContractSchema::Text { .. }
        | ContractSchema::Boolean
        | ContractSchema::Number { .. }
        | ContractSchema::Literal(_)
        | ContractSchema::Enum(_)
        | ContractSchema::Array { .. }
        | ContractSchema::Nullable(_) => Err(invalid(
            "Structured contract values are unavailable".to_owned(),
        )),
        ContractSchema::Object { fields, closure } => {
            let mut names = BTreeSet::new();
            let mut properties = syntax.vector();
            for field in *fields {
                if field.name == "__proto__" || !names.insert(field.name) {
                    return Err(invalid(format!(
                        "Invalid or duplicate field {:?}",
                        field.name
                    )));
                }
                let value = nullable(syntax, expression(syntax, &field.schema)?, field.nullable);
                let value = if field.presence == FieldPresence::Optional {
                    syntax.method(value, "optional")
                } else {
                    value
                };
                properties.push(syntax.literal_property(field.name, value));
            }
            let method = match closure {
                ObjectClosure::Open => "looseObject",
                ObjectClosure::Closed => "strictObject",
            };
            Ok(syntax.own_object(syntax.zod(method, [syntax.object(properties)])))
        }
    }
}
