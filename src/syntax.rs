mod contract_rules;

mod contract_values;

use oxc_allocator::{Allocator, ArenaVec};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingIdentifier, BindingPattern, Declaration,
    ExportSpecifier, Expression, FormalParameter, FormalParameterKind, FormalParameters,
    IdentifierName, ImportDeclarationSpecifier, ImportOrExportKind, ModuleExportName,
    ObjectPropertyKind, Program, PropertyKey, Statement, StringLiteral, TSLiteral, TSQualifiedName,
    TSTupleElement, TSType, TSTypeAnnotation, TSTypeName, TSTypeParameter,
    TSTypeParameterDeclaration, TSTypeParameterInstantiation, TSTypeQueryExprName,
    VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast::builder::AstBuilder;
use oxc_codegen::Codegen;
use oxc_span::{SPAN, SourceType};
use oxc_str::{Ident, JSStr};
use oxc_syntax::operator::{BinaryOperator as Bin, LogicalOperator, UnaryOperator};

const ZOD: &str = "$z";
const TYPES: &str = "$types";

pub(crate) struct Syntax<'a> {
    ast: AstBuilder<'a>,
}

impl<'a> Syntax<'a> {
    pub(crate) fn new(allocator: &'a Allocator) -> Self {
        Self {
            ast: AstBuilder::new(allocator),
        }
    }

    pub(crate) fn vector<T>(&self) -> ArenaVec<'a, T> {
        ArenaVec::new_in(&self.ast)
    }

    fn collect<T>(&self, values: impl IntoIterator<Item = T>) -> ArenaVec<'a, T> {
        let mut result = self.vector();
        result.extend(values);
        result
    }

    pub(crate) fn print(&self, body: ArenaVec<'a, Statement<'a>>) -> String {
        let program = Program::new(
            SPAN,
            SourceType::ts(),
            "",
            self.vector(),
            None,
            self.vector(),
            body,
            &self.ast,
        );
        Codegen::new().build(&program).code
    }

    fn ident(&self, name: &str) -> Ident<'a> {
        Ident::from_str_in(name, &self.ast)
    }

    fn binding(&self, name: &str) -> BindingIdentifier<'a> {
        BindingIdentifier::new(SPAN, self.ident(name), &self.ast)
    }

    fn name(&self, name: &str) -> IdentifierName<'a> {
        IdentifierName::new(SPAN, self.ident(name), &self.ast)
    }

    fn text(&self, text: &str) -> StringLiteral<'a> {
        StringLiteral::new(SPAN, JSStr::from_str_in(text, &self.ast), None, &self.ast)
    }

    pub(crate) fn string(&self, value: &str) -> Expression<'a> {
        Expression::new_string_literal(SPAN, JSStr::from_str_in(value, &self.ast), None, &self.ast)
    }

    pub(crate) fn identifier(&self, name: &str) -> Expression<'a> {
        Expression::new_identifier(SPAN, self.ident(name), &self.ast)
    }

    pub(crate) fn zod_import(&self) -> Statement<'a> {
        let zod = ImportDeclarationSpecifier::new_import_specifier(
            SPAN,
            ModuleExportName::new_identifier_name(SPAN, self.ident("z"), &self.ast),
            self.binding(ZOD),
            ImportOrExportKind::Value,
            &self.ast,
        );
        Statement::new_import_declaration(
            SPAN,
            Some(self.collect([zod])),
            self.text("zod"),
            None,
            None,
            ImportOrExportKind::Value,
            &self.ast,
        )
    }

    pub(crate) fn imports(&self, types_module: &str) -> [Statement<'a>; 2] {
        let types = ImportDeclarationSpecifier::new_import_namespace_specifier(
            SPAN,
            self.binding(TYPES),
            &self.ast,
        );
        [
            self.zod_import(),
            Statement::new_import_declaration(
                SPAN,
                Some(self.collect([types])),
                self.text(types_module),
                None,
                None,
                ImportOrExportKind::Type,
                &self.ast,
            ),
        ]
    }

    fn call(
        &self,
        object: Expression<'a>,
        method: &str,
        args: impl IntoIterator<Item = Expression<'a>>,
    ) -> Expression<'a> {
        let callee = self.member(object, method);
        Expression::new_call_expression(
            SPAN,
            callee,
            None,
            self.collect(args.into_iter().map(Argument::from)),
            false,
            &self.ast,
        )
    }

    fn member(&self, object: Expression<'a>, name: &str) -> Expression<'a> {
        Expression::new_static_member_expression(SPAN, object, self.name(name), false, &self.ast)
    }

    pub(crate) fn zod(
        &self,
        method: &str,
        args: impl IntoIterator<Item = Expression<'a>>,
    ) -> Expression<'a> {
        self.call(self.identifier(ZOD), method, args)
    }

    pub(crate) fn method(&self, receiver: Expression<'a>, name: &str) -> Expression<'a> {
        self.call(receiver, name, [])
    }

    pub(crate) fn string_matching(&self, source: &str, flags: &str) -> Expression<'a> {
        let pattern = self.call(
            self.identifier("globalThis"),
            "RegExp",
            [self.string(source), self.string(flags)],
        );
        self.call(self.zod("string", []), "regex", [pattern])
    }

    pub(crate) fn array(&self, values: impl IntoIterator<Item = Expression<'a>>) -> Expression<'a> {
        Expression::new_array_expression(
            SPAN,
            self.collect(values.into_iter().map(ArrayExpressionElement::from)),
            &self.ast,
        )
    }

    pub(crate) fn object(&self, fields: ArenaVec<'a, ObjectPropertyKind<'a>>) -> Expression<'a> {
        Expression::new_object_expression(SPAN, fields, &self.ast)
    }

    pub(crate) fn property(&self, name: &str, value: Expression<'a>) -> ObjectPropertyKind<'a> {
        let key = PropertyKey::new_static_identifier(SPAN, self.ident(name), &self.ast);
        ObjectPropertyKind::new_object_property(SPAN, key, value, false, &self.ast)
    }

    pub(crate) fn literal_property(
        &self,
        name: &str,
        value: Expression<'a>,
    ) -> ObjectPropertyKind<'a> {
        let key = PropertyKey::from(self.string(name));
        ObjectPropertyKind::new_object_property(SPAN, key, value, false, &self.ast)
    }

    fn variable(&self, name: &str, value: Expression<'a>) -> Declaration<'a> {
        let pattern = self.pattern(name);
        let entry = VariableDeclarator::new(SPAN, pattern, None, Some(value), false, &self.ast);
        Declaration::new_variable_declaration(
            SPAN,
            VariableDeclarationKind::Const,
            self.collect([entry]),
            false,
            &self.ast,
        )
    }

    fn pattern(&self, name: &str) -> BindingPattern<'a> {
        BindingPattern::new_binding_identifier(SPAN, self.ident(name), &self.ast)
    }

    pub(crate) fn schema(&self, name: &str, value: Expression<'a>) -> Statement<'a> {
        Statement::new_export_declaration(SPAN, self.variable(name, value), &self.ast)
    }

    pub(crate) fn constant(&self, name: &str, value: Expression<'a>) -> Statement<'a> {
        self.variable(name, value).into()
    }

    pub(crate) fn export_alias(&self, binding: &str, name: &str) -> Statement<'a> {
        let kind = ImportOrExportKind::Value;
        let local =
            ModuleExportName::new_identifier_reference(SPAN, self.ident(binding), &self.ast);
        let exported = ModuleExportName::new_identifier_name(SPAN, self.ident(name), &self.ast);
        let alias = ExportSpecifier::new(SPAN, local, exported, kind, &self.ast);
        Statement::new_export_named_declaration(SPAN, self.collect([alias]), kind, &self.ast)
    }

    pub(crate) fn described(&self, schema: Expression<'a>, text: &str) -> Expression<'a> {
        self.call(schema, "describe", [self.string(text)])
    }

    pub(crate) fn own_object(&self, schema: Expression<'a>) -> Expression<'a> {
        self.zod("preprocess", [self.identifier("$ownFields"), schema])
    }

    pub(crate) fn own_fields(&self) -> Statement<'a> {
        self.own_fields_view(false)
    }

    pub(crate) fn contract_own_fields(&self) -> Statement<'a> {
        self.own_fields_view(true)
    }

    fn own_fields_view(&self, enumerate: bool) -> Statement<'a> {
        let value = || self.identifier("value");
        let null = || Expression::new_null_literal(SPAN, &self.ast);
        let global = |name| self.member(self.identifier("globalThis"), name);
        let is_object = self.binary(
            Expression::new_unary_expression(SPAN, UnaryOperator::Typeof, value(), &self.ast),
            Bin::StrictEquality,
            self.string("object"),
        );
        let non_null = self.binary(value(), Bin::StrictInequality, null());
        let not_array = Expression::new_unary_expression(
            SPAN,
            UnaryOperator::LogicalNot,
            self.call(global("Array"), "isArray", [value()]),
            &self.ast,
        );
        let safe_record = self.and(self.and(is_object, non_null), not_array);
        let key = || self.identifier("key");
        let parameters = || [self.parameter("_target", None), self.parameter("key", None)];
        let has_own = || self.call(global("Object"), "hasOwn", [value(), key()]);
        // Read only the fields Zod requests, using the input as the getter's receiver.
        let get = Expression::new_conditional_expression(
            SPAN,
            has_own(),
            self.call(global("Reflect"), "get", [value(), key()]),
            self.identifier("undefined"),
            &self.ast,
        );
        let mut traps = self.collect([
            self.property("get", self.arrow(parameters(), get, None)),
            self.property("has", self.arrow(parameters(), has_own(), None)),
        ]);
        if enumerate {
            let names = self.call(global("Object"), "getOwnPropertyNames", [value()]);
            traps.push(self.property("ownKeys", self.arrow([], names, None)));
            let descriptor = self.object(self.collect([
                self.property(
                    "configurable",
                    Expression::new_boolean_literal(SPAN, true, &self.ast),
                ),
                self.property(
                    "enumerable",
                    Expression::new_boolean_literal(SPAN, true, &self.ast),
                ),
            ]));
            let describe = Expression::new_conditional_expression(
                SPAN,
                has_own(),
                descriptor,
                self.identifier("undefined"),
                &self.ast,
            );
            traps.push(self.property(
                "getOwnPropertyDescriptor",
                self.arrow(parameters(), describe, None),
            ));
        }
        let traps = self.object(traps);
        // The read-only view has an empty target so source mutations cannot change its invariants.
        let empty = self.call(global("Object"), "create", [null()]);
        let own = Expression::new_new_expression(
            SPAN,
            global("Proxy"),
            None,
            self.collect([Argument::from(empty), Argument::from(traps)]),
            &self.ast,
        );
        let body =
            Expression::new_conditional_expression(SPAN, safe_record, own, value(), &self.ast);
        self.constant(
            "$ownFields",
            self.value_arrow(body, TSType::new_ts_unknown_keyword(SPAN, &self.ast)),
        )
    }

    pub(crate) fn custom_scalar(&self) -> Expression<'a> {
        let present = self.binary(
            self.identifier("value"),
            Bin::StrictInequality,
            self.identifier("undefined"),
        );
        let non_null = self.binary(
            self.identifier("value"),
            Bin::StrictInequality,
            Expression::new_null_literal(SPAN, &self.ast),
        );
        let predicate = self.value_arrow(
            self.and(present, non_null),
            TSType::new_ts_boolean_keyword(SPAN, &self.ast),
        );
        self.call(self.zod("unknown", []), "refine", [predicate])
    }

    fn value_arrow(&self, body: Expression<'a>, result: TSType<'a>) -> Expression<'a> {
        let unknown = TSType::new_ts_unknown_keyword(SPAN, &self.ast);
        self.arrow([self.parameter("value", Some(unknown))], body, Some(result))
    }

    fn parameter(&self, name: &str, annotation: Option<TSType<'a>>) -> FormalParameter<'a> {
        FormalParameter::new(
            SPAN,
            self.vector(),
            self.pattern(name),
            annotation.map(|kind| TSTypeAnnotation::boxed(SPAN, kind, &self.ast)),
            None,
            false,
            None,
            false,
            false,
            &self.ast,
        )
    }

    fn arrow(
        &self,
        parameters: impl IntoIterator<Item = FormalParameter<'a>>,
        body: Expression<'a>,
        result: Option<TSType<'a>>,
    ) -> Expression<'a> {
        let params = FormalParameters::boxed(
            SPAN,
            FormalParameterKind::ArrowFormalParameters,
            self.collect(parameters),
            None,
            &self.ast,
        );
        Expression::new_arrow_function_expression(
            SPAN,
            false,
            None,
            params,
            result.map(|kind| TSTypeAnnotation::boxed(SPAN, kind, &self.ast)),
            body.into(),
            &self.ast,
        )
    }

    fn binary(&self, left: Expression<'a>, op: Bin, right: Expression<'a>) -> Expression<'a> {
        Expression::new_binary_expression(SPAN, left, op, right, &self.ast)
    }

    fn and(&self, left: Expression<'a>, right: Expression<'a>) -> Expression<'a> {
        Expression::new_logical_expression(SPAN, left, LogicalOperator::And, right, &self.ast)
    }

    fn type_ref(
        &self,
        namespace: Option<&str>,
        name: &str,
        args: impl IntoIterator<Item = TSType<'a>>,
    ) -> TSType<'a> {
        let type_name = match namespace {
            Some(namespace) => TSTypeName::QualifiedName(TSQualifiedName::boxed(
                SPAN,
                self.type_name(namespace),
                self.name(name),
                &self.ast,
            )),
            None => self.type_name(name),
        };
        let args = self.collect(args);
        let parameters =
            (!args.is_empty()).then(|| TSTypeParameterInstantiation::boxed(SPAN, args, &self.ast));
        TSType::new_ts_type_reference(SPAN, type_name, parameters, &self.ast)
    }

    fn type_name(&self, name: &str) -> TSTypeName<'a> {
        TSTypeName::new_identifier_reference(SPAN, self.ident(name), &self.ast)
    }

    fn expected(&self, name: &str) -> TSType<'a> {
        self.type_ref(Some(TYPES), name, [])
    }

    fn inferred(&self, name: &str) -> TSType<'a> {
        let expression =
            TSTypeQueryExprName::new_identifier_reference(SPAN, self.ident(name), &self.ast);
        self.type_ref(
            Some(ZOD),
            "infer",
            [TSType::new_ts_type_query(SPAN, expression, None, &self.ast)],
        )
    }

    pub(crate) fn lazy(&self, name: &str, expected: &str) -> Expression<'a> {
        let result = self.type_ref(Some(ZOD), "ZodType", [self.expected(expected)]);
        let annotation = TSTypeAnnotation::boxed(SPAN, result, &self.ast);
        let params = FormalParameters::boxed(
            SPAN,
            FormalParameterKind::ArrowFormalParameters,
            self.vector(),
            None,
            &self.ast,
        );
        let function = Expression::new_arrow_function_expression(
            SPAN,
            false,
            None,
            params,
            Some(annotation),
            self.identifier(name).into(),
            &self.ast,
        );
        self.zod("lazy", [function])
    }

    fn boolean(&self, value: bool) -> TSType<'a> {
        TSType::new_ts_literal_type(
            SPAN,
            TSLiteral::new_boolean_literal(SPAN, value, &self.ast),
            &self.ast,
        )
    }

    fn tuple(&self, members: impl IntoIterator<Item = TSType<'a>>) -> TSType<'a> {
        TSType::new_ts_tuple_type(
            SPAN,
            self.collect(members.into_iter().map(TSTupleElement::from)),
            &self.ast,
        )
    }

    fn type_parameters(
        &self,
        params: impl IntoIterator<Item = (&'static str, Option<TSType<'a>>)>,
    ) -> oxc_allocator::ArenaBox<'a, TSTypeParameterDeclaration<'a>> {
        let params = self.collect(params.into_iter().map(|(name, bound)| {
            TSTypeParameter::new(
                SPAN,
                self.binding(name),
                bound,
                None,
                false,
                false,
                false,
                &self.ast,
            )
        }));
        TSTypeParameterDeclaration::boxed(SPAN, params, &self.ast)
    }

    fn comparison_function(&self, type_name: &str) -> TSType<'a> {
        let number = |value| {
            TSType::new_ts_literal_type(
                SPAN,
                TSLiteral::new_numeric_literal(SPAN, value, None, &self.ast),
                &self.ast,
            )
        };
        let conditional = TSType::new_ts_conditional_type(
            SPAN,
            self.type_ref(None, "T", []),
            self.type_ref(None, type_name, []),
            number(1.0),
            number(2.0),
            &self.ast,
        );
        let params = FormalParameters::boxed(
            SPAN,
            FormalParameterKind::Signature,
            self.vector(),
            None,
            &self.ast,
        );
        TSType::new_ts_function_type(
            SPAN,
            Some(self.type_parameters([("T", None)])),
            None,
            params,
            TSTypeAnnotation::boxed(SPAN, conditional, &self.ast),
            &self.ast,
        )
    }

    pub(crate) fn checks(
        &self,
        names: impl IntoIterator<Item = (String, String)>,
    ) -> [Statement<'a>; 3] {
        let assert = Statement::new_ts_type_alias_declaration(
            SPAN,
            self.binding("$Check"),
            Some(self.type_parameters([("T", Some(self.boolean(true)))])),
            self.type_ref(None, "T", []),
            false,
            &self.ast,
        );
        let equal = Statement::new_ts_type_alias_declaration(
            SPAN,
            self.binding("$Equal"),
            Some(self.type_parameters([("A", None), ("B", None)])),
            TSType::new_ts_conditional_type(
                SPAN,
                self.comparison_function("A"),
                self.comparison_function("B"),
                self.boolean(true),
                self.boolean(false),
                &self.ast,
            ),
            false,
            &self.ast,
        );
        let checked = self.tuple(names.into_iter().map(|(schema_name, type_name)| {
            let both = self.type_ref(
                None,
                "$Equal",
                [self.inferred(&schema_name), self.expected(&type_name)],
            );
            self.type_ref(None, "$Check", [both])
        }));
        let declaration = Declaration::new_ts_type_alias_declaration(
            SPAN,
            self.binding("$WesleyZodChecks"),
            None,
            checked,
            false,
            &self.ast,
        );
        [
            assert,
            equal,
            Statement::new_export_declaration(SPAN, declaration, &self.ast),
        ]
    }
}
