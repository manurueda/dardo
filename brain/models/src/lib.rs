//! Adapters for the `Model` and `Conversation` ports.

pub mod accounts;
mod advice;
mod anthropic;
pub mod catalog;
pub mod choose;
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
pub mod ping;
mod program;
mod prompt;
pub mod survey;
pub mod take;
#[cfg(test)]
mod testing;
mod thinking;
mod thoughts;

pub use make::{make, unknown};
