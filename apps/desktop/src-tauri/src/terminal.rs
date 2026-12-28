//! Ouvrir une commande de fiche dans le terminal : elle y est écrite, mais pas lancée. Il
//! reste à la relire et à appuyer sur Entrée.
//!
//! - macOS : Terminal, ou iTerm s'il est déjà ouvert, pilotés par AppleScript. macOS demande
//!   l'accord la première fois (« DBB souhaite contrôler Terminal »).
//! - Windows : une fenêtre PowerShell.
//! - Linux : le terminal du bureau, avec la commande dans le presse-papiers.

use dbb_types::{t, TerminalOpened};
use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;

const MAX_LENGTH: usize = 8_000;

pub fn open(app: &AppHandle, command: &str) -> Result<TerminalOpened, String> {
    let command = clean(command)?;
    // De secours : quand on ne peut pas l'écrire dans le terminal, on la colle.
    let copy = || {
        app.clipboard()
            .write_text(command.clone())
            .map_err(|err| err.to_string())
    };
    system::open(&command, &copy)
}

/// Une commande sans rien d'invisible. Un caractère de contrôle pourrait agir sur le
/// terminal (lancer la commande, effacer l'écran…), et un caractère qui change le sens de
/// lecture pourrait cacher ce qui est vraiment écrit.
fn clean(command: &str) -> Result<String, String> {
    let command = command.replace("\r\n", "\n").replace('\t', "    ");
    let command = command.trim();
    if command.is_empty() {
        return Err(t!(
            "Ce bloc n'a pas de commande à ouvrir.",
            "This block has no command to open."
        )
        .into());
    }
    if command.len() > MAX_LENGTH {
        return Err(t!(
            "Cette commande est trop longue pour le terminal : copie-la plutôt.",
            "This command is too long for the terminal: copy it instead."
        )
        .into());
    }
    let invisible = |letter: char| {
        (letter.is_control() && letter != '\n')
            || matches!(
                letter,
                '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'
            )
    };
    if command.chars().any(invisible) {
        return Err(t!(
            "Cette commande contient des caractères invisibles : vérifie-la avant de la copier.",
            "This command contains invisible characters: check it before copying it."
        )
        .into());
    }
    Ok(command.to_string())
}

#[cfg(target_os = "macos")]
mod system {
    use std::process::{Command, Stdio};

    use dbb_types::{t, TerminalOpened};

    /// La commande est le premier argument : elle n'est jamais mêlée au script. Terminal
    /// pas encore lancé : on attend sa première fenêtre au lieu d'en ouvrir deux.
    const TERMINAL_SCRIPT: &str = r#"on run argv
  set theText to item 1 of argv
  if application id "com.apple.Terminal" is running then
    tell application id "com.apple.Terminal"
      do script theText
      activate
    end tell
  else
    tell application id "com.apple.Terminal"
      activate
      repeat 30 times
        if (count of windows) > 0 then exit repeat
        delay 0.1
      end repeat
      if (count of windows) > 0 then
        do script theText in window 1
      else
        do script theText
      end if
    end tell
  end if
end run"#;

    const ITERM_SCRIPT: &str = r#"on run argv
  set theText to item 1 of argv
  set withReturn to (item 2 of argv) is "1"
  tell application id "com.googlecode.iterm2"
    if (count of windows) = 0 then
      set theWindow to (create window with default profile)
    else
      set theWindow to current window
      tell theWindow to create tab with default profile
    end if
    tell current session of theWindow to write text theText newline withReturn
    activate
  end tell
end run"#;

    pub fn open(
        command: &str,
        copy: &dyn Fn() -> Result<(), String>,
    ) -> Result<TerminalOpened, String> {
        let iterm = is_running("iTerm2");
        let zsh = login_shell_is_zsh();
        let result = if iterm && !command.contains('\n') {
            // iTerm écrit le texte tel quel, sans appuyer sur Entrée.
            run_script(ITERM_SCRIPT, &[command, "0"])
        } else if zsh {
            // zsh place la commande sur la prochaine ligne de saisie (`print -z`).
            let line = format!(" clear; print -z {}", zsh_quote(command));
            if iterm {
                run_script(ITERM_SCRIPT, &[&line, "1"])
            } else {
                run_script(TERMINAL_SCRIPT, &[&line])
            }
        } else {
            copy()?;
            open_app(if iterm {
                "com.googlecode.iterm2"
            } else {
                "com.apple.Terminal"
            })?;
            return Ok(TerminalOpened::Copied);
        };
        match result {
            Ok(()) => Ok(TerminalOpened::Typed),
            Err(error) => {
                copy()?;
                // -1743 : « Not authorized to send Apple events ».
                if error.contains("-1743") {
                    return Err(t!(
                        "macOS empêche DBB d'écrire dans le terminal. La commande est copiée : colle-la dans ton terminal avec ⌘V. Pour qu'elle s'écrive toute seule, autorise DBB dans Réglages Système → Confidentialité et sécurité → Automatisation.",
                        "macOS is keeping DBB from writing in the terminal. The command is copied: paste it in your terminal with ⌘V. To have it typed for you, allow DBB in System Settings → Privacy & Security → Automation."
                    ).into());
                }
                eprintln!("DBB : terminal : {error}");
                open_app("com.apple.Terminal")?;
                Ok(TerminalOpened::Copied)
            }
        }
    }

    fn run_script(script: &str, arguments: &[&str]) -> Result<(), String> {
        let output = Command::new("/usr/bin/osascript")
            .args(["-e", script])
            .args(arguments)
            .stdin(Stdio::null())
            .output()
            .map_err(|err| err.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
    }

    fn open_app(bundle_id: &str) -> Result<(), String> {
        let opened = Command::new("/usr/bin/open")
            .args(["-b", bundle_id])
            .status()
            .is_ok_and(|status| status.success());
        if opened {
            Ok(())
        } else {
            Err(t!(
                "Impossible d'ouvrir le terminal. La commande est copiée.",
                "Couldn't open the terminal. The command is copied."
            )
            .into())
        }
    }

    fn is_running(process: &str) -> bool {
        Command::new("/usr/bin/pgrep")
            .args(["-x", process])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    /// Le shell du compte : zsh, celui de macOS depuis 2019, sauf si l'utilisateur l'a changé.
    fn login_shell_is_zsh() -> bool {
        let from_directory = || {
            let user = std::env::var("USER").ok()?;
            let output = Command::new("/usr/bin/dscl")
                .args([".", "-read", &format!("/Users/{user}"), "UserShell"])
                .output()
                .ok()?;
            String::from_utf8_lossy(&output.stdout)
                .split_whitespace()
                .last()
                .map(str::to_string)
        };
        from_directory()
            .or_else(|| std::env::var("SHELL").ok())
            .is_none_or(|shell| shell.ends_with("/zsh"))
    }

    /// `$'…'` de zsh : tout le texte sur une ligne, sans rien que le shell interprète.
    pub(super) fn zsh_quote(text: &str) -> String {
        let mut quoted = String::from("$'");
        for letter in text.chars() {
            match letter {
                '\\' => quoted.push_str("\\\\"),
                '\'' => quoted.push_str("\\'"),
                '\n' => quoted.push_str("\\n"),
                // `!` rappelle une commande passée, même entre guillemets.
                '!' => quoted.push_str("\\x21"),
                letter => quoted.push(letter),
            }
        }
        quoted.push('\'');
        quoted
    }
}

#[cfg(target_os = "windows")]
mod system {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use dbb_types::{tf, TerminalOpened};

    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

    pub fn open(
        command: &str,
        copy: &dyn Fn() -> Result<(), String>,
    ) -> Result<TerminalOpened, String> {
        // Au cas où le texte n'apparaîtrait pas : il suffit alors de le coller.
        copy()?;
        let utf16: Vec<u8> = script(command)
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        Command::new("powershell.exe")
            .args(["-NoLogo", "-NoExit", "-EncodedCommand"])
            .arg(STANDARD.encode(utf16))
            .creation_flags(CREATE_NEW_CONSOLE)
            .spawn()
            .map(|_| TerminalOpened::Typed)
            .map_err(|err| {
                tf!(
                    "Impossible d'ouvrir PowerShell ({err}). La commande est copiée.",
                    "Couldn't open PowerShell ({err}). The command is copied.",
                    err
                )
            })
    }

    /// Le script donné à PowerShell. Il écrit la commande sur la ligne de saisie, sans la
    /// lancer : PSReadLine, l'éditeur de ligne, l'insère pendant qu'il attend une saisie.
    ///
    /// Un minuteur réveille un abonnement que PSReadLine traite à ce moment-là. Son événement
    /// `PowerShell.OnIdle` ne convient pas : sous Windows PowerShell 5.1, il peut ne jamais
    /// arriver. Traité trop tôt, avant l'ouverture de la ligne de saisie (une invite lente à
    /// s'afficher), l'abonnement se relance. Il est caché (`-SupportEvent`) et disparaît une
    /// fois la commande écrite. Le texte passe en base64 : PowerShell n'en interprète rien.
    ///
    /// Un curseur qui change de ligne pendant l'abonnement, PSReadLine le prend pour une
    /// sortie à l'écran : il redessinerait la commande une ligne plus bas. Une commande sur
    /// plusieurs lignes (ou plus large que la fenêtre) laisse donc le curseur à son début.
    pub(super) fn script(command: &str) -> String {
        format!(
            "& {{ $texte = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{}')); \
             $minuteur = New-Object System.Timers.Timer 100; $minuteur.AutoReset = $false; \
             Register-ObjectEvent -InputObject $minuteur -EventName Elapsed \
             -SourceIdentifier DBB.Commande -SupportEvent \
             -MessageData @{{ Texte = $texte; Essais = 0 }} -Action {{ \
             $pret = (Get-PSCallStack).Command -contains 'PSConsoleHostReadLine'; \
             $Event.MessageData.Essais += 1; \
             if (-not $pret -and $Event.MessageData.Essais -le 50) {{ $Sender.Start(); return }} \
             Unregister-Event -SourceIdentifier DBB.Commande -Force; $Sender.Dispose(); \
             if ($pret) {{ $ligne = [Console]::CursorTop; \
             [Microsoft.PowerShell.PSConsoleReadLine]::Insert($Event.MessageData.Texte); \
             if ([Console]::CursorTop -ne $ligne) {{ \
             [Microsoft.PowerShell.PSConsoleReadLine]::SetCursorPosition(0) }} }} }}; \
             $minuteur.Start() }}",
            STANDARD.encode(command)
        )
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod system {
    use std::process::Command;

    use dbb_types::{t, TerminalOpened};

    const TERMINALS: &[&str] = &[
        "x-terminal-emulator",
        "gnome-terminal",
        "konsole",
        "xfce4-terminal",
        "mate-terminal",
        "tilix",
        "kitty",
        "alacritty",
        "foot",
        "xterm",
    ];
    /// Variables posées par l'AppImage pour ses propres bibliothèques : un programme du
    /// système lancé avec elles peut ne pas démarrer.
    const APPIMAGE_VARIABLES: &[&str] = &[
        "LD_LIBRARY_PATH",
        "GDK_PIXBUF_MODULE_FILE",
        "GIO_MODULE_DIR",
        "GSETTINGS_SCHEMA_DIR",
        "GTK_DATA_PREFIX",
        "GTK_EXE_PREFIX",
        "GTK_IM_MODULE_FILE",
        "GTK_PATH",
        "PYTHONHOME",
        "PYTHONPATH",
    ];

    pub fn open(
        _command: &str,
        copy: &dyn Fn() -> Result<(), String>,
    ) -> Result<TerminalOpened, String> {
        copy()?;
        for program in TERMINALS {
            let mut terminal = Command::new(program);
            if std::env::var_os("APPIMAGE").is_some() {
                for variable in APPIMAGE_VARIABLES {
                    terminal.env_remove(variable);
                }
            }
            if terminal.spawn().is_ok() {
                return Ok(TerminalOpened::Copied);
            }
        }
        Err(t!(
            "Aucun terminal trouvé. La commande est copiée : colle-la dans le tien.",
            "No terminal found. The command is copied: paste it in yours."
        )
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invisible_characters_never_reach_the_terminal() {
        assert_eq!(clean("  git push\r\n").as_deref(), Ok("git push"));
        assert_eq!(clean("a\n\tb").as_deref(), Ok("a\n    b"));
        assert!(clean("   \n").is_err());
        assert!(clean("ls\u{1b}[2J").is_err());
        assert!(clean("rm \u{202e}gpj.x").is_err());
        assert!(clean(&"x".repeat(MAX_LENGTH + 1)).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn zsh_receives_the_command_as_plain_text() {
        use std::process::Command;
        let command = "echo 'ça va' \"$HOME\" && ls \\\n  !x # `date` é";
        let script = format!("print -rn -- {}", system::zsh_quote(command));
        let output = Command::new("/bin/zsh")
            .args(["-f", "-c", &script])
            .output()
            .expect("zsh existe sur macOS");
        assert_eq!(String::from_utf8_lossy(&output.stdout), command);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn powershell_reads_the_script_without_errors() {
        use std::process::Command;

        use base64::engine::general_purpose::STANDARD;
        use base64::Engine;

        let script = system::script("echo 'ça va' \"$HOME\" && ls `\n  # { } é");
        // L'analyseur de PowerShell lit le script, sans le lancer.
        let check = format!(
            "$erreurs = $null; [void][Management.Automation.Language.Parser]::ParseInput(\
             [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{}')), [ref]$null, \
             [ref]$erreurs); $erreurs.Count",
            STANDARD.encode(&script)
        );
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &check])
            .output()
            .expect("PowerShell existe sous Windows");
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "0");
    }
}
