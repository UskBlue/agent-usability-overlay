//! Windows writes down in its event log when the Claude app starts. This task starts the overlay from that, so nothing runs until then.
//! The overlay closes by itself when Claude has closed. Antigravity's start is not written down: see SETUP.md.
use std::path::{Path, PathBuf};

/// Under the project's first name for good: a new name would leave PCs with two tasks.
pub const NAME: &str = "Claude Usability Overlay";
/// The Claude app, as Windows names its package.
pub const FAMILY: &str = "Claude_pzs8sxrjxfjjc";

pub fn escape(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;") }
fn plain(s: &str) -> String { s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&") }

pub fn xml(program: &Path, user: &str) -> String {
    let log = "Microsoft-Windows-AppModel-Runtime/Admin";
    let query = escape(&format!("<QueryList><Query Id='0' Path='{log}'><Select Path='{log}'>*[System[EventID=201]] and *[EventData[Data[@Name='ApplicationName']='{FAMILY}!Claude']]</Select></Query></QueryList>"));
    let (what, folder) = (escape(&program.to_string_lossy()), escape(&program.parent().unwrap_or(program).to_string_lossy()));
    format!(r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts the Agent Usability Overlay when the Claude app starts.</Description></RegistrationInfo>
  <Triggers><EventTrigger><Subscription>{query}</Subscription></EventTrigger></Triggers>
  <Principals><Principal id="Me"><UserId>{}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings><MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>
  <Actions Context="Me"><Exec><Command>{what}</Command><WorkingDirectory>{folder}</WorkingDirectory></Exec></Actions>
</Task>"#, escape(user))
}

/// The program a task starts, from its definition.
pub fn program(xml: &str) -> Option<PathBuf> {
    let from = xml.find("<Command>")? + 9;
    let to = from + xml[from..].find("</Command>")?;
    Some(PathBuf::from(plain(xml[from..to].trim()).trim_matches('"'))).filter(|p| p.is_absolute())
}
