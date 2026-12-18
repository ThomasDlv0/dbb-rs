//! Serveur DBB : comptes et synchronisation des fiches entre ordinateurs.
//!
//! Chaque ordinateur garde sa base locale et échange ses modifications avec le serveur
//! (`POST /api/v1/sync`). Le serveur tourne derrière nginx, qui s'occupe du HTTPS, et
//! range les fiches dans PostgreSQL. Les comptes sont créés par l'administrateur avec
//! `dbb-server user add` : personne ne peut s'inscrire seul.

pub mod api;
pub mod auth;
pub mod db;
pub mod files;
