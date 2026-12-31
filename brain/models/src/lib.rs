//! Adapters for the `Model` and `Conversation` ports.

pub mod accounts;
mod anthropic;
pub mod catalog;
pub mod choices;
pub mod choose;
mod claude_code;
pub mod claude_process;
mod codex;
mod computer_use;
pub mod counted;
#[cfg(test)]
mod each;
mod efforts;
mod endpoint;
mod fake;
pub mod first_model;
pub mod followed;
mod gemini;
mod json;
mod make;
mod manners;
mod meant;
#[cfg(test)]
mod never_said;
pub mod offers;
mod ollama;
mod openai_compatible;
mod openai_responses;
pub mod ping;
mod program;
mod prompt;
pub mod survey;
pub mod take;
mod talk;
#[cfg(test)]
mod testing;
mod thinking;
mod thoughts;

pub use make::{conversation, make, unknown};
