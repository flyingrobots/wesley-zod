//! Structured emission from consumer-owned normalization.

mod references;

use std::collections::{BTreeMap, BTreeSet};

use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, Statement};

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
#[derive(Clone, Copy, Debug, PartialEq)]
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
    /// An unrestricted value, emitted with Zod's unknown type.
    Unknown,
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
    /// One of these objects, selected by the literal in a field that all of them require.
    ///
    /// Zod reports a failure inside the selected member with its own path and message.
    Discriminated {
        /// The required field that holds a distinct literal in each member.
        key: &'a str,
        /// The objects, each of which can be wrapped in [`Self::Described`].
        members: &'a [Self],
    },
    /// The inner schema with text for its readers, which Zod carries into JSON Schema.
    Described {
        /// The schema that checks the value.
        shape: &'a Self,
        /// What the value means.
        text: &'a str,
    },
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
pub fn emit_contract_document_zod<'contract>(
    name: &str,
    schema: &ContractSchema<'contract>,
    definitions: &[ContractDefinition<'contract>],
    format_module: Option<&str>,
) -> Result<String, EmitError> {
    emit_document(name, schema, definitions, format_module, None)
}

fn emit_document<'contract>(
    name: &str,
    schema: &ContractSchema<'contract>,
    definitions: &[ContractDefinition<'contract>],
    format_module: Option<&str>,
    types_module: Option<&str>,
) -> Result<String, EmitError> {
    if !graphql_name(name) {
        return Err(invalid(format!("Invalid contract export name {name:?}")));
    }
    let allocator = Allocator::default();
    let syntax = Syntax::new(&allocator);
    let mut emitter = ContractEmitter::new(&syntax, definitions)?;
    if !emitter.recursive.is_empty() && types_module.is_none() {
        return Err(invalid(
            "Recursive contract requires a type module".to_owned(),
        ));
    }
    let value = emitter.expression(schema)?;
    for definition in definitions {
        if let Some(binding) = emitter.recursive.get(definition.name) {
            let body = binding.body.clone();
            let validation = emitter.expression(&definition.schema)?;
            emitter
                .declarations
                .push(syntax.constant(&body, validation));
        } else if !emitter.references.contains_key(definition.name) {
            emitter.reference(definition.name)?;
        }
    }

    let mut body = syntax.vector();
    match types_module.filter(|_| !emitter.recursive.is_empty()) {
        Some(module) => body.extend(syntax.imports(module)),
        None => body.push(syntax.zod_import()),
    }
    if emitter.support.contains(&RuntimeSupport::Format) {
        let module = format_module
            .filter(|module| !module.trim().is_empty())
            .ok_or_else(|| invalid("Missing contract format checker module".to_owned()))?;
        body.push(syntax.format_import(module));
    }
    if emitter.support.contains(&RuntimeSupport::OwnFields) {
        body.push(syntax.contract_own_fields());
    }
    if emitter.support.contains(&RuntimeSupport::JsonKey) {
        body.push(syntax.json_value_key());
    }
    let value = if emitter.support.contains(&RuntimeSupport::Preserve) {
        body.push(syntax.preserve_contract_value());
        syntax.preserve_value(value, syntax.boolean_value(true))
    } else {
        value
    };
    for (&name, binding) in &emitter.recursive {
        body.push(syntax.constant(&binding.reference, syntax.lazy(&binding.body, name)));
    }
    body.extend(emitter.declarations);
    body.push(syntax.constant("$contract", value));
    body.push(syntax.export_alias("$contract", name));
    if !emitter.recursive.is_empty() {
        body.extend(
            syntax.checks(
                emitter
                    .recursive
                    .into_iter()
                    .map(|(name, binding)| (binding.body, name.to_owned())),
            ),
        );
    }
    Ok(syntax.print(body))
}

/// Emit a normalized contract with recursive references bound to types from another module.
///
/// The type module exports the declared names used by recursive definitions.
///
/// # Errors
///
/// Returns an emission error for an invalid contract or type module specifier.
pub fn emit_contract_document_zod_with_types<'contract>(
    name: &str,
    schema: &ContractSchema<'contract>,
    definitions: &[ContractDefinition<'contract>],
    format_module: Option<&str>,
    types_module: &str,
) -> Result<String, EmitError> {
    if types_module.trim().is_empty() {
        return Err(invalid(
            "Recursive contract type module specifier is empty".to_owned(),
        ));
    }
    emit_document(name, schema, definitions, format_module, Some(types_module))
}

/// Emit a TypeScript module exporting the normalized contract as a Zod 4 validator.
///
/// The consumer supplies the normalized shape. The target emits the pattern source and flags
/// verbatim as string values. The legacy `StringMatching` node expects a validated pattern.
/// See [`emit_contract_document_zod`] for local declarations and runtime formats.
///
/// # Errors
///
/// Returns an error for an unsupported or invalid node or an invalid export name.
pub fn emit_contract_zod(name: &str, schema: &ContractSchema<'_>) -> Result<String, EmitError> {
    emit_contract_document_zod(name, schema, &[], None)
}

struct ContractEmitter<'ast, 'syntax, 'contract> {
    syntax: &'syntax Syntax<'ast>,
    definitions: BTreeMap<&'contract str, ContractSchema<'contract>>,
    visiting: BTreeSet<&'contract str>,
    references: BTreeMap<&'contract str, Option<String>>,
    recursive: BTreeMap<&'contract str, RecursiveBinding>,
    reference_facts: BTreeMap<&'contract str, references::ReferenceFacts>,
    declarations: Vec<Statement<'ast>>,
    support: BTreeSet<RuntimeSupport>,
}

struct RecursiveBinding {
    reference: String,
    body: String,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum RuntimeSupport {
    OwnFields,
    JsonKey,
    Format,
    Preserve,
}

impl<'ast, 'syntax, 'contract> ContractEmitter<'ast, 'syntax, 'contract> {
    fn new(
        syntax: &'syntax Syntax<'ast>,
        declarations: &[ContractDefinition<'contract>],
    ) -> Result<Self, EmitError> {
        let mut definitions = BTreeMap::new();
        for definition in declarations {
            if !graphql_name(definition.name) {
                return Err(invalid(format!(
                    "Invalid contract definition {:?}",
                    definition.name
                )));
            }
            if definitions
                .insert(definition.name, definition.schema)
                .is_some()
            {
                return Err(invalid(format!(
                    "Duplicate contract definition {:?}",
                    definition.name
                )));
            }
        }
        let references::ReferencePlan { recursive, facts } = references::plan(&definitions)?;
        let recursive = recursive
            .into_iter()
            .enumerate()
            .map(|(index, name)| {
                (
                    name,
                    RecursiveBinding {
                        reference: format!("$recursive{index}"),
                        body: format!("$recursiveBody{index}"),
                    },
                )
            })
            .collect();
        Ok(Self {
            syntax,
            definitions,
            visiting: BTreeSet::new(),
            references: BTreeMap::new(),
            recursive,
            reference_facts: facts,
            declarations: Vec::new(),
            support: BTreeSet::new(),
        })
    }

    fn definition(&self, name: &str) -> Result<ContractSchema<'contract>, EmitError> {
        if !graphql_name(name) {
            return Err(invalid(format!("Invalid contract reference {name:?}")));
        }
        self.definitions
            .get(name)
            .copied()
            .ok_or_else(|| invalid(format!("Unknown contract reference {name:?}")))
    }

    fn enter_reference(&mut self, name: &'contract str) -> Result<(), EmitError> {
        if !self.visiting.insert(name) {
            return Err(invalid(format!("Recursive contract reference {name:?}")));
        }
        Ok(())
    }

    fn reference(&mut self, name: &'contract str) -> Result<String, EmitError> {
        if let Some(binding) = self.recursive.get(name) {
            return Ok(binding.reference.clone());
        }
        if let Some(binding) = self.references.get(name).and_then(Option::as_ref) {
            return Ok(binding.clone());
        }
        let schema = self.definition(name)?;
        self.enter_reference(name)?;
        let value = self.expression(&schema)?;
        self.visiting.remove(name);
        let binding = self.declare("$reference", value);
        self.references.insert(name, Some(binding.clone()));
        Ok(binding)
    }

    fn declare(&mut self, prefix: &str, value: Expression<'ast>) -> String {
        let binding = format!("{prefix}{}", self.declarations.len());
        self.declarations
            .push(self.syntax.constant(&binding, value));
        binding
    }

    fn expression(
        &mut self,
        schema: &ContractSchema<'contract>,
    ) -> Result<Expression<'ast>, EmitError> {
        let syntax = self.syntax;
        match schema {
            ContractSchema::Unknown => Ok(syntax.zod("unknown", [])),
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
                Ok(syntax.contract_array(self.expression(element)?, *bounds))
            }
            ContractSchema::UniqueArray { element, bounds } => {
                validate_lengths("array", *bounds)?;
                self.support
                    .extend([RuntimeSupport::JsonKey, RuntimeSupport::Preserve]);
                let array = syntax.contract_array(self.expression(element)?, *bounds);
                Ok(syntax.unique_array(array))
            }
            ContractSchema::AnyOf(items) => self.combination("union", items),
            ContractSchema::OneOf(items) => self.combination("xor", items),
            ContractSchema::Discriminated { key, members } => self.discriminated(key, members),
            ContractSchema::Described { shape, text } => {
                Ok(syntax.described(self.expression(shape)?, text))
            }
            ContractSchema::AllOf(items) => self.conjunction(items),
            ContractSchema::Constrained { shape, predicate } => {
                self.support.insert(RuntimeSupport::Preserve);
                Ok(syntax.preserve_value(self.expression(shape)?, self.predicate(predicate)?))
            }
            ContractSchema::Formatted(format) => {
                self.support.insert(RuntimeSupport::Format);
                let name = match format {
                    ContractFormat::Uri => "uri",
                    ContractFormat::DateTime => "date-time",
                };
                Ok(syntax.formatted_value(name))
            }
            ContractSchema::Reference(name) => {
                self.support.insert(RuntimeSupport::Preserve);
                Ok(syntax.identifier(&self.reference(name)?))
            }
            ContractSchema::Nullable(inner) => Ok(nullable(syntax, self.expression(inner)?, true)),
            ContractSchema::Object { fields, closure } => {
                Ok(syntax.own_object(self.record(fields, *closure)?))
            }
        }
    }

    /// The Zod object itself. A discriminated union needs it without the view of its own fields.
    fn record(
        &mut self,
        fields: &[ContractField<'contract>],
        closure: ObjectClosure,
    ) -> Result<Expression<'ast>, EmitError> {
        self.support.insert(RuntimeSupport::OwnFields);
        let syntax = self.syntax;
        let mut names = BTreeSet::new();
        let mut properties = syntax.vector();
        for field in fields {
            if field.name == "__proto__" || !names.insert(field.name) {
                return Err(invalid(format!(
                    "Invalid or duplicate field {:?}",
                    field.name
                )));
            }
            let expression = self.expression(&field.schema)?;
            let value = if references::is_unrestricted(&field.schema, &self.reference_facts) {
                if field.nullable {
                    expression
                } else {
                    self.support.insert(RuntimeSupport::Preserve);
                    let is_null =
                        syntax.schema_matches(syntax.zod("null", []), syntax.identifier("value"));
                    syntax.preserve_value(expression, syntax.not_rule(is_null))
                }
            } else {
                if references::accepts_null(&field.schema, &self.reference_facts) {
                    return Err(invalid(format!(
                        "Use the nullable setting on field {:?}",
                        field.name
                    )));
                }
                nullable(syntax, expression, field.nullable)
            };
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
        Ok(syntax.zod(method, [syntax.object(properties)]))
    }

    fn discriminated(
        &mut self,
        key: &str,
        members: &[ContractSchema<'contract>],
    ) -> Result<Expression<'ast>, EmitError> {
        if members.is_empty() {
            return Err(invalid("Empty contract discriminated union".to_owned()));
        }
        let syntax = self.syntax;
        let mut literals = Vec::new();
        let mut records = Vec::new();
        for member in members {
            let (shape, text) = match member {
                ContractSchema::Described { shape, text } => (*shape, Some(*text)),
                shape => (shape, None),
            };
            let ContractSchema::Object { fields, closure } = shape else {
                return Err(invalid(format!(
                    "A member of the union on {key:?} is not an object"
                )));
            };
            let literal = required_literal(fields, key).ok_or_else(|| {
                invalid(format!(
                    "A member of the union on {key:?} does not require a literal there"
                ))
            })?;
            if literals.contains(&literal) {
                return Err(invalid(format!(
                    "Two members of the union on {key:?} have the same literal"
                )));
            }
            literals.push(literal);
            let record = self.record(fields, *closure)?;
            records.push(match text {
                Some(text) => syntax.described(record, text),
                None => record,
            });
        }
        let union = syntax.zod(
            "discriminatedUnion",
            [syntax.string(key), syntax.array(records)],
        );
        Ok(syntax.own_object(union))
    }

    fn combination(
        &mut self,
        method: &str,
        items: &[ContractSchema<'contract>],
    ) -> Result<Expression<'ast>, EmitError> {
        self.support.insert(RuntimeSupport::Preserve);
        let syntax = self.syntax;
        let schemas = items
            .iter()
            .map(|item| self.expression(item))
            .collect::<Result<Vec<_>, _>>()?;
        let mut schemas = schemas.into_iter();
        let first = schemas
            .next()
            .ok_or_else(|| invalid(format!("Empty contract {method}")))?;
        Ok(syntax.zod(
            method,
            [syntax.array(std::iter::once(first).chain(schemas))],
        ))
    }

    fn conjunction(
        &mut self,
        shapes: &[ContractSchema<'contract>],
    ) -> Result<Expression<'ast>, EmitError> {
        self.support.insert(RuntimeSupport::Preserve);
        let mut branches = Vec::new();
        let mut visited = BTreeSet::new();
        self.conjuncts(shapes, &mut visited, &mut branches)?;
        Ok(self.syntax.contract_conjunction(&branches))
    }

    fn conjuncts(
        &mut self,
        shapes: &[ContractSchema<'contract>],
        visited: &mut BTreeSet<&'contract str>,
        branches: &mut Vec<String>,
    ) -> Result<(), EmitError> {
        if shapes.is_empty() {
            return Err(invalid("Empty contract conjunction".to_owned()));
        }
        for shape in shapes {
            match shape {
                ContractSchema::AllOf(members) => {
                    self.conjuncts(members, visited, branches)?;
                }
                ContractSchema::Reference(name) => {
                    if self.visiting.contains(name) {
                        return Err(invalid(format!("Recursive contract reference {name:?}")));
                    }
                    if !visited.insert(name) {
                        continue;
                    }
                    self.conjunct_reference(name, visited, branches)?;
                }
                _ => {
                    let expression = self.expression(shape)?;
                    branches.push(self.declare("$conjunct", expression));
                }
            }
        }
        Ok(())
    }

    fn conjunct_reference(
        &mut self,
        name: &'contract str,
        visited: &mut BTreeSet<&'contract str>,
        branches: &mut Vec<String>,
    ) -> Result<(), EmitError> {
        if self.recursive.contains_key(name) {
            branches.push(self.reference(name)?);
            return Ok(());
        }
        let schema = self.definition(name)?;
        let members = match &schema {
            ContractSchema::AllOf(members) => *members,
            ContractSchema::Reference(_) => std::slice::from_ref(&schema),
            _ => {
                branches.push(self.reference(name)?);
                return Ok(());
            }
        };
        self.enter_reference(name)?;
        self.conjuncts(members, visited, branches)?;
        self.visiting.remove(name);
        self.references.entry(name).or_insert(None);
        Ok(())
    }

    fn checked(
        &mut self,
        schema: &ContractSchema<'contract>,
    ) -> Result<Expression<'ast>, EmitError> {
        let expression = self.expression(schema)?;
        let name = self.declare("$check", expression);
        Ok(self.syntax.identifier(&name))
    }

    fn predicate(
        &mut self,
        predicate: &ContractPredicate<'contract>,
    ) -> Result<Expression<'ast>, EmitError> {
        let syntax = self.syntax;
        match predicate {
            ContractPredicate::Schema(schema) => {
                Ok(syntax.schema_matches(self.checked(schema)?, syntax.identifier("value")))
            }
            ContractPredicate::All(rules) => {
                let rules = rules
                    .iter()
                    .map(|rule| self.predicate(rule))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(syntax.all_rules(rules))
            }
            ContractPredicate::Any(rules) => {
                let rules = rules
                    .iter()
                    .map(|rule| self.predicate(rule))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(syntax.any_rule(rules))
            }
            ContractPredicate::One(rules) => {
                let rules = rules
                    .iter()
                    .map(|rule| self.predicate(rule))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(syntax.one_rule(rules))
            }
            ContractPredicate::Not(rule) => Ok(syntax.not_rule(self.predicate(rule)?)),
            ContractPredicate::If {
                condition,
                then,
                otherwise,
            } => {
                let fallback = otherwise.map_or_else(
                    || Ok(syntax.boolean_value(true)),
                    |rule| self.predicate(rule),
                )?;
                Ok(syntax.conditional_rule(
                    self.predicate(condition)?,
                    self.predicate(then)?,
                    fallback,
                ))
            }
            ContractPredicate::Present(name) => Ok(syntax.field_present(name)),
            ContractPredicate::Absent(name) => Ok(syntax.field_absent(name)),
            ContractPredicate::Field {
                name,
                presence,
                schema,
            } => Ok(syntax.field_rule(
                name,
                *presence == FieldPresence::Optional,
                self.checked(schema)?,
            )),
        }
    }
}

/// The literal that a value must hold in this field, if the field has one.
fn required_literal<'a>(fields: &[ContractField<'a>], key: &str) -> Option<ContractLiteral<'a>> {
    let field = fields.iter().find(|field| {
        field.name == key && field.presence == FieldPresence::Required && !field.nullable
    })?;
    match &field.schema {
        ContractSchema::Literal(literal)
        | ContractSchema::Described {
            shape: ContractSchema::Literal(literal),
            ..
        } => Some(*literal),
        _ => None,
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
