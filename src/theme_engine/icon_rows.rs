// The build script and runtime must address exactly the same rows, including
// the true Codex session (codex.session may alias the weekly window).
pub const GROUPS: &[(&str, &[&str])] = &[
    ("claude", &["session", "weekly", "model.fable", "credits"]),
    ("antigravity.gemini", &["session", "weekly"]),
    ("antigravity.external", &["session", "weekly"]),
    ("codex", &["five_hour", "weekly", "credits"]),
    ("opencode", &["session", "weekly"]),
    ("cursor", &["session", "weekly"]),
    ("grok", &["weekly", "credits"]),
    ("copilot", &["weekly"]),
];
