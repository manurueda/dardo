//! Adapters for the `Model` and `Conversation` ports.

pub mod accounts;
mod advice;
mod anthropic;
pub mod catalog;
mod claude_code;
pub mod claude_process;
mod codex;
mod computer_use;
pub mod counted;
mod endpoint;
mod fake;
pub mod first_model;
mod gemini;
mod json;
mod make;
mod manners;
pub mod offers;
mod openai_compatible;
mod openai_responses;
mod program;
mod prompt;
#[cfg(test)]
mod testing;
mod thinking;
mod thoughts;

pub use make::{make, unknown};
