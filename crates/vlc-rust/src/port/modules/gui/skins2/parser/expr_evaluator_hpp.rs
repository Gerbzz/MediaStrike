//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/parser/expr_evaluator.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/parser/expr_evaluator.hpp` (and `expr_evaluator.cpp`)
//! - Copyright (C) 2004 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>
//! - License: GPL-2.0-or-later

use std::collections::VecDeque;

use crate::prelude::*;

/// Boolean expression operators supported by [`ExprEvaluator`].
pub const EXPR_OPERATORS: [&str; 3] = ["not", "or", "and"];

/// Expression evaluator using Reverse Polish Notation (RPN).
///
/// Mirrors the upstream `ExprEvaluator` class (which derives from `SkinObject`
/// in `modules/gui/skins2/parser/expr_evaluator.hpp`), converting infix boolean
/// expressions with `"not"`, `"or"`, `"and"`, and parentheses into an RPN
/// token queue (`stack`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExprEvaluator {
    /// RPN token queue (mirrors `std::list<std::string> m_stack`).
    stack: VecDeque<String>,
}

impl ExprEvaluator {
    /// Creates an empty `ExprEvaluator`.
    pub fn new() -> Self {
        Self {
            stack: VecDeque::new(),
        }
    }

    /// Returns `true` if `token` is a recognized boolean operator.
    pub fn is_operator(token: &str) -> bool {
        EXPR_OPERATORS.contains(&token)
    }

    /// Clears the RPN stack and parses an infix boolean expression into RPN tokens.
    pub fn parse(&mut self, expr: &str) {
        self.stack.clear();

        let bytes = expr.as_bytes();
        let mut op_stack: Vec<String> = Vec::new();
        let mut begin = 0usize;

        while begin < bytes.len() {
            while begin < bytes.len() && bytes[begin] == b' ' {
                begin += 1;
            }
            if begin >= bytes.len() {
                break;
            }

            if bytes[begin] == b'(' {
                op_stack.push("(".to_owned());
                begin += 1;
            } else if bytes[begin] == b')' {
                while let Some(last_op) = op_stack.pop() {
                    if last_op == "(" {
                        break;
                    }
                    self.stack.push_back(last_op);
                }
                begin += 1;
            } else {
                let mut end = begin;
                while end < bytes.len() && bytes[end] != b' ' && bytes[end] != b')' {
                    end += 1;
                }
                let token = &expr[begin..end];
                begin = end;

                if Self::is_operator(token) {
                    while let Some(top) = op_stack.last() {
                        if !self.has_precedency(token, top) {
                            break;
                        }
                        if let Some(last_op) = op_stack.pop() {
                            self.stack.push_back(last_op);
                        }
                    }
                    op_stack.push(token.to_owned());
                } else {
                    self.stack.push_back(token.to_owned());
                }
            }
        }

        while let Some(last_op) = op_stack.pop() {
            self.stack.push_back(last_op);
        }
    }

    /// Pops and returns the first token from the RPN stack.
    ///
    /// Returns an empty `String` (`""`) when the stack is empty, matching the
    /// upstream C++ `ExprEvaluator::getToken()` contract.
    pub fn get_token(&mut self) -> String {
        self.stack.pop_front().unwrap_or_default()
    }

    /// Pops and returns the first token from the RPN stack, or `None` if empty.
    pub fn pop_token(&mut self) -> Option<String> {
        self.stack.pop_front()
    }

    /// Peeks at the next token in the RPN stack without removing it.
    pub fn peek_token(&self) -> Option<&str> {
        self.stack.front().map(String::as_str)
    }

    /// Returns `true` if the RPN stack is empty.
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// Returns the number of tokens currently in the RPN stack.
    pub fn len(&self) -> usize {
        self.stack.len()
    }

    /// Clears all tokens from the RPN stack.
    pub fn clear(&mut self) {
        self.stack.clear();
    }

    /// Returns a read-only view of the underlying RPN token queue.
    pub fn tokens(&self) -> &VecDeque<String> {
        &self.stack
    }

    /// Returns `true` if `op1` has precedency over `op2`.
    pub fn has_precedency(&self, op1: &str, op2: &str) -> bool {
        if op1 == "(" {
            return true;
        }
        if op1 == "and" {
            return op2 == "or" || op2 == "not";
        }
        if op1 == "or" {
            return op2 == "not";
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_parenthesized_boolean_expression_to_rpn() {
        let mut eval = ExprEvaluator::new();
        eval.parse("(vlc.isPlaying or vlc.isPaused) and (not vlc.isStopped)");

        let mut tokens = Vec::new();
        while let Some(tok) = eval.pop_token() {
            tokens.push(tok);
        }

        assert_eq!(
            tokens,
            vec![
                "vlc.isPlaying",
                "vlc.isPaused",
                "or",
                "vlc.isStopped",
                "not",
                "and",
            ]
        );
        assert_eq!(eval.get_token(), "");
        assert!(eval.is_empty());
    }

    #[test]
    fn precedency_and_reparse_reset_behave_deterministically() {
        let mut eval = ExprEvaluator::new();
        assert!(eval.has_precedency("(", "and"));
        assert!(eval.has_precedency("and", "or"));
        assert!(eval.has_precedency("and", "not"));
        assert!(eval.has_precedency("or", "not"));
        assert!(!eval.has_precedency("not", "or"));
        assert!(!eval.has_precedency("or", "and"));

        eval.parse("a and b");
        assert_eq!(eval.len(), 3);
        eval.parse("x");
        assert_eq!(eval.len(), 1);
        assert_eq!(eval.peek_token(), Some("x"));
        assert_eq!(eval.get_token(), "x");
        assert_eq!(eval.get_token(), "");
    }

    #[test]
    fn empty_and_whitespace_expressions_produce_empty_stack() {
        let mut eval = ExprEvaluator::new();
        eval.parse("");
        assert!(eval.is_empty());
        assert_eq!(eval.get_token(), "");

        eval.parse("     ");
        assert!(eval.is_empty());
        assert_eq!(eval.pop_token(), None);
    }
}
