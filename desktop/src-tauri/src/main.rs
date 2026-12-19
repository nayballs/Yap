// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `yap.exe mcp`: the MCP server AI apps launch (mcp.rs). It speaks over
    // the stdin/stdout pipes they hand it, which a GUI-subsystem exe inherits
    // like any other (and it never flashes a console window), and exits when
    // they hang up, without starting any of the app.
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "mcp") {
        std::process::exit(yap_lib::run_mcp_server());
    }
    // `yap.exe diarize`: the speaker-diarization engine a meeting recording
    // starts as a child (diarize.rs): audio in on stdin, JSON lines out on
    // stdout, NeMo-Speech.cpp's own DLLs loaded in this process only.
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "diarize") {
        std::process::exit(yap_lib::run_diarize_child());
    }
    // `yap.exe fake-claude <script.jsonl> …` (debug builds): a stand-in for
    // Claude Code replaying a script (ai/claude_code/fake.rs), for tests
    // that point YAP_CLAUDE_EXE at this exe. stdin/stdout only.
    #[cfg(debug_assertions)]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "fake-claude") {
        std::process::exit(yap_lib::run_fake_claude());
    }
    // `yap.exe fake-codex <script.jsonl> …` (debug builds): a stand-in for
    // the person's Codex (ai/codex/fake.rs), for tests. stdin/stdout only.
    #[cfg(debug_assertions)]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "fake-codex") {
        std::process::exit(yap_lib::run_fake_codex());
    }
    // `yap.exe fake-gh <script.json> …` (debug builds): a stand-in for
    // GitHub's gh answering from a script (agents/prs/fake.rs), for tests.
    #[cfg(debug_assertions)]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "fake-gh") {
        std::process::exit(yap_lib::run_fake_gh());
    }
    // `yap.exe lab-gh <gh.exe> …` (debug builds): Yap Lab's read-only gh —
    // only `gh pr list` / `gh pr view` on Yap's own public repository
    // (agents/prs/lab.rs), anything else refused before gh starts.
    #[cfg(debug_assertions)]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "lab-gh") {
        std::process::exit(yap_lib::run_lab_gh());
    }
    // `yap.exe eval …` (debug builds): the model evaluation harness
    // (eval.rs, docs/model-evals.md): real models through Chat's own code,
    // nothing launched, logs per run. No window, tray or hook.
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "eval") {
        std::process::exit(yap_lib::run_eval());
    }
    // `yap.exe bench …`: time speech-to-text, AI cleanup and a cold start on
    // this PC and write a shareable report (bench.rs, docs/benchmarks.md).
    // Reads Yap's models, writes nothing of Yap's. No window, tray or hook.
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "bench") {
        std::process::exit(yap_lib::run_bench());
    }
    // `yap.exe call-dump …`: record a call window's UI Automation tree to
    // a file, read only, for teaching Yap how a call app shows who's
    // talking (speakers/call_ui.rs). No window, tray or hook.
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "call-dump") {
        std::process::exit(yap_lib::run_call_dump());
    }
    // `yap.exe snip-dump …` (debug builds): capture every monitor, time it
    // and write the PNGs to a folder — the snip's spike (snip/dump.rs).
    // Read only; no window, tray or hook.
    #[cfg(debug_assertions)]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "snip-dump") {
        std::process::exit(yap_lib::run_snip_dump());
    }
    // `yap.exe record-dump …` (debug builds): the screen recorder checked on
    // a test window of its own (recording/dump.rs). No window of Yap's.
    #[cfg(debug_assertions)]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "record-dump") {
        std::process::exit(yap_lib::run_record_dump());
    }
    // `yap.exe record-replay …` (debug builds): which frames a recording
    // keeps, run again on a video's frames from stdin (recording/replay.rs).
    #[cfg(debug_assertions)]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "record-replay") {
        std::process::exit(yap_lib::run_record_replay());
    }
    // `yap.exe partials-dump …` (debug builds): the live preview replayed on
    // recordings (dictation/partials/dump.rs). Reads the model and the audio.
    #[cfg(debug_assertions)]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "partials-dump") {
        std::process::exit(yap_lib::run_partials_dump());
    }
    // `yap.exe dictation-check collect|run <dir> …` (debug builds): your own
    // dictations as a test set for speech-to-text and cleanup
    // (dictation/check.rs). Reads Yap's data; writes only <dir>.
    #[cfg(debug_assertions)]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "dictation-check") {
        std::process::exit(yap_lib::run_dictation_check());
    }
    yap_lib::run()
}
