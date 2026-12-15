//! A2APeer — a self-hosted hub where people and their agents collaborate.
//!
//! Layering:
//! - [`domain`]   — plain data types and pure business rules (no I/O).
//! - [`services`] — use-cases with permission checks; the single source of truth.
//! - [`http`]     — REST API for the web dashboard (thin adapters over services).
//! - [`mcp`]      — Model Context Protocol server for agents (thin adapters over services).

pub mod auth;
pub mod config;
pub mod domain;
pub mod error;
pub mod http;
pub mod mcp;
pub mod services;
pub mod state;

pub use error::{AppError, AppResult};
pub use state::AppState;
