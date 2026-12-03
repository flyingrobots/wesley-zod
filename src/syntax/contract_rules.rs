use oxc_ast::ast::{
    Argument, Expression, FormalParameterKind, FormalParameters, ImportDeclarationSpecifier,
    ImportOrExportKind, ModuleExportName, Statement, TSType, TSTypeAnnotation,
    TSTypeParameterInstantiation,
};
use oxc_span::SPAN;
use oxc_syntax::operator::{BinaryOperator as Bin, LogicalOperator, UnaryOperator as Un};

use super::{Syntax, ZOD};

impl<'a> Syntax<'a> {
    pub(crate) fn format_import(&self, module: &str) -> Statement<'a> {
        let specifier = ImportDeclarationSpecifier::new_import_specifier(
            SPAN,
            ModuleExportName::new_identifier_name(SPAN, self.ident("checkFormat"), &self.ast),
            self.binding("$checkFormat"),
            ImportOrExportKind::Value,
            &self.ast,
        );
        Statement::new_import_declaration(
            SPAN,
            Some(self.collect([specifier])),
            self.text(module),
            None,
            None,
            ImportOrExportKind::Value,
            &self.ast,
        )
    }

    pub(crate) fn formatted_value(&self, format: &str) -> Expression<'a> {
        let check = self.invoke(
            self.identifier("$checkFormat"),
            [self.string(format), self.identifier("value")],
        );
        let check = self.arrow([self.parameter("value", None)], check, None);
        self.call(
            self.zod("string", []),
            "refine",
            [check, self.string(format)],
        )
    }

    pub(crate) fn preserve_contract_value(&self) -> Statement<'a> {
        let predicate_type = self.predicate_type();
        let shape = self.type_ref(None, "T", []);
        let params = FormalParameters::boxed(
            SPAN,
            FormalParameterKind::ArrowFormalParameters,
            self.collect([
                self.parameter("schema", Some(shape)),
                self.parameter("check", Some(predicate_type)),
            ]),
            None,
            &self.ast,
        );
        let validation = self.and(
            self.schema_matches(self.identifier("schema"), self.identifier("value")),
            self.invoke(self.identifier("check"), [self.identifier("value")]),
        );
        let output = self.type_ref(Some(ZOD), "output", [self.type_ref(None, "T", [])]);
        let custom = self.custom_check(output, validation);
        let wrapper = Expression::new_arrow_function_expression(
            SPAN,
            false,
            Some(self.type_parameters([("T", Some(self.type_ref(Some(ZOD), "ZodType", [])))])),
            params,
            None,
            custom.into(),
            &self.ast,
        );
        self.constant("$preserve", wrapper)
    }

    pub(crate) fn contract_conjunction(&self, branches: &[String]) -> Expression<'a> {
        let output = match branches {
            [name] => self.inferred(name),
            _ => TSType::new_ts_intersection_type(
                SPAN,
                self.collect(branches.iter().map(|name| self.inferred(name))),
                &self.ast,
            ),
        };
        let checks = branches
            .iter()
            .map(|name| self.schema_matches(self.identifier(name), self.identifier("value")))
            .collect();
        self.custom_check(output, self.all_rules(checks))
    }

    pub(crate) fn preserve_value(
        &self,
        schema: Expression<'a>,
        check: Expression<'a>,
    ) -> Expression<'a> {
        self.invoke(
            self.identifier("$preserve"),
            [schema, self.value_arrow(check, self.boolean_type())],
        )
    }

    pub(crate) fn schema_matches(
        &self,
        schema: Expression<'a>,
        value: Expression<'a>,
    ) -> Expression<'a> {
        self.member(self.call(schema, "safeParse", [value]), "success")
    }

    pub(crate) fn conditional_rule(
        &self,
        test: Expression<'a>,
        consequent: Expression<'a>,
        alternate: Expression<'a>,
    ) -> Expression<'a> {
        Expression::new_conditional_expression(SPAN, test, consequent, alternate, &self.ast)
    }

    pub(crate) fn all_rules(&self, rules: Vec<Expression<'a>>) -> Expression<'a> {
        rules
            .into_iter()
            .reduce(|left, right| self.and(left, right))
            .unwrap_or_else(|| self.boolean_value(true))
    }

    pub(crate) fn any_rule(&self, rules: Vec<Expression<'a>>) -> Expression<'a> {
        rules
            .into_iter()
            .reduce(|left, right| self.or(left, right))
            .unwrap_or_else(|| self.boolean_value(false))
    }

    pub(crate) fn one_rule(&self, rules: Vec<Expression<'a>>) -> Expression<'a> {
        let passing = self.call(self.array(rules), "filter", [self.global("Boolean")]);
        self.binary(
            self.member(passing, "length"),
            Bin::StrictEquality,
            self.numeric_value(1.0),
        )
    }

    pub(crate) fn not_rule(&self, rule: Expression<'a>) -> Expression<'a> {
        Expression::new_unary_expression(SPAN, Un::LogicalNot, rule, &self.ast)
    }

    pub(crate) fn field_present(&self, name: &str) -> Expression<'a> {
        self.and(self.is_record(), self.has_own_field(name))
    }

    pub(crate) fn field_absent(&self, name: &str) -> Expression<'a> {
        self.and(self.is_record(), self.not_rule(self.has_own_field(name)))
    }

    pub(crate) fn field_rule(
        &self,
        name: &str,
        optional: bool,
        schema: Expression<'a>,
    ) -> Expression<'a> {
        let field = self.call(
            self.global("Reflect"),
            "get",
            [self.identifier("value"), self.string(name)],
        );
        self.and(
            self.is_record(),
            self.conditional_rule(
                self.has_own_field(name),
                self.schema_matches(schema, field),
                self.boolean_value(optional),
            ),
        )
    }

    /// A tagged structural key prevents array values from colliding with object entries.
    pub(crate) fn json_value_key(&self) -> Statement<'a> {
        let arrays = self.call(
            self.identifier("value"),
            "map",
            [self.identifier("$jsonKey")],
        );
        let keys = self.call(self.global("Object"), "keys", [self.identifier("value")]);
        let keys = self.call(keys, "sort", []);
        let property = self.call(
            self.global("Reflect"),
            "get",
            [self.identifier("value"), self.identifier("key")],
        );
        let encoded = self.invoke(self.identifier("$jsonKey"), [property]);
        let entry = self.arrow(
            [self.parameter("key", None)],
            self.array([self.identifier("key"), encoded]),
            None,
        );
        let entries = self.call(keys, "map", [entry]);
        let tagged = self.object(self.collect([self.property("entries", entries)]));
        let mapping = self.conditional_rule(self.is_object(), tagged, self.identifier("value"));
        let mapping = self.conditional_rule(self.is_array(), arrays, mapping);
        self.constant(
            "$jsonKey",
            self.value_arrow(mapping, TSType::new_ts_unknown_keyword(SPAN, &self.ast)),
        )
    }

    pub(crate) fn unique_array(&self, schema: Expression<'a>) -> Expression<'a> {
        let key = self.invoke(self.identifier("$jsonKey"), [self.identifier("item")]);
        let encoded = self.call(self.global("JSON"), "stringify", [key]);
        let entry = self.arrow([self.parameter("item", None)], encoded, None);
        let keys = self.call(self.identifier("value"), "map", [entry]);
        let set = Expression::new_new_expression(
            SPAN,
            self.global("Set"),
            None,
            self.collect([Argument::from(keys)]),
            &self.ast,
        );
        let unique = self.binary(
            self.member(set, "size"),
            Bin::StrictEquality,
            self.member(self.identifier("value"), "length"),
        );
        self.preserve_value(schema, self.and(self.is_array(), unique))
    }

    fn invoke(
        &self,
        callee: Expression<'a>,
        args: impl IntoIterator<Item = Expression<'a>>,
    ) -> Expression<'a> {
        Expression::new_call_expression(
            SPAN,
            callee,
            None,
            self.collect(args.into_iter().map(Argument::from)),
            false,
            &self.ast,
        )
    }

    fn custom_check(&self, output: TSType<'a>, check: Expression<'a>) -> Expression<'a> {
        let generic = TSTypeParameterInstantiation::boxed(SPAN, self.collect([output]), &self.ast);
        Expression::new_call_expression(
            SPAN,
            self.member(self.identifier(ZOD), "custom"),
            Some(generic),
            self.collect([Argument::from(self.value_arrow(check, self.boolean_type()))]),
            false,
            &self.ast,
        )
    }

    fn predicate_type(&self) -> TSType<'a> {
        let params = FormalParameters::boxed(
            SPAN,
            FormalParameterKind::Signature,
            self.collect([self.parameter(
                "value",
                Some(TSType::new_ts_unknown_keyword(SPAN, &self.ast)),
            )]),
            None,
            &self.ast,
        );
        TSType::new_ts_function_type(
            SPAN,
            None,
            None,
            params,
            TSTypeAnnotation::boxed(SPAN, self.boolean_type(), &self.ast),
            &self.ast,
        )
    }

    fn boolean_type(&self) -> TSType<'a> {
        TSType::new_ts_boolean_keyword(SPAN, &self.ast)
    }

    fn has_own_field(&self, name: &str) -> Expression<'a> {
        self.call(
            self.global("Object"),
            "hasOwn",
            [self.identifier("value"), self.string(name)],
        )
    }

    fn is_record(&self) -> Expression<'a> {
        self.and(self.is_object(), self.not_rule(self.is_array()))
    }

    fn is_array(&self) -> Expression<'a> {
        self.call(self.global("Array"), "isArray", [self.identifier("value")])
    }

    fn is_object(&self) -> Expression<'a> {
        let kind =
            Expression::new_unary_expression(SPAN, Un::Typeof, self.identifier("value"), &self.ast);
        self.and(
            self.binary(kind, Bin::StrictEquality, self.string("object")),
            self.binary(
                self.identifier("value"),
                Bin::StrictInequality,
                Expression::new_null_literal(SPAN, &self.ast),
            ),
        )
    }

    fn global(&self, name: &str) -> Expression<'a> {
        self.member(self.identifier("globalThis"), name)
    }

    fn or(&self, left: Expression<'a>, right: Expression<'a>) -> Expression<'a> {
        Expression::new_logical_expression(SPAN, left, LogicalOperator::Or, right, &self.ast)
    }
}
