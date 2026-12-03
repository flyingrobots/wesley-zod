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

/// A pattern checked by the authority for the consumer's JavaScript runtime.
#[derive(Clone, Copy, Debug)]
pub struct ValidatedPattern<'a>(Pattern<'a>);

impl<'a> ValidatedPattern<'a> {
    /// Validate these exact constructor arguments with the consumer's chosen ECMAScript checker.
    ///
    /// The validator must check both source and flags. No normalization is applied to either.
    ///
    /// # Errors
    ///
    /// Returns the checker's diagnostic as an emission error if it refuses the pattern.
    pub fn new(
        pattern: Pattern<'a>,
        validate: impl FnOnce(Pattern<'a>) -> Result<(), String>,
    ) -> Result<Self, EmitError> {
        validate(pattern)
            .map_err(|reason| invalid(format!("Invalid ECMAScript text pattern: {reason}")))?;
        Ok(Self(pattern))
    }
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
    /// The schema for the field's non-null value. Set `nullable` for null at the field itself.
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

/// A string format supplied by the consumer's checked runtime implementation.
#[derive(Clone, Copy, Debug)]
pub enum ContractFormat {
    /// Absolute URI.
    Uri,
    /// Internet date-time.
    DateTime,
}

impl TryFrom<&str> for ContractFormat {
    type Error = EmitError;

    fn try_from(name: &str) -> Result<Self, Self::Error> {
        match name {
            "uri" => Ok(Self::Uri),
            "date-time" => Ok(Self::DateTime),
            _ => Err(invalid(format!("Unsupported contract format {name:?}"))),
        }
    }
}

/// A test whose result does not project or transform the checked value.
#[derive(Clone, Copy, Debug)]
pub enum ContractPredicate<'a> {
    /// The value passes this normalized schema.
    Schema(&'a ContractSchema<'a>),
    /// All tests must pass.
    All(&'a [Self]),
    /// At least one test must pass.
    Any(&'a [Self]),
    /// Exactly one test must pass.
    One(&'a [Self]),
    /// The inner test must fail.
    Not(&'a Self),
    /// One of two branches applies based on the condition's result.
    If {
        /// Selects which branch to test.
        condition: &'a Self,
        /// Must pass when the condition passes.
        then: &'a Self,
        /// Must pass when the condition fails, when supplied.
        otherwise: Option<&'a Self>,
    },
    /// An object must contain this own field.
    Present(&'a str),
    /// An object must omit this own field.
    Absent(&'a str),
    /// Test this own field with an explicit rule for absence.
    Field {
        /// The property name to look up.
        name: &'a str,
        /// A required field must be present for this predicate to pass.
        presence: FieldPresence,
        /// A present field must pass this schema.
        schema: &'a ContractSchema<'a>,
    },
}

/// One local named shape available to references in a contract.
#[derive(Clone, Copy, Debug)]
pub struct ContractDefinition<'a> {
    /// The exact local name. References do not resolve external URLs.
    pub name: &'a str,
    /// The reusable shape.
    pub schema: ContractSchema<'a>,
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
        pattern: Option<ValidatedPattern<'a>>,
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
    /// An array whose items are pairwise unequal as JSON values.
    UniqueArray {
        /// Validator for an element.
        element: &'a ContractSchema<'a>,
        /// The allowed number of elements.
        bounds: LengthBounds,
    },
    /// At least one of these value schemas must accept the input.
    AnyOf(&'a [Self]),
    /// Exactly one of these value schemas must accept the input.
    OneOf(&'a [Self]),
    /// All of these value schemas must accept the input.
    AllOf(&'a [Self]),
    /// Its shape must pass both structural checks and a separate predicate.
    Constrained {
        /// The schema that provides the inferred output type.
        shape: &'a Self,
        /// The extra acceptance rule.
        predicate: &'a ContractPredicate<'a>,
    },
    /// An independently selected runtime format applied to a string.
    Formatted(ContractFormat),
    /// A reference by exact name to a declaration in the same contract.
    Reference(&'a str),
    /// The inner value or an explicit null outside a field's presence and nullability settings.
    Nullable(&'a ContractSchema<'a>),
    /// An object with consumer-defined field semantics.
    Object {
        /// The fields in declaration order.
        fields: &'a [ContractField<'a>],
        /// The policy for additional own properties.
        closure: ObjectClosure,
    },
}

/// Emit a normalized contract with local references and a consumer format checker.
///
/// The optional module exports `checkFormat(format, value): boolean`. Formats are `uri`
/// and `date-time`. Existing structural contracts can use [`emit_contract_zod`].
///
/// # Errors
///
/// Returns a diagnostic for invalid schemas or local references and missing format support.
pub fn emit_contract_document_zod(
    name: &str,
    schema: &ContractSchema<'_>,
    definitions: &[ContractDefinition<'_>],
    format_module: Option<&str>,
) -> Result<String, EmitError> {
    let _ = (name, schema, definitions, format_module);
    Err(invalid(
        "Compound contract emission is unavailable".to_owned(),
    ))
}

/// Emit a TypeScript module exporting the normalized contract as a Zod 4 validator.
///
/// The consumer supplies the normalized shape. The target emits the pattern source and flags
/// verbatim as string values. The legacy `StringMatching` node expects a validated pattern.
///
/// # Errors
///
/// Returns an error for a name outside the ASCII identifier form, a duplicate field,
/// the unsupported `__proto__` property, a nullable wrapper directly on a field's schema,
/// or invalid enum values, numeric literals, or bounds.
pub fn emit_contract_zod(name: &str, schema: &ContractSchema<'_>) -> Result<String, EmitError> {
    if !graphql_name(name) {
        return Err(invalid(format!("Invalid contract export name {name:?}")));
    }
    let allocator = Allocator::default();
    let syntax = Syntax::new(&allocator);
    let value = expression(&syntax, schema)?;
    let mut body = syntax.vector();
    body.push(syntax.zod_import());
    if needs_own_fields(schema) {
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
        ContractSchema::Text { pattern, bounds } => {
            validate_lengths("text", *bounds)?;
            Ok(syntax.contract_text(pattern.map(|validated| validated.0), *bounds))
        }
        ContractSchema::Boolean => Ok(syntax.zod("boolean", [])),
        ContractSchema::Number { kind, bounds } => {
            validate_number_bounds(*bounds)?;
            Ok(syntax.contract_number(*kind, *bounds))
        }
        ContractSchema::Literal(literal) => {
            Ok(syntax.zod("literal", [literal_value(syntax, *literal)?]))
        }
        ContractSchema::Enum(values) => enum_expression(syntax, values),
        ContractSchema::Array { element, bounds } => {
            validate_lengths("array", *bounds)?;
            Ok(syntax.contract_array(expression(syntax, element)?, *bounds))
        }
        ContractSchema::UniqueArray { .. }
        | ContractSchema::AnyOf(_)
        | ContractSchema::OneOf(_)
        | ContractSchema::AllOf(_)
        | ContractSchema::Constrained { .. }
        | ContractSchema::Formatted(_)
        | ContractSchema::Reference(_) => Err(invalid(
            "Compound contract emission is unavailable".to_owned(),
        )),
        ContractSchema::Nullable(inner) => Ok(nullable(syntax, expression(syntax, inner)?, true)),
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
                if matches!(field.schema, ContractSchema::Nullable(_)) {
                    return Err(invalid(format!(
                        "Use the nullable setting on field {:?}",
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

fn needs_own_fields(schema: &ContractSchema<'_>) -> bool {
    match schema {
        ContractSchema::Object { .. } => true,
        ContractSchema::Array { element, .. } | ContractSchema::Nullable(element) => {
            needs_own_fields(element)
        }
        _ => false,
    }
}

fn literal_value<'a>(
    syntax: &Syntax<'a>,
    literal: ContractLiteral<'_>,
) -> Result<Expression<'a>, EmitError> {
    match literal {
        ContractLiteral::String(value) => Ok(syntax.string(value)),
        ContractLiteral::Boolean(value) => Ok(syntax.boolean_value(value)),
        ContractLiteral::Number(value) if value.is_finite() => Ok(syntax.numeric_value(value)),
        ContractLiteral::Number(_) => Err(invalid("numeric literal must be finite".to_owned())),
    }
}

fn enum_expression<'a>(syntax: &Syntax<'a>, values: &[&str]) -> Result<Expression<'a>, EmitError> {
    if values.is_empty() {
        return Err(invalid("enum must contain a value".to_owned()));
    }
    let mut distinct = BTreeSet::new();
    for value in values {
        if !distinct.insert(*value) {
            return Err(invalid(format!("duplicate enum value {value:?}")));
        }
    }
    Ok(syntax.zod(
        "enum",
        [syntax.array(values.iter().map(|value| syntax.string(value)))],
    ))
}

fn validate_lengths(kind: &str, bounds: LengthBounds) -> Result<(), EmitError> {
    if let (Some(minimum), Some(maximum)) = (bounds.minimum, bounds.maximum)
        && minimum > maximum
    {
        return Err(invalid(format!("{kind} minimum length exceeds maximum")));
    }
    Ok(())
}

fn validate_number_bounds(bounds: NumberBounds) -> Result<(), EmitError> {
    if bounds
        .minimum
        .into_iter()
        .chain(bounds.maximum)
        .any(|value| !value.is_finite())
    {
        return Err(invalid("number bounds must be finite".to_owned()));
    }
    if let (Some(minimum), Some(maximum)) = (bounds.minimum, bounds.maximum)
        && minimum > maximum
    {
        return Err(invalid("number minimum exceeds maximum".to_owned()));
    }
    Ok(())
}
