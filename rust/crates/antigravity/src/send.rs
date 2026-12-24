//! To start a chat and to write in one. Both are only made ready here. NOT tried on the real app: see PARITY.md.
use crate::server::{Call, Server, CREATE};
use overlay_model::Trouble;
use serde_json::json;
use std::{fmt, fs, path::{Path, PathBuf}, process::{Command, Stdio}};

/// What a new chat starts with. What is empty is left to the app: its usual model, no project, a title of its own.
#[derive(Debug, Clone, Default)]
pub struct NewConversation { pub prompt: String, pub title: String, pub project_id: String, /// flash_lite, flash, pro, or a model's id.
    pub model: String }

/// Send it with `Server::send`. The answer is {"conversation": {"id", ...}}.
pub fn new_conversation(ask: &NewConversation) -> Call {
    let mut body = json!({});
    for (key, value) in [("title", &ask.title), ("projectId", &ask.project_id), ("model", &ask.model)] { if !value.trim().is_empty() { body[key] = value.trim().into(); } }
    if !ask.prompt.trim().is_empty() { body["prompt"] = json!([{ "text": ask.prompt }]); }
    Call { method: CREATE, body }
}

/// A command that is ready to run. It holds the app's key, so it can't be printed.
pub struct Message { command: Command }
impl fmt::Debug for Message { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_struct("Message").field("program", &self.command.get_program()).finish_non_exhaustive() } }
impl Message {
    pub fn program(&self) -> PathBuf { self.command.get_program().into() }
    pub fn args(&self) -> Vec<String> { self.command.get_args().map(|a| a.to_string_lossy().into_owned()).collect() }
    /// Waits for the command, which ends once the app has the words, not once it has answered. Not for the thread that draws.
    pub fn send(mut self) -> Result<(), Trouble> {
        let status = self.command.status().map_err(|e| Trouble::new(format!("Could not start Antigravity's command: {}", e.kind())))?;
        if status.success() { Ok(()) } else { Err(Trouble::new("Antigravity did not take the message")) }
    }
}

/// The program behind `agentapi`. It is started itself: cmd.exe, which runs a .bat, would act on signs like & and % in the words.
pub fn agent_program(gemini: &Path) -> Option<PathBuf> {
    let bin = gemini.join("antigravity").join("bin");
    ["agentapi.bat", "agentapi.cmd", "agentapi"].iter().find_map(|name| {
        let bytes = fs::read(bin.join(name)).ok().filter(|b| b.len() < 64 * 1024)?;
        let text = String::from_utf8(bytes).ok()?;
        // Either "C:\a b\language_server.exe" agentapi %* or exec /opt/language_server agentapi "$@"
        text.lines().filter_map(|l| l.split_once(" agentapi")).find_map(|(before, _)| {
            let before = before.trim_end();
            let path = Path::new(match before.strip_suffix(['"', '\'']) { Some(s) => s.rsplit(['"', '\'']).next()?, None => before.rsplit(' ').next()? });
            (path.file_stem()?.to_str()?.starts_with("language_server") && path.is_absolute() && path.is_file()).then(|| path.to_path_buf())
        })
    })
}

/// `agentapi send-message --as-user <id> <text>`. The app's own scheduler gives this command the server's address and key in these two variables.
pub fn send_message(gemini: &Path, server: &Server, id: &str, text: &str) -> Result<Message, Trouble> {
    let is_id = !id.is_empty() && !id.starts_with('-') && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !is_id { return Err(Trouble::new("This is not an Antigravity chat")); }
    if text.trim().is_empty() || text.contains('\0') { return Err(Trouble::new("There is nothing to send")); }
    // Windows takes 32,767 letters for a whole command.
    if text.encode_utf16().count() > 30_000 { return Err(Trouble::new("This is too long to send")); }
    let program = agent_program(gemini).ok_or_else(|| Trouble::new("Antigravity's command for messages was not found"))?;
    let mut command = Command::new(program);
    command.args(["agentapi", "send-message", "--as-user", id]);
    // Words that start with a dash could be taken for an option.
    if text.starts_with('-') { command.arg(format!(" {text}")); } else { command.arg(text); }
    command.env("ANTIGRAVITY_LS_ADDRESS", format!("127.0.0.1:{}", server.port)).env("ANTIGRAVITY_CSRF_TOKEN", server.token().secret());
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; command.creation_flags(0x0800_0000); } // No window.
    Ok(Message { command })
}
