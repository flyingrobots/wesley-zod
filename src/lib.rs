#![forbid(unsafe_code)]
#![deny(missing_docs, clippy::print_stdout, clippy::print_stderr, clippy::exit)]

//! Emit Zod 4 validators from published Wesley L1 IR or normalized consumer contracts.

mod contract;
#[cfg(test)]
mod field_witness;
mod syntax;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use oxc_allocator::Allocator;
use oxc_ast::ast::Expression;
use wesley_ir::{Field, TypeDefinition, TypeKind, TypeReference, WesleyIR};

use crate::syntax::Syntax;

pub use contract::{
    ContractDefinition, ContractField, ContractFormat, ContractLiteral, ContractPredicate,
    ContractSchema, FieldPresence, LengthBounds, NumberBounds, NumberKind, ObjectClosure, Pattern,
    ValidatedPattern, emit_contract_document_zod, emit_contract_document_zod_with_types,
    emit_contract_zod,
};

/// Why a schema could not be emitted.
#[derive(Debug, thiserror::Error)]
pub enum EmitError {
    /// The wire version is outside this target's supported range.
    #[error("Unsupported Wesley IR schema version: {0}")]
    UnsupportedVersion(String),
    /// The schema includes an unusable or ambiguous declaration or field.
    #[error("{0}")]
    InvalidSchema(String),
}

fn invalid(message: String) -> EmitError {
    EmitError::InvalidSchema(message)
}

/// Emit one Zod schema per declared type and checks against its separate TypeScript module.
///
/// `types_module` is the generated import's module specifier. Directive applications
/// are opaque input data. The target interprets GraphQL structure.
///
/// # Errors
///
/// Returns an error for an unsupported wire version, invalid names, unresolved references,
/// duplicate declarations or fields, and invalid interface or union membership.
pub fn emit_zod(ir: &WesleyIR, types_module: &str) -> Result<String, EmitError> {
    ir.ensure_supported_version()
        .map_err(|error| EmitError::UnsupportedVersion(error.to_string()))?;
    if types_module.is_empty() {
        return Err(invalid("TypeScript module specifier is empty".to_owned()));
    }
    let schema = Schema::new(ir)?;
    let allocator = Allocator::default();
    let syntax = Syntax::new(&allocator);
    let mut body = syntax.vector();
    if schema.types.is_empty() {
        return Ok(String::new());
    }
    body.extend(syntax.imports(types_module));
    if schema
        .types
        .values()
        .any(|definition| is_object(definition.kind))
    {
        body.push(syntax.own_fields());
    }
    let mut emitted = BTreeSet::new();
    for kind in [0, 1, 2] {
        for (name, definition) in &schema.types {
            let phase = match definition.kind {
                TypeKind::Scalar | TypeKind::Enum => 0,
                TypeKind::Object | TypeKind::Interface | TypeKind::InputObject => 1,
                TypeKind::Union => 2,
            };
            if phase != kind {
                continue;
            }
            let expression = schema.expression(&syntax, definition, &emitted)?;
            let binding = schema_name(name);
            let value = if is_object(definition.kind) {
                let raw = raw_schema_name(name);
                body.push(syntax.constant(&raw, expression));
                syntax.own_object(syntax.identifier(&raw))
            } else {
                expression
            };
            if *name == "globalThis" {
                body.push(syntax.constant(&binding, value));
                body.push(syntax.export_alias(&binding, name));
            } else {
                body.push(syntax.schema(&binding, value));
            }
            emitted.insert(*name);
        }
    }
    body.extend(
        syntax.checks(
            schema
                .types
                .keys()
                .map(|name| (schema_name(name), type_name(name))),
        ),
    );
    Ok(syntax.print(body))
}

type ResolvedFields<'ir> = BTreeMap<&'ir str, &'ir Field>;

struct Schema<'ir> {
    types: BTreeMap<&'ir str, &'ir TypeDefinition>,
    fields: RefCell<BTreeMap<&'ir str, Rc<ResolvedFields<'ir>>>>,
    #[cfg(test)]
    field_expansions: std::cell::Cell<usize>,
}

impl<'ir> Schema<'ir> {
    fn new(ir: &'ir WesleyIR) -> Result<Self, EmitError> {
        let mut types = BTreeMap::new();
        let mut bindings = BTreeSet::new();
        for definition in &ir.types {
            let name = definition.name.as_str();
            if name == "await" {
                return Err(invalid(
                    "Cannot match the Wesley TypeScript target for GraphQL type \"await\": its top-level declaration is invalid TypeScript".to_owned(),
                ));
            }
            if builtin(name).is_some() && definition.kind == TypeKind::Scalar {
                continue;
            }
            if !graphql_name(name) || builtin(name).is_some() || !bindings.insert(type_name(name)) {
                return Err(invalid(format!(
                    "Invalid or duplicate TypeScript declaration for {name:?}"
                )));
            }
            if types.insert(name, definition).is_some() {
                return Err(invalid(format!("Duplicate IR type {name:?}")));
            }
        }
        Ok(Self {
            types,
            fields: RefCell::default(),
            #[cfg(test)]
            field_expansions: std::cell::Cell::new(0),
        })
    }

    fn expression<'a>(
        &self,
        syntax: &Syntax<'a>,
        definition: &'ir TypeDefinition,
        emitted: &BTreeSet<&str>,
    ) -> Result<Expression<'a>, EmitError> {
        match definition.kind {
            TypeKind::Scalar => Ok(syntax.custom_scalar()),
            TypeKind::Enum => {
                let values = &definition.enum_values;
                if values.is_empty() || values.iter().collect::<BTreeSet<_>>().len() != values.len()
                {
                    return Err(invalid(format!(
                        "Invalid enum values on {:?}",
                        definition.name
                    )));
                }
                Ok(syntax.zod(
                    "enum",
                    [syntax.array(values.iter().map(|value| syntax.string(value)))],
                ))
            }
            TypeKind::Union => self.union(syntax, definition),
            TypeKind::Object | TypeKind::InputObject | TypeKind::Interface => {
                let fields = self.named_fields(definition, &mut BTreeSet::new())?;
                let mut properties = syntax.vector();
                for field in fields.values() {
                    let field_schema = self.reference(syntax, &field.r#type, emitted)?;
                    let value = if definition.kind == TypeKind::InputObject && field.r#type.nullable
                    {
                        syntax.method(field_schema, "optional")
                    } else {
                        field_schema
                    };
                    properties.push(syntax.property(&field.name, value));
                }
                Ok(syntax.zod("object", [syntax.object(properties)]))
            }
        }
    }

    fn named_fields(
        &self,
        definition: &'ir TypeDefinition,
        ancestry: &mut BTreeSet<&'ir str>,
    ) -> Result<Rc<ResolvedFields<'ir>>, EmitError> {
        let name = definition.name.as_str();
        if let Some(fields) = self.fields.borrow().get(name) {
            return Ok(Rc::clone(fields));
        }
        if !ancestry.insert(name) {
            return Err(invalid(format!(
                "Cyclic interface implementation at {name:?}"
            )));
        }
        #[cfg(test)]
        self.field_expansions.set(self.field_expansions.get() + 1);
        let mut fields = BTreeMap::new();
        for parent in &definition.implements {
            let inherited = self
                .types
                .get(parent.as_str())
                .filter(|ty| ty.kind == TypeKind::Interface)
                .ok_or_else(|| {
                    invalid(format!("{name:?} implements unknown interface {parent:?}"))
                })?;
            let inherited_fields = self.named_fields(inherited, ancestry)?;
            fields.extend(inherited_fields.iter().map(|(&name, &field)| (name, field)));
        }
        let mut own = BTreeSet::new();
        for field in &definition.fields {
            let field_name = field.name.as_str();
            if !graphql_name(field_name) || field_name == "__proto__" || !own.insert(field_name) {
                return Err(invalid(format!(
                    "Invalid or duplicate field {name}.{field_name}"
                )));
            }
            fields.insert(field_name, field);
        }
        ancestry.remove(name);
        let fields = Rc::new(fields);
        self.fields.borrow_mut().insert(name, Rc::clone(&fields));
        Ok(fields)
    }

    fn reference<'a>(
        &self,
        syntax: &Syntax<'a>,
        ty: &TypeReference,
        emitted: &BTreeSet<&str>,
    ) -> Result<Expression<'a>, EmitError> {
        let name = ty.base.as_str();
        let base = if let Some(method) = builtin(name) {
            syntax.zod(method, [])
        } else if !self.types.contains_key(name) {
            return Err(invalid(format!("Unknown IR type reference {name:?}")));
        } else if emitted.contains(name) {
            syntax.identifier(&schema_name(name))
        } else {
            syntax.lazy(&schema_name(name), &type_name(name))
        };
        if !ty.list_wrappers.is_empty() {
            let mut value = nullable(syntax, base, ty.leaf_nullable.unwrap_or(true));
            for wrapper in ty.list_wrappers.iter().rev() {
                value = nullable(syntax, syntax.zod("array", [value]), wrapper.nullable);
            }
            return Ok(value);
        }
        let value = if ty.is_list {
            syntax.zod(
                "array",
                [nullable(
                    syntax,
                    base,
                    ty.list_item_nullable.unwrap_or(true),
                )],
            )
        } else {
            base
        };
        Ok(nullable(syntax, value, ty.nullable))
    }

    fn union<'a>(
        &self,
        syntax: &Syntax<'a>,
        definition: &'ir TypeDefinition,
    ) -> Result<Expression<'a>, EmitError> {
        let mut members = Vec::new();
        let mut seen = BTreeSet::new();
        for name in &definition.union_members {
            let member = self
                .types
                .get(name.as_str())
                .filter(|ty| ty.kind == TypeKind::Object)
                .ok_or_else(|| {
                    invalid(format!(
                        "{} has unknown union member {name:?}",
                        definition.name
                    ))
                })?;
            if !seen.insert(name) {
                return Err(invalid(format!(
                    "{} repeats union member {name:?}",
                    definition.name
                )));
            }
            members.push(*member);
        }
        let schemas = || {
            members
                .iter()
                .map(|member| syntax.identifier(&raw_schema_name(&member.name)))
        };
        match members.as_slice() {
            [] => Err(invalid(format!("{} has no union members", definition.name))),
            [member] => Ok(syntax.identifier(&schema_name(&member.name))),
            _ => {
                let mut fields = Vec::new();
                for member in &members {
                    fields.push(self.named_fields(member, &mut BTreeSet::new())?);
                }
                let union = if let Some(discriminant) = self.discriminant(&fields) {
                    syntax.zod(
                        "discriminatedUnion",
                        [syntax.string(discriminant), syntax.array(schemas())],
                    )
                } else {
                    syntax.zod("union", [syntax.array(schemas())])
                };
                Ok(syntax.own_object(union))
            }
        }
    }

    fn discriminant(&self, members: &[Rc<ResolvedFields<'ir>>]) -> Option<&'ir str> {
        members.first()?.keys().copied().find(|key| {
            let mut seen = BTreeSet::new();
            members.iter().all(|fields| {
                fields
                    .get(key)
                    .filter(|field| !field.r#type.nullable && !field.r#type.is_list)
                    .and_then(|field| self.types.get(field.r#type.base.as_str()))
                    .filter(|definition| definition.kind == TypeKind::Enum)
                    .is_some_and(|definition| {
                        definition
                            .enum_values
                            .iter()
                            .all(|value| seen.insert(value))
                    })
            })
        })
    }
}

fn nullable<'a>(syntax: &Syntax<'a>, value: Expression<'a>, can_be_null: bool) -> Expression<'a> {
    if can_be_null {
        syntax.method(value, "nullable")
    } else {
        value
    }
}

fn builtin(name: &str) -> Option<&'static str> {
    match name {
        "ID" | "String" => Some("string"),
        "Float" => Some("number"),
        "Int" => Some("int32"),
        "Boolean" => Some("boolean"),
        _ => None,
    }
}

fn graphql_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

// Names that the pinned TypeScript target prefixes to make a usable binding.
fn type_name(name: &str) -> String {
    if matches!(
        name,
        "any"
            | "as"
            | "boolean"
            | "break"
            | "case"
            | "catch"
            | "class"
            | "const"
            | "continue"
            | "debugger"
            | "declare"
            | "default"
            | "delete"
            | "do"
            | "else"
            | "enum"
            | "export"
            | "extends"
            | "false"
            | "finally"
            | "for"
            | "from"
            | "function"
            | "if"
            | "implements"
            | "import"
            | "in"
            | "infer"
            | "instanceof"
            | "interface"
            | "keyof"
            | "let"
            | "module"
            | "namespace"
            | "never"
            | "new"
            | "null"
            | "number"
            | "object"
            | "package"
            | "private"
            | "protected"
            | "public"
            | "readonly"
            | "require"
            | "return"
            | "satisfies"
            | "static"
            | "string"
            | "super"
            | "switch"
            | "symbol"
            | "this"
            | "throw"
            | "true"
            | "try"
            | "type"
            | "typeof"
            | "undefined"
            | "unique"
            | "unknown"
            | "var"
            | "void"
            | "while"
            | "with"
            | "yield"
    ) {
        format!("_{name}")
    } else {
        name.to_owned()
    }
}

// A GraphQL name cannot begin with a dollar sign. These names are valid TS type
// names but are unavailable as strict ECMAScript module bindings.
fn schema_name(name: &str) -> String {
    if matches!(name, "arguments" | "eval" | "globalThis") {
        format!("${name}")
    } else {
        type_name(name)
    }
}

fn is_object(kind: TypeKind) -> bool {
    matches!(
        kind,
        TypeKind::Object | TypeKind::InputObject | TypeKind::Interface
    )
}

fn raw_schema_name(name: &str) -> String {
    format!("$raw_{}", schema_name(name))
}
