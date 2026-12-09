//! The Docker game server runtime: provisioning containers from game templates on this host,
//! power actions, console and log streaming, resource stats, files, and backups.
//!
//! The runtime owns container state. Persist only lifecycle facts on `Server` (its status and
//! `container_id`); whether a container is running is read from Docker, never stored.
