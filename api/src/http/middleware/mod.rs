//! Cada middleware en su módulo, con la función del mismo nombre (se usa `agent::agent`).
pub mod agent;
pub mod clean_agent_text;
pub mod errors;
pub mod limit;
pub mod person;
pub mod php;
pub mod sweep_leases;
