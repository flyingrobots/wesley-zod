use oxc_allocator::{Allocator, ArenaVec};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingIdentifier, BindingPattern, Declaration, Expression,
    FormalParameterKind, FormalParameters, IdentifierName, ImportDeclarationSpecifier,
    ImportOrExportKind, ModuleExportName, ObjectPropertyKind, Program, PropertyKey, Statement,
    StringLiteral, TSLiteral, TSQualifiedName, TSTupleElement, TSType, TSTypeAnnotation,
    TSTypeName, TSTypeParameter, TSTypeParameterDeclaration, TSTypeParameterInstantiation,
    TSTypeQueryExprName, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast::builder::AstBuilder;
use oxc_codegen::Codegen;
use oxc_span::{SPAN, SourceType};
use oxc_str::{Ident, JSStr};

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

    pub(crate) fn imports(&self, types_module: &str) -> [Statement<'a>; 2] {
        let zod = ImportDeclarationSpecifier::new_import_specifier(
            SPAN,
            ModuleExportName::new_identifier_name(SPAN, self.ident("z"), &self.ast),
            self.binding(ZOD),
            ImportOrExportKind::Value,
            &self.ast,
        );
        let types = ImportDeclarationSpecifier::new_import_namespace_specifier(
            SPAN,
            self.binding(TYPES),
            &self.ast,
        );
        [
            Statement::new_import_declaration(
                SPAN,
                Some(self.collect([zod])),
                self.text("zod"),
                None,
                None,
                ImportOrExportKind::Value,
                &self.ast,
            ),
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
        let callee = Expression::new_static_member_expression(
            SPAN,
            object,
            self.name(method),
            false,
            &self.ast,
        );
        Expression::new_call_expression(
            SPAN,
            callee,
            None,
            self.collect(args.into_iter().map(Argument::from)),
            false,
            &self.ast,
        )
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

    pub(crate) fn schema(&self, name: &str, value: Expression<'a>) -> Statement<'a> {
        let pattern = BindingPattern::new_binding_identifier(SPAN, self.ident(name), &self.ast);
        let entry = VariableDeclarator::new(SPAN, pattern, None, Some(value), false, &self.ast);
        let declaration = Declaration::new_variable_declaration(
            SPAN,
            VariableDeclarationKind::Const,
            self.collect([entry]),
            false,
            &self.ast,
        );
        Statement::new_export_declaration(SPAN, declaration, &self.ast)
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

    fn assignable(&self, left: TSType<'a>, right: TSType<'a>, yes: TSType<'a>) -> TSType<'a> {
        TSType::new_ts_conditional_type(
            SPAN,
            self.tuple([left]),
            self.tuple([right]),
            yes,
            self.boolean(false),
            &self.ast,
        )
    }

    pub(crate) fn checks(
        &self,
        names: impl IntoIterator<Item = (String, String)>,
    ) -> [Statement<'a>; 2] {
        let param = TSTypeParameter::new(
            SPAN,
            self.binding("T"),
            Some(self.boolean(true)),
            None,
            false,
            false,
            false,
            &self.ast,
        );
        let params = TSTypeParameterDeclaration::boxed(SPAN, self.collect([param]), &self.ast);
        let assert = Statement::new_ts_type_alias_declaration(
            SPAN,
            self.binding("$Check"),
            Some(params),
            self.type_ref(None, "T", []),
            false,
            &self.ast,
        );
        let checked = self.tuple(names.into_iter().map(|(schema_name, type_name)| {
            let back = self.assignable(
                self.expected(&type_name),
                self.inferred(&schema_name),
                self.boolean(true),
            );
            let both =
                self.assignable(self.inferred(&schema_name), self.expected(&type_name), back);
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
            Statement::new_export_declaration(SPAN, declaration, &self.ast),
        ]
    }
}
