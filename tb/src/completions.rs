//! `tb completions <shell>`: a script that completes commands and options in a shell.

use crate::args::Args;

/// the commands, in the order the help lists them
pub const COMMANDS: [&str; 16] = ["check", "next", "prev", "explain", "describe", "bits", "cal", "spans", "sum", "lint", "keys", "get", "set", "show", "completions", "help"];

/// every option, long and short, that a script offers
pub const OPTIONS: [&str; 30] = [
    "--tz", "--at", "--json", "--quiet", "-q", "--duration", "-d", "--file", "-f", "--count", "-n", "--back", "--all", "--subset", "--watch", "--each", "--format", "--unit", "-u", "--from",
    "--to", "--interval", "-i", "--width", "-w", "--color", "--view", "--week-start", "--help", "--version",
];

const COLORS: [&str; 3] = ["always", "never", "auto"];

pub struct Completions;

impl Completions {
    pub fn run(args: &Args) -> Result<i32, String> {
        let shell = args.schedules.first().map(String::as_str).unwrap_or("");
        let script = match shell {
            "bash" => Self::bash(),
            "zsh" => Self::zsh(),
            "fish" => Self::fish(),
            "powershell" => Self::powershell(),
            "" => return Err("give a shell: tb completions bash, zsh, fish or powershell".into()),
            other => return Err(format!("\"{other}\" is not a shell tb completes: bash, zsh, fish or powershell")),
        };
        print!("{script}");
        Ok(0)
    }

    fn bash() -> String {
        format!(
            r#"_tb() {{
  local cur prev
  cur="${{COMP_WORDS[COMP_CWORD]}}"
  prev="${{COMP_WORDS[COMP_CWORD-1]}}"
  case "$prev" in
    --color) COMPREPLY=( $(compgen -W "{colors}" -- "$cur") ); return ;;
    -f|--file) COMPREPLY=( $(compgen -f -- "$cur") ); return ;;
  esac
  if [ "$COMP_CWORD" -eq 1 ]; then
    COMPREPLY=( $(compgen -W "{commands}" -- "$cur") )
  else
    COMPREPLY=( $(compgen -W "{options}" -- "$cur") )
  fi
}}
complete -F _tb tb
"#,
            colors = COLORS.join(" "),
            commands = COMMANDS.join(" "),
            options = OPTIONS.join(" ")
        )
    }

    fn zsh() -> String {
        format!(
            r#"#compdef tb
_tb() {{
  local -a commands options
  commands=({commands})
  options=({options})
  if (( CURRENT == 2 )); then
    compadd -a commands
    return
  fi
  case $words[CURRENT-1] in
    --color) compadd {colors}; return ;;
    -f|--file) _files; return ;;
  esac
  compadd -a options
}}
_tb "$@"
"#,
            commands = COMMANDS.join(" "),
            options = OPTIONS.join(" "),
            colors = COLORS.join(" ")
        )
    }

    fn fish() -> String {
        let mut script = String::from("complete -c tb -f\n");
        script.push_str(&format!("complete -c tb -n __fish_use_subcommand -a \"{}\"\n", COMMANDS.join(" ")));
        for option in OPTIONS {
            let flag = match option.strip_prefix("--") {
                Some(long) => format!("-l {long}"),
                None => format!("-s {}", &option[1..]),
            };
            let extra = match option {
                "--color" => format!(" -x -a \"{}\"", COLORS.join(" ")),
                "--file" => " -r -F".to_string(),
                "-f" => " -r -F".to_string(),
                _ => String::new(),
            };
            script.push_str(&format!("complete -c tb -n \"not __fish_use_subcommand\" {flag}{extra}\n"));
        }
        script
    }

    fn powershell() -> String {
        let quote = |items: &[&str]| items.iter().map(|i| format!("'{i}'")).collect::<Vec<_>>().join(", ");
        format!(
            r#"Register-ArgumentCompleter -Native -CommandName tb -ScriptBlock {{
  param($wordToComplete, $commandAst, $cursorPosition)
  $commands = {commands}
  $options = {options}
  $colors = {colors}
  $words = @($commandAst.CommandElements | ForEach-Object {{ $_.ToString() }})
  $previous = if ($wordToComplete -eq '') {{ $words[-1] }} elseif ($words.Count -ge 2) {{ $words[-2] }} else {{ '' }}
  if ($previous -eq '--color') {{ $list = $colors }}
  elseif ($previous -eq '-f' -or $previous -eq '--file') {{ return }}
  elseif ($words.Count -le 1 -or ($words.Count -eq 2 -and $wordToComplete -ne '')) {{ $list = $commands }}
  else {{ $list = $options }}
  $list | Where-Object {{ $_ -like "$wordToComplete*" }} | ForEach-Object {{
    [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)
  }}
}}
"#,
            commands = quote(&COMMANDS),
            options = quote(&OPTIONS),
            colors = quote(&COLORS)
        )
    }
}
