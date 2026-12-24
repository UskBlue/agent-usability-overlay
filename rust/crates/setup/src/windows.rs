//! The real PC.
use crate::system::{Places, Program, Ran, System, Tone, Turn};
use overlay_model::Trouble;
use std::{env, io::IsTerminal, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};
use windows::core::{Interface, BSTR, HSTRING, PCWSTR, PWSTR, VARIANT};
use windows::Wdk::System::SystemServices::RtlGetVersion;
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
    Security::Authentication::Identity::{GetUserNameExW, NameSamCompatible},
    Storage::Packaging::Appx::FindPackagesByPackageFamily,
    System::{
        Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED},
        Console::{GetConsoleMode, GetStdHandle, SetConsoleMode, CONSOLE_MODE, ENABLE_VIRTUAL_TERMINAL_PROCESSING, STD_OUTPUT_HANDLE},
        Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
        SystemInformation::{GetLocalTime, OSVERSIONINFOW},
        TaskScheduler::{ITaskFolder, ITaskService, TaskScheduler, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN},
        Threading::{CreateMutexW, GetExitCodeProcess, GetProcessId, OpenProcess, QueryFullProcessImageNameW, ReleaseMutex, TerminateProcess, WaitForSingleObject, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE},
    },
    UI::{Shell::{IShellLinkW, ShellExecuteExW, ShellLink, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW}, WindowsAndMessaging::SW_SHOWNORMAL},
};

pub struct Windows { places: Places, has_color: bool }

struct Com(bool);
impl Com { fn new() -> Com { Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok()) } }
impl Drop for Com { fn drop(&mut self) { if self.0 { unsafe { CoUninitialize() } } } }

struct Owned(HANDLE);
impl Drop for Owned { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }

struct Mutex(Owned);
impl Drop for Mutex { fn drop(&mut self) { unsafe { let _ = ReleaseMutex(self.0 .0); } } }

fn ms(t: Duration) -> u32 { t.as_millis().min(u32::MAX as u128 - 1) as u32 }
fn trouble(what: &str) -> impl Fn(windows::core::Error) -> Trouble + '_ { move |e| Trouble::new(format!("{what}: {}", e.message())) }

impl Windows {
    pub fn new() -> Result<Windows, Trouble> {
        let folder = |name: &str| env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute()).ok_or_else(|| Trouble::new(format!("Windows didn't tell where {name} is")));
        let places = Places { home: folder("USERPROFILE")?, local: folder("LOCALAPPDATA")?, roaming: folder("APPDATA")?, path: env::var_os("PATH").map(|p| env::split_paths(&p).collect()).unwrap_or_default() };
        let has_color = std::io::stdout().is_terminal() && unsafe {
            let mut mode = CONSOLE_MODE::default();
            GetStdHandle(STD_OUTPUT_HANDLE).is_ok_and(|h| GetConsoleMode(h, &mut mode).is_ok() && SetConsoleMode(h, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING).is_ok())
        };
        Ok(Windows { places, has_color })
    }
    fn tasks() -> windows::core::Result<ITaskFolder> {
        unsafe {
            let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            let none = VARIANT::default();
            service.Connect(&none, &none, &none, &none)?;
            service.GetFolder(&BSTR::from("\\"))
        }
    }
}

impl System for Windows {
    fn places(&self) -> Places { self.places.clone() }
    fn say(&self, tone: Tone, words: &str) {
        let color = match tone { Tone::Plain => "", Tone::Title => "\x1b[96m", Tone::Good => "\x1b[92m", Tone::Warning => "\x1b[93m" };
        if self.has_color && !color.is_empty() { println!("{color}{words}\x1b[0m") } else { println!("{words}") }
    }
    fn is_supported(&self) -> bool {
        let mut v = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
        cfg!(target_pointer_width = "64") && unsafe { RtlGetVersion(&mut v) }.is_ok() && v.dwMajorVersion >= 10
    }
    fn is_claude_packaged(&self) -> bool {
        let (mut count, mut long) = (0, 0);
        unsafe { let _ = FindPackagesByPackageFamily(&HSTRING::from(crate::task::FAMILY), 0x10, &mut count, None, &mut long, PWSTR::null(), None); }
        count > 0
    }
    fn user(&self) -> String {
        let mut name = [0u16; 512];
        let mut n = name.len() as u32;
        if unsafe { GetUserNameExW(NameSamCompatible, PWSTR(name.as_mut_ptr()), &mut n) }.as_bool() { return String::from_utf16_lossy(&name[..n as usize]); }
        format!("{}\\{}", env::var("USERDOMAIN").unwrap_or_default(), env::var("USERNAME").unwrap_or_default())
    }
    fn local_time(&self) -> String {
        let t = unsafe { GetLocalTime() };
        format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
    }
    fn programs(&self, name: &str) -> Vec<Program> {
        let mut found = Vec::new();
        unsafe {
            let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(Owned) else { return found };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(all.0, &mut e).is_ok();
            while more {
                let long = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
                let exe = String::from_utf16_lossy(&e.szExeFile[..long]).to_lowercase();
                if exe.strip_suffix(".exe") == Some(&name.to_lowercase()) { if let Some(path) = self.program(e.th32ProcessID) { found.push(Program { id: e.th32ProcessID, path }); } }
                more = Process32NextW(all.0, &mut e).is_ok();
            }
        }
        found
    }
    fn program(&self, id: u32) -> Option<PathBuf> {
        unsafe {
            let p = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, id).ok()?);
            if WaitForSingleObject(p.0, 0) == WAIT_OBJECT_0 { return None; }
            let mut name = vec![0u16; 32768];
            let mut n = name.len() as u32;
            QueryFullProcessImageNameW(p.0, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut n).ok()?;
            Some(PathBuf::from(String::from_utf16_lossy(&name[..n as usize])))
        }
    }
    fn wait_for(&self, id: u32, most: Duration) -> Option<i32> {
        unsafe {
            let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, id).map(Owned) else { return Some(0) };
            if WaitForSingleObject(p.0, ms(most)) != WAIT_OBJECT_0 { return None; }
            let mut code = 0;
            let _ = GetExitCodeProcess(p.0, &mut code);
            Some(code as i32)
        }
    }
    fn pause(&self, time: Duration) { std::thread::sleep(time) }
    #[allow(clippy::let_and_return)]
    fn task(&self, name: &str) -> Option<String> {
        let _com = Com::new();
        // In a variable, so all of it is let go before COM ends: at the end of a block it would be the other way round, and crash.
        let xml = unsafe { Self::tasks().and_then(|f| f.GetTask(&BSTR::from(name))).and_then(|t| t.Xml()) }.ok().map(|x| x.to_string());
        xml
    }
    fn take_turn(&self, name: &str, most: Duration) -> Option<Turn> {
        unsafe {
            let m = Owned(CreateMutexW(None, false, &HSTRING::from(name)).ok()?);
            // Abandoned: the one before crashed, so this one is next.
            matches!(WaitForSingleObject(m.0, ms(most)), WAIT_OBJECT_0 | WAIT_ABANDONED).then(|| Box::new(Mutex(m)) as Turn)
        }
    }

    fn stop(&self, id: u32) { unsafe { if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, id).map(Owned) { let _ = TerminateProcess(p.0, 1); } } }
    fn start(&self, program: &Path, args: &str, folder: &Path) -> Result<u32, Trouble> {
        let _com = Com::new();
        let [file, args, folder] = [program.as_os_str(), args.as_ref(), folder.as_os_str()].map(HSTRING::from);
        let mut how = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC, lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()), lpDirectory: PCWSTR(folder.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
        unsafe {
            ShellExecuteExW(&mut how).map_err(trouble("It could not start"))?;
            let p = Owned(how.hProcess);
            Ok(GetProcessId(p.0))
        }
    }
    fn run(&self, program: &Path, args: &[&str]) -> Ran {
        const NO_WINDOW: u32 = 0x0800_0000;
        match Command::new(program).args(args).stdin(Stdio::null()).creation_flags(NO_WINDOW).output() {
            Ok(o) => Ran { is_ok: o.status.success(), out: String::from_utf8_lossy(&o.stdout).into_owned() },
            Err(_) => Ran::default(),
        }
    }
    fn add_task(&self, name: &str, xml: &str) -> Result<(), Trouble> {
        let _com = Com::new();
        let none = VARIANT::default();
        let done = unsafe { Self::tasks().and_then(|f| f.RegisterTask(&BSTR::from(name), &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none)) }.map(drop);
        done.map_err(trouble("The Windows task could not be added"))
    }
    fn remove_task(&self, name: &str) -> Result<(), Trouble> {
        let _com = Com::new();
        let done = unsafe { Self::tasks().and_then(|f| f.DeleteTask(&BSTR::from(name), 0)) };
        done.map_err(trouble("The Windows task could not be removed"))
    }
    fn save_link(&self, link: &Path, program: &Path, args: &str) -> Result<(), Trouble> {
        let _com = Com::new();
        let save = || -> windows::core::Result<()> {
            if let Some(folder) = link.parent() { std::fs::create_dir_all(folder)?; }
            unsafe {
                let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                l.SetPath(&HSTRING::from(program.as_os_str()))?;
                l.SetArguments(&HSTRING::from(args))?;
                if let Some(folder) = program.parent() { l.SetWorkingDirectory(&HSTRING::from(folder.as_os_str()))?; }
                l.cast::<IPersistFile>()?.Save(&HSTRING::from(link.as_os_str()), true)
            }
        };
        let done = save();
        done.map_err(trouble("The link could not be made"))
    }
}
