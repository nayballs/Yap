//! **OpenAI's Codex, the person's own** (19 Dec 2026, the maintainer, with a
//! ChatGPT plan now: a Code chat on ChatGPT "should be prioritizing their own
//! agents" — it had sent a Claude Code agent). Yap drives the person's own
//! installed Codex CLI, unmodified, on their own ChatGPT sign-in, as it drives
//! their own Claude Code (`claude_code.rs`): `codex app-server`, the
//! long-lived JSON-RPC process OpenAI's own IDE extension, Codex app and SDK
//! use (`codex exec` is a thin wrapper round it, and can't ask anything).
//!
//! - [`cli`]: finding Codex (`codex.exe` itself, never the npm `.cmd` shim),
//!   its version, whether it's signed in (`codex login status`, its exit code
//!   only: nothing it prints is kept).
//! - [`rpc`]: one app-server process, its requests, notifications and the
//!   requests it makes of Yap (approvals), over stdin and stdout.
//! - [`limits`]: the plan's limits (`account/rateLimits/read`: a window's used
//!   percent and when it resets), cached, for Chat's usage and the carry-on
//!   after a limit (`agents/carry_on.rs`).
//!
//! A Code chat's turns through it: `agents/codex_run.rs`. Yap never reads
//! Codex's own credentials (`~/.codex/auth.json`) or its session files: a
//! thread is resumed by its id through app-server. How it works:
//! docs/architecture/ai-models.md, "The Codex engine".

pub mod cli;
#[cfg(debug_assertions)]
pub mod fake;
pub mod limits;
pub mod rpc;
