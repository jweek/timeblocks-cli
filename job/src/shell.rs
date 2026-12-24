//! The shell a command runs through: `sh -c`, or `cmd /C` on Windows.

use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    Sh,
    Cmd,
}

impl Shell {
    pub fn native() -> Shell {
        if cfg!(windows) { Shell::Cmd } else { Shell::Sh }
    }

    /// the most bytes a command line may have
    pub fn limit(self) -> usize {
        match self {
            // one argument of exec on Linux
            Shell::Sh => 131_071,
            Shell::Cmd => 8_191,
        }
    }

    /// `text` as one argument, taken as it is
    pub fn quote(self, text: &str) -> Result<String, String> {
        if text.contains(['\0', '\n', '\r']) {
            return Err(format!("{text:?} cannot be quoted for the shell"));
        }
        match self {
            Shell::Sh => Ok(format!("'{}'", text.replace('\'', "'\\''"))),
            // cmd expands %name% inside quotes, and a quote cannot be escaped for every program
            Shell::Cmd if text.contains(['"', '%']) => Err(format!("{text:?} cannot be quoted for cmd: it holds a \" or a %")),
            Shell::Cmd => Ok(format!("\"{text}\"")),
        }
    }

    /// the process that runs `line`, in a group of its own so that all it starts can be ended
    pub fn command(self, line: &str) -> Command {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
            let mut command = Command::new("cmd");
            // cmd reads its line by its own rules: give it as it is, inside one pair of quotes that /S takes off
            command.raw_arg(format!("/S /C \"{line}\"")).creation_flags(CREATE_NEW_PROCESS_GROUP);
            command
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            let mut command = Command::new("sh");
            command.arg("-c").arg(line).process_group(0);
            command
        }
    }
}
