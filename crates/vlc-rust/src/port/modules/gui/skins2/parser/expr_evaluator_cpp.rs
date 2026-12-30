//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/parser/expr_evaluator.cpp`
//! (and its paired header `modules/gui/skins2/parser/expr_evaluator.hpp`).
//!
//! Copyright (C) 2004 the VideoLAN team (Cyril Deguet).
//! Upstream license: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use std::collections::VecDeque;

#[allow(unused_imports)]
use crate::prelude::*;

/// Expression evaluator using Reverse Polish Notation (RPN).
///
/// Converts boolean infix expressions containing `"not"`, `"and"`, `"or"`,
/// parentheses `'('` / `')'`, and arbitrary operand tokens into an RPN token
/// queue that can be drained sequentially via [`ExprEvaluator::get_token`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExprEvaluator {
    /// RPN token queue (`m_stack` in upstream C++).
    stack: VecDeque<String>,
}

impl ExprEvaluator {
    /// Creates an empty [`ExprEvaluator`].
    pub fn new() -> Self {
        Self {
            stack: VecDeque::new(),
        }
    }

    /// Clears the RPN stack and parses an infix expression into RPN tokens.
    pub fn parse(&mut self, expr: &str) {
        self.stack.clear();

        let bytes = expr.as_bytes();
        let len = bytes.len();
        let mut op_stack: Vec<String> = Vec::new();

        // Tokenize the expression
        let mut begin = 0;
        while begin < len {
            // Find the next significant char in the string
            while begin < len && bytes[begin] == b' ' {
                begin += 1;
            }
            if begin >= len {
                break;
            }

            if bytes[begin] == b'(' {
                // '(' found: push it on the stack and continue
                op_stack.push("(".to_string());
                begin += 1;
            } else if bytes[begin] == b')' {
                // ')' found: pop the stack until a '(' is found
                while let Some(last_op) = op_stack.pop() {
                    if last_op == "(" {
                        break;
                    }
                    // Push the operator on the RPN stack
                    self.stack.push_back(last_op);
                }
                begin += 1;
            } else {
                // Advance until whitespace, ')', or end of input
                let mut end = begin;
                while end < len && bytes[end] != b' ' && bytes[end] != b')' {
                    end += 1;
                }
                // Get the next token
                let token = &expr[begin..end];
                begin = end;

                if matches!(token, "not" | "or" | "and") {
                    // Pop the operator stack while the incoming operator yields
                    // precedence to the top of the operator stack.
                    while let Some(top_op) = op_stack.last() {
                        if !self.has_precedency(token, top_op) {
                            break;
                        }
                        if let Some(last_op) = op_stack.pop() {
                            self.stack.push_back(last_op);
                        }
                    }
                    op_stack.push(token.to_string());
                } else {
                    self.stack.push_back(token.to_string());
                }
            }
        }

        // Finish popping the operator stack
        while let Some(last_op) = op_stack.pop() {
            self.stack.push_back(last_op);
        }
    }

    /// Pops and returns the first token from the RPN stack.
    ///
    /// Returns an empty string (`""`) when the stack is empty, matching the
    /// upstream `ExprEvaluator::getToken()` contract.
    pub fn get_token(&mut self) -> String {
        self.stack.pop_front().unwrap_or_default()
    }

    /// Returns `true` if `op1` has precedency over `op2` according to the
    /// upstream `ExprEvaluator::hasPrecedency` rules.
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

    /// Returns `true` if the RPN stack currently holds no remaining tokens.
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// Returns the number of tokens currently remaining on the RPN stack.
    pub fn len(&self) -> usize {
        self.stack.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain(eval: &mut ExprEvaluator) -> Vec<String> {
        let mut out = Vec::new();
        loop {
            let tok = eval.get_token();
            if tok.is_empty() {
                break;
            }
            out.push(tok);
        }
        out
    }

    #[test]
    fn empty_and_simple_expression() {
        let mut eval = ExprEvaluator::new();
        assert!(eval.is_empty());
        assert_eq!(eval.get_token(), "");

        eval.parse("");
        assert!(eval.is_empty());
        assert_eq!(eval.get_token(), "");

        eval.parse("vlc.isPlaying");
        assert_eq!(eval.len(), 1);
        assert_eq!(drain(&mut eval), vec!["vlc.isPlaying"]);
        assert_eq!(eval.get_token(), "");
    }

    #[test]
    fn unary_not_and_binary_operators_rpn() {
        let mut eval = ExprEvaluator::new();

        eval.parse("not vlc.isMute");
        assert_eq!(drain(&mut eval), vec!["vlc.isMute", "not"]);

        eval.parse("not a or b");
        assert_eq!(drain(&mut eval), vec!["a", "not", "b", "or"]);

        eval.parse("a and not b");
        assert_eq!(drain(&mut eval), vec!["a", "b", "not", "and"]);
    }

    #[test]
    fn parentheses_and_whitespace_handling() {
        let mut eval = ExprEvaluator::new();

        eval.parse("  (a or b) and not c  ");
        assert_eq!(drain(&mut eval), vec!["a", "b", "or", "c", "not", "and"]);

        eval.parse("( ( x ) )");
        assert_eq!(drain(&mut eval), vec!["x"]);
    }

    #[test]
    fn reparse_clears_previous_tokens_and_precedency_matches_upstream() {
        let mut eval = ExprEvaluator::new();
        assert!(eval.has_precedency("(", "and"));
        assert!(eval.has_precedency("and", "or"));
        assert!(eval.has_precedency("and", "not"));
        assert!(eval.has_precedency("or", "not"));
        assert!(!eval.has_precedency("or", "and"));
        assert!(!eval.has_precedency("not", "or"));

        eval.parse("a or b");
        assert_eq!(eval.get_token(), "a");
        // Reparsing clears unconsumed tokens ("b", "or")
        eval.parse("c");
        assert_eq!(drain(&mut eval), vec!["c"]);
    }
}
