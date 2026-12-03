use oxc_ast::ast::{Expression, TSType};
use oxc_span::SPAN;
use oxc_syntax::operator::{BinaryOperator as Bin, UnaryOperator};

use super::Syntax;
use crate::contract::{LengthBounds, NumberBounds, NumberKind, Pattern};

impl<'a> Syntax<'a> {
    pub(crate) fn numeric_value(&self, value: f64) -> Expression<'a> {
        let literal = Expression::new_numeric_literal(SPAN, value.abs(), None, &self.ast);
        if value.is_sign_negative() {
            Expression::new_unary_expression(SPAN, UnaryOperator::UnaryNegation, literal, &self.ast)
        } else {
            literal
        }
    }

    pub(crate) fn boolean_value(&self, value: bool) -> Expression<'a> {
        Expression::new_boolean_literal(SPAN, value, &self.ast)
    }

    pub(crate) fn contract_number(&self, kind: NumberKind, bounds: NumberBounds) -> Expression<'a> {
        let mut schema = self.zod("number", []);
        for (method, limit) in [("min", bounds.minimum), ("max", bounds.maximum)] {
            if let Some(limit) = limit {
                schema = self.call(schema, method, [self.numeric_value(limit)]);
            }
        }
        if matches!(kind, NumberKind::Integer) {
            let number = self.member(self.identifier("globalThis"), "Number");
            self.call(schema, "refine", [self.member(number, "isInteger")])
        } else {
            schema
        }
    }

    pub(crate) fn contract_array(
        &self,
        element: Expression<'a>,
        bounds: LengthBounds,
    ) -> Expression<'a> {
        let mut schema = self.zod("array", [element]);
        for (method, limit) in [("min", bounds.minimum), ("max", bounds.maximum)] {
            if let Some(limit) = limit {
                schema = self.call(schema, method, [self.numeric_value(f64::from(limit))]);
            }
        }
        schema
    }

    pub(crate) fn contract_text(
        &self,
        pattern: Option<Pattern<'_>>,
        bounds: LengthBounds,
    ) -> Expression<'a> {
        let mut schema = match pattern {
            Some(pattern) => self.string_matching(pattern.source, pattern.flags),
            None => self.zod("string", []),
        };
        for (operator, bound) in [
            (Bin::GreaterEqualThan, bounds.minimum),
            (Bin::LessEqualThan, bounds.maximum),
        ] {
            if let Some(bound) = bound {
                schema = self.call(schema, "refine", [self.code_point_bound(operator, bound)]);
            }
        }
        schema
    }

    fn code_point_bound(&self, operator: Bin, bound: u32) -> Expression<'a> {
        let array = self.member(self.identifier("globalThis"), "Array");
        let code_points = self.call(array, "from", [self.identifier("value")]);
        let length = self.member(code_points, "length");
        let predicate = self.binary(length, operator, self.numeric_value(f64::from(bound)));
        let text = TSType::new_ts_string_keyword(SPAN, &self.ast);
        self.arrow([self.parameter("value", Some(text))], predicate, None)
    }
}
