//! Couleurs des blocs de code d'une fiche : les commandes de terminal (commande, options,
//! chaînes, variables…) et ce que le terminal affiche (erreurs, avertissements…). Un petit
//! analyseur maison, sans dépendance, qui ne fait que découper le texte : le contenu reste
//! exactement le même, et il est toujours échappé.
//!
//! Le même découpage sert au bouton « Terminal » : il envoie les commandes d'un bloc, sans
//! les invites (`$ `), les commentaires ni l'affichage qui les entourent.

use crate::util::escape_html;

/// Comment lire un bloc de code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    /// Des commandes à taper.
    Shell,
    /// Une session de terminal : les lignes avec invite (`$ ls`) sont des commandes, les
    /// autres sont ce que le terminal a affiché.
    Session,
    /// Ce que le terminal affiche : message d'erreur, journal…
    Output,
    /// Un autre langage, sans couleur.
    Plain,
}

/// La nature d'un morceau de texte, qui donne sa couleur (classe `tok-…`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    Command,
    Subcommand,
    Flag,
    String,
    Variable,
    Operator,
    Keyword,
    Number,
    Path,
    Comment,
    Prompt,
    Error,
    Warning,
    Success,
    Info,
}

impl Kind {
    fn class(self) -> Option<&'static str> {
        Some(match self {
            Kind::Plain => return None,
            Kind::Command => "tok-cmd",
            Kind::Subcommand => "tok-sub",
            Kind::Flag => "tok-flag",
            Kind::String => "tok-str",
            Kind::Variable => "tok-var",
            Kind::Operator => "tok-op",
            Kind::Keyword => "tok-kw",
            Kind::Number => "tok-num",
            Kind::Path => "tok-path",
            Kind::Comment => "tok-comment",
            Kind::Prompt => "tok-prompt",
            Kind::Error => "tok-err",
            Kind::Warning => "tok-warn",
            Kind::Success => "tok-ok",
            Kind::Info => "tok-info",
        })
    }
}

type Token = (Kind, String);

/// Commandes reconnues dans un bloc sans langage, pour deviner qu'il s'agit de commandes.
const KNOWN_COMMANDS: &[&str] = &[
    "ansible",
    "ansible-playbook",
    "apk",
    "apt",
    "apt-get",
    "awk",
    "az",
    "brew",
    "bun",
    "cargo",
    "cat",
    "cd",
    "certbot",
    "chmod",
    "chown",
    "choco",
    "composer",
    "cp",
    "crontab",
    "curl",
    "deno",
    "df",
    "dig",
    "dnf",
    "docker",
    "docker-compose",
    "du",
    "echo",
    "export",
    "find",
    "free",
    "gcc",
    "gh",
    "git",
    "grep",
    "gunzip",
    "gzip",
    "head",
    "helm",
    "htop",
    "ifconfig",
    "ip",
    "ipconfig",
    "iptables",
    "java",
    "journalctl",
    "kill",
    "killall",
    "kubectl",
    "less",
    "ln",
    "ls",
    "lsof",
    "make",
    "man",
    "mkdir",
    "mv",
    "mysql",
    "nano",
    "nc",
    "netsh",
    "netstat",
    "nginx",
    "nmap",
    "node",
    "npm",
    "npx",
    "nslookup",
    "openssl",
    "pacman",
    "passwd",
    "php",
    "ping",
    "pip",
    "pip3",
    "pnpm",
    "ps",
    "psql",
    "pwd",
    "python",
    "python3",
    "redis-cli",
    "rm",
    "rsync",
    "rustup",
    "scp",
    "sed",
    "service",
    "sh",
    "snap",
    "source",
    "sqlite3",
    "ss",
    "ssh",
    "ssh-keygen",
    "su",
    "sudo",
    "systemctl",
    "tail",
    "tar",
    "taskkill",
    "tasklist",
    "terraform",
    "top",
    "touch",
    "tree",
    "ufw",
    "unzip",
    "useradd",
    "usermod",
    "vim",
    "wget",
    "which",
    "whoami",
    "winget",
    "xargs",
    "yarn",
    "yum",
    "zip",
    "zypper",
];

/// Commandes dont le premier mot est une sous-commande (`git push`, `docker compose up`).
const WITH_SUBCOMMANDS: &[&str] = &[
    "ansible-galaxy",
    "apk",
    "apt",
    "apt-get",
    "az",
    "brew",
    "bun",
    "cargo",
    "certbot",
    "choco",
    "composer",
    "deno",
    "dnf",
    "docker",
    "docker-compose",
    "firewall-cmd",
    "gh",
    "git",
    "go",
    "helm",
    "kubectl",
    "netsh",
    "npm",
    "pip",
    "pip3",
    "pnpm",
    "rustup",
    "service",
    "snap",
    "systemctl",
    "terraform",
    "ufw",
    "winget",
    "yarn",
    "yum",
    "zypper",
];

/// Sous-commandes qui en attendent une autre (`docker compose up`, `gh pr create`).
const NESTED_SUBCOMMANDS: &[&str] = &[
    "auth",
    "buildx",
    "compose",
    "config",
    "container",
    "image",
    "network",
    "pr",
    "release",
    "remote",
    "repo",
    "run",
    "secret",
    "stash",
    "submodule",
    "system",
    "volume",
    "worktree",
];

/// Mots devant une commande : la commande est juste après.
const PREFIXES: &[&str] = &[
    "sudo", "doas", "time", "nohup", "exec", "env", "command", "builtin", "nice", "xargs", "watch",
];

const KEYWORDS: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "in", "while", "until", "do", "done", "case",
    "esac", "function", "select", "{", "}", "!", "[", "]", "[[", "]]", "return",
];

/// Un langage qui ne se tape que dans un terminal Windows.
pub fn windows_only(language: &str) -> bool {
    matches!(
        language.to_ascii_lowercase().as_str(),
        "powershell" | "pwsh" | "ps1" | "ps" | "cmd" | "bat" | "batch" | "dos"
    )
}

/// Le langage demande-t-il les options à la Windows (`/S`) ?
fn windows_shell(language: &str) -> bool {
    matches!(language, "cmd" | "bat" | "batch" | "dos")
}

/// Choisit comment lire un bloc, d'après son langage et, s'il n'en a pas, son contenu.
pub fn syntax(language: &str, content: &str) -> Syntax {
    match language.to_ascii_lowercase().as_str() {
        "bash" | "sh" | "shell" | "zsh" | "fish" | "ksh" | "powershell" | "pwsh" | "ps1" | "ps"
        | "cmd" | "bat" | "batch" | "dos" => {
            if content.lines().any(|line| prompt_len(line).is_some()) {
                Syntax::Session
            } else {
                Syntax::Shell
            }
        }
        "console" | "terminal" | "shell-session" | "shellsession" | "sh-session"
        | "bash-session" => Syntax::Session,
        "" | "code" | "text" | "txt" | "plain" | "plaintext" | "output" | "sortie" | "log"
        | "logs" | "erreur" | "error" => guess(content),
        _ => Syntax::Plain,
    }
}

/// Un bloc sans langage : des commandes si chaque ligne commence par une commande connue,
/// une session s'il y a des invites, sinon un affichage du terminal.
fn guess(content: &str) -> Syntax {
    if content.lines().any(|line| prompt_len(line).is_some()) {
        return Syntax::Session;
    }
    let mut commands = 0;
    let mut continued = false;
    for line in content.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !continued {
            let first = line.split_whitespace().next().unwrap_or_default();
            if !is_known_command(first) {
                return Syntax::Output;
            }
            commands += 1;
        }
        continued = line.ends_with('\\');
    }
    if commands > 0 {
        Syntax::Shell
    } else {
        Syntax::Output
    }
}

fn is_known_command(word: &str) -> bool {
    KNOWN_COMMANDS.contains(&word)
        || word.starts_with("./")
        || (word.contains('-')
            && word
                .chars()
                .next()
                .is_some_and(|letter| letter.is_ascii_uppercase())
            && [
                "Get-", "Set-", "New-", "Remove-", "Start-", "Stop-", "Restart-", "Install-",
            ]
            .iter()
            .any(|verb| word.starts_with(verb)))
}

/// Longueur (en octets) de l'invite au début d'une ligne : `$ `, `% `, `PS C:\> `,
/// `thomas@mac ~ % `, `root@vps:~# `.
fn prompt_len(line: &str) -> Option<usize> {
    for prompt in ["$ ", "% "] {
        if line.starts_with(prompt) {
            return Some(prompt.len());
        }
    }
    if line.starts_with("PS ") || line.get(1..3) == Some(":\\") {
        let end = line.find('>')?;
        let rest = &line[end + 1..];
        return Some(end + 1 + usize::from(rest.starts_with(' ')));
    }
    // « utilisateur@machine … $ » : pas d'espace avant l'arobase.
    let at = line.find('@')?;
    if line[..at].is_empty() || line[..at].contains(char::is_whitespace) {
        return None;
    }
    line.match_indices(['$', '%', '#'])
        .map(|(index, mark)| index + mark.len())
        .find(|end| line[*end..].starts_with(' ') && *end > at)
        .map(|end| end + 1)
}

/// Le HTML d'un bloc de code, avec ses couleurs.
pub fn html(language: &str, content: &str) -> String {
    let mut output = String::with_capacity(content.len() * 2);
    for (kind, text) in tokens(language, content) {
        match kind.class() {
            Some(class) => {
                output.push_str("<span class=\"");
                output.push_str(class);
                output.push_str("\">");
                output.push_str(&escape_html(&text));
                output.push_str("</span>");
            }
            None => output.push_str(&escape_html(&text)),
        }
    }
    output
}

/// Les commandes d'un bloc, prêtes à être écrites dans un terminal : sans invites, sans
/// affichage et sans commentaires (un terminal zsh les refuse). `None` si le bloc n'en
/// contient pas.
pub fn commands(language: &str, content: &str) -> Option<String> {
    let kept: Vec<String> = match syntax(language, content) {
        Syntax::Shell => vec![shell_text(language, content)],
        Syntax::Session => sessions(content)
            .into_iter()
            .filter_map(|(prompt, text)| prompt.map(|_| shell_text(language, &text)))
            .collect(),
        Syntax::Output | Syntax::Plain => return None,
    };
    let lines: Vec<String> = kept
        .iter()
        .flat_map(|text| text.lines())
        .map(|line| line.trim_end().to_string())
        .filter(|line| !line.trim().is_empty())
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Le texte d'un bloc de commandes sans ses commentaires.
fn shell_text(language: &str, content: &str) -> String {
    shell(content, windows_shell(&language.to_ascii_lowercase()))
        .into_iter()
        .filter(|(kind, _)| *kind != Kind::Comment)
        .map(|(_, text)| text)
        .collect()
}

fn tokens(language: &str, content: &str) -> Vec<Token> {
    let windows = windows_shell(&language.to_ascii_lowercase());
    match syntax(language, content) {
        Syntax::Plain => vec![(Kind::Plain, content.to_string())],
        Syntax::Shell => shell(content, windows),
        Syntax::Output => output(content),
        Syntax::Session => {
            let mut all = Vec::new();
            for (index, (prompt, text)) in sessions(content).into_iter().enumerate() {
                if index > 0 {
                    all.push((Kind::Plain, "\n".to_string()));
                }
                match prompt {
                    Some(prompt) => {
                        all.push((Kind::Prompt, prompt));
                        all.extend(shell(&text, windows));
                    }
                    None if text.trim_start().starts_with('#') => {
                        all.push((Kind::Comment, text));
                    }
                    None => all.extend(output(&text)),
                }
            }
            all
        }
    }
}

/// Découpe une session : chaque commande (avec ses lignes de suite, finies par `\`) et
/// chaque ligne affichée, avec l'invite quand il y en a une.
fn sessions(content: &str) -> Vec<(Option<String>, String)> {
    let mut parts: Vec<(Option<String>, String)> = Vec::new();
    let mut lines = content.split('\n').peekable();
    while let Some(line) = lines.next() {
        let Some(length) = prompt_len(line).or_else(|| root_prompt_len(line)) else {
            parts.push((None, line.to_string()));
            continue;
        };
        let mut text = line[length..].to_string();
        while text.ends_with('\\') && lines.peek().is_some() {
            text.push('\n');
            text.push_str(lines.next().unwrap_or_default());
        }
        parts.push((Some(line[..length].to_string()), text));
    }
    parts
}

/// `# apt update` : l'invite de l'administrateur, si une commande connue suit. Sinon, `#`
/// est un commentaire.
fn root_prompt_len(line: &str) -> Option<usize> {
    let rest = line.strip_prefix("# ")?;
    let first = rest.split_whitespace().next()?;
    is_known_command(first).then_some(2)
}

/// Découpe des commandes en morceaux. `windows` : options à la Windows (`/S`) et antislash
/// ordinaire dans les chemins.
fn shell(content: &str, windows: bool) -> Vec<Token> {
    let chars: Vec<char> = content.chars().collect();
    let mut tokens: Vec<Token> = Vec::new();
    // Le prochain mot est-il une commande ?
    let mut command_next = true;
    // Combien de sous-commandes attendre encore.
    let mut subcommands = 0u8;
    // Après `sudo -u` : le mot suivant est la valeur de l'option.
    let mut prefix_value = false;
    let mut index = 0;

    while index < chars.len() {
        let current = chars[index];
        // Espaces et fins de ligne.
        if current == '\n' {
            tokens.push((Kind::Plain, "\n".into()));
            index += 1;
            command_next = true;
            subcommands = 0;
            prefix_value = false;
            continue;
        }
        if current == '\\' && chars.get(index + 1) == Some(&'\n') {
            // La commande continue à la ligne suivante.
            tokens.push((Kind::Operator, "\\".into()));
            tokens.push((Kind::Plain, "\n".into()));
            index += 2;
            continue;
        }
        if current.is_whitespace() {
            let start = index;
            while index < chars.len() && chars[index].is_whitespace() && chars[index] != '\n' {
                index += 1;
            }
            tokens.push((Kind::Plain, chars[start..index].iter().collect()));
            continue;
        }
        // Commentaire : `#` en début de mot, jusqu'au bout de la ligne.
        let word_start = index == 0
            || chars[index - 1].is_whitespace()
            || matches!(chars[index - 1], ';' | '|' | '&' | '(');
        if current == '#' && word_start {
            let start = index;
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            tokens.push((Kind::Comment, chars[start..index].iter().collect()));
            continue;
        }
        // Opérateurs : `&&`, `|`, `>`, `2>&1`…
        if matches!(current, '|' | '&' | ';' | '<' | '>' | '(' | ')') {
            let start = index;
            while index < chars.len()
                && matches!(chars[index], '|' | '&' | ';' | '<' | '>' | '(' | ')')
            {
                index += 1;
            }
            let text: String = chars[start..index].iter().collect();
            // Après une redirection, un fichier ; après le reste, une commande.
            let redirection = text.contains(['<', '>']);
            if !redirection {
                command_next = !text.ends_with(')');
                subcommands = 0;
                prefix_value = false;
            }
            tokens.push((Kind::Operator, text));
            continue;
        }

        // Un mot, jusqu'à un espace ou un opérateur ; les guillemets le prolongent.
        let start = index;
        let mut quote: Option<char> = None;
        while index < chars.len() {
            let letter = chars[index];
            if let Some(mark) = quote {
                if letter == '\\' && mark == '"' && !windows {
                    index += 1;
                } else if letter == mark {
                    quote = None;
                }
                index += 1;
                continue;
            }
            match letter {
                '"' | '\'' | '`' => quote = Some(letter),
                '\\' if !windows => {
                    if chars.get(index + 1) == Some(&'\n') {
                        break;
                    }
                    index += 1;
                }
                '$' if chars.get(index + 1) == Some(&'(') && index > start => break,
                '|' | '&' | ';' | '<' | '>' | '(' | ')' => {
                    // `2>` : le chiffre appartient à la redirection.
                    if matches!(letter, '<' | '>')
                        && chars[start..index].iter().all(char::is_ascii_digit)
                        && index > start
                    {
                        index += 1;
                        while index < chars.len()
                            && matches!(chars[index], '<' | '>' | '&' | '0'..='9')
                        {
                            index += 1;
                        }
                    }
                    break;
                }
                _ if letter.is_whitespace() => break,
                _ => {}
            }
            index += 1;
        }
        index = index.min(chars.len());
        let word: String = chars[start..index].iter().collect();

        if word.contains(['<', '>']) {
            tokens.push((Kind::Operator, word));
            continue;
        }
        if word == "$" && chars.get(index) == Some(&'(') {
            tokens.push((Kind::Operator, "$(".into()));
            index += 1;
            command_next = true;
            subcommands = 0;
            continue;
        }

        if command_next {
            if prefix_value {
                prefix_value = false;
                tokens.push((Kind::Plain, word));
                continue;
            }
            if let Some(equals) = assignment(&word) {
                tokens.push((Kind::Variable, word[..equals].to_string()));
                tokens.push((Kind::Operator, "=".into()));
                push_value(&mut tokens, &word[equals + 1..]);
                continue;
            }
            if word.starts_with('-') && word.len() > 1 {
                // Option d'un préfixe (`sudo -u root`).
                prefix_value = matches!(word.as_str(), "-u" | "-g" | "-n");
                tokens.push((Kind::Flag, word));
                continue;
            }
            if word.starts_with('$') {
                // Une variable en tête : `$CMD …`, ou `$x = …` en PowerShell.
                command_next = false;
                push_value(&mut tokens, &word);
                continue;
            }
            if KEYWORDS.contains(&word.as_str()) {
                command_next = matches!(
                    word.as_str(),
                    "then" | "do" | "else" | "!" | "{" | "if" | "while" | "until" | "elif"
                );
                tokens.push((Kind::Keyword, word));
                continue;
            }
            let name = word.rsplit(['/', '\\']).next().unwrap_or(&word).to_string();
            let name = name.trim_end_matches(".exe").to_string();
            if !PREFIXES.contains(&name.as_str()) {
                command_next = false;
                subcommands = if WITH_SUBCOMMANDS.contains(&name.as_str()) {
                    1
                } else {
                    0
                };
            }
            tokens.push((Kind::Command, word));
            continue;
        }

        if word.starts_with('-') && word.len() > 1 {
            match word.find('=') {
                Some(equals) => {
                    tokens.push((Kind::Flag, word[..equals].to_string()));
                    tokens.push((Kind::Operator, "=".into()));
                    push_value(&mut tokens, &word[equals + 1..]);
                }
                None => tokens.push((Kind::Flag, word)),
            }
            continue;
        }
        if windows && word.starts_with('/') && word.len() > 1 && !word[1..].contains(['/', '\\']) {
            tokens.push((Kind::Flag, word));
            continue;
        }
        if subcommands > 0
            && word
                .chars()
                .all(|letter| letter.is_alphanumeric() || letter == '-')
        {
            subcommands -= 1;
            if NESTED_SUBCOMMANDS.contains(&word.as_str()) {
                subcommands = 1;
            }
            tokens.push((Kind::Subcommand, word));
            continue;
        }
        subcommands = 0;
        push_value(&mut tokens, &word);
    }
    tokens
}

/// Position du `=` d'une affectation en tête de commande (`PORT=8080 npm start`).
fn assignment(word: &str) -> Option<usize> {
    let equals = word.find('=')?;
    let name = word[..equals].trim_end_matches('+');
    let valid = !name.is_empty()
        && !name.starts_with(|letter: char| letter.is_ascii_digit())
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '_');
    valid.then_some(equals)
}

/// Un argument : chaîne, variable, nombre, chemin ou mot ordinaire.
fn push_value(tokens: &mut Vec<Token>, word: &str) {
    if word.is_empty() {
        return;
    }
    if word.contains(['"', '\'', '`', '$', '%']) {
        push_quoted(tokens, word);
        return;
    }
    let number = word
        .chars()
        .all(|letter| letter.is_ascii_digit() || matches!(letter, '.' | ':' | '/' | '-'))
        && word.chars().any(|letter| letter.is_ascii_digit());
    let path = word.contains('/') || word.contains('\\') || word.starts_with(['~', '.']);
    let kind = if number {
        Kind::Number
    } else if path {
        Kind::Path
    } else {
        Kind::Plain
    };
    tokens.push((kind, word.to_string()));
}

/// Un mot avec des guillemets ou des variables : les variables se distinguent, même dans
/// une chaîne entre guillemets doubles.
fn push_quoted(tokens: &mut Vec<Token>, word: &str) {
    let chars: Vec<char> = word.chars().collect();
    let mut buffer = String::new();
    let mut quote: Option<char> = None;
    let mut index = 0;
    let flush = |tokens: &mut Vec<Token>, buffer: &mut String, quoted: bool| {
        if !buffer.is_empty() {
            let kind = if quoted { Kind::String } else { Kind::Plain };
            tokens.push((kind, std::mem::take(buffer)));
        }
    };
    while index < chars.len() {
        let letter = chars[index];
        let variable_allowed = quote != Some('\'');
        if letter == '$' && variable_allowed {
            let end = variable_end(&chars, index);
            if end > index + 1 {
                flush(tokens, &mut buffer, quote.is_some());
                tokens.push((Kind::Variable, chars[index..end].iter().collect()));
                index = end;
                continue;
            }
        }
        if letter == '%' && quote.is_none() {
            // Variable à la Windows : `%USERPROFILE%`.
            if let Some(length) = chars[index + 1..].iter().position(|next| *next == '%') {
                let name = &chars[index + 1..index + 1 + length];
                // Deux lettres au moins : `date +%Y%m%d` n'est pas une variable.
                if name.len() > 1
                    && name
                        .iter()
                        .all(|next| next.is_ascii_alphanumeric() || *next == '_')
                {
                    flush(tokens, &mut buffer, false);
                    let end = index + length + 2;
                    tokens.push((Kind::Variable, chars[index..end].iter().collect()));
                    index = end;
                    continue;
                }
            }
        }
        match quote {
            Some(mark) => {
                buffer.push(letter);
                if letter == mark {
                    flush(tokens, &mut buffer, true);
                    quote = None;
                }
            }
            None if matches!(letter, '"' | '\'' | '`') => {
                flush(tokens, &mut buffer, false);
                buffer.push(letter);
                quote = Some(letter);
            }
            None => buffer.push(letter),
        }
        index += 1;
    }
    flush(tokens, &mut buffer, quote.is_some());
}

/// Fin d'une variable qui commence à `$` : `$HOME`, `${NOM}`, `$env:PATH`, `$1`, `$?`.
fn variable_end(chars: &[char], start: usize) -> usize {
    match chars.get(start + 1) {
        Some('{') => chars[start..]
            .iter()
            .position(|letter| *letter == '}')
            .map_or(start + 1, |length| start + length + 1),
        Some(letter)
            if letter.is_ascii_digit() || matches!(letter, '?' | '@' | '*' | '#' | '!') =>
        {
            start + 2
        }
        Some(letter) if letter.is_ascii_alphabetic() || *letter == '_' => {
            let mut end = start + 1;
            while end < chars.len()
                && (chars[end].is_ascii_alphanumeric()
                    || chars[end] == '_'
                    || (chars[end] == ':'
                        && chars[start + 1..end].iter().collect::<String>() == "env"))
            {
                end += 1;
            }
            end
        }
        _ => start + 1,
    }
}

// Les mots qui se remarquent dans ce qu'affiche un terminal, dans les langues de l'app : anglais,
// français, allemand, espagnol, italien, néerlandais, polonais, portugais, russe, ukrainien.

#[rustfmt::skip]
const ERRORS: &[&str] = &[
    "error", "errors", "err", "fatal", "failed", "failure", "refused", "denied", "rejected",
    "aborted", "exception", "traceback", "panic", "panicked", "critical", "unauthorized",
    "forbidden",
    "erreur", "erreurs", "échec", "échoué", "échouée", "refusé", "refusée", "critique",
    "fehler", "fehlgeschlagen", "verweigert", "abgelehnt", "abgebrochen", "kritisch",
    "errores", "fallo", "falló", "fallido", "fallida", "denegado", "denegada", "rechazado",
    "rechazada", "crítico", "crítica",
    "errore", "errori", "fallito", "fallita", "negato", "negata", "rifiutato", "rifiutata",
    "fatale", "critico",
    "fout", "fouten", "mislukt", "geweigerd", "afgebroken", "kritiek",
    "błąd", "błędy", "błędów", "niepowodzenie", "odmowa", "odrzucono", "przerwano", "krytyczny",
    "erro", "erros", "falha", "falhou", "negado", "negada", "recusado", "recusada", "rejeitado",
    "ошибка", "ошибки", "ошибок", "сбой", "отказано", "отклонено", "прервано",
    "помилка", "помилки", "помилок", "збій", "відмовлено", "відхилено", "перервано",
];

#[rustfmt::skip]
const WARNINGS: &[&str] = &[
    "warning", "warnings", "warn", "deprecated",
    "avertissement", "avertissements", "attention", "obsolète",
    "warnung", "warnungen", "achtung", "veraltet",
    "advertencia", "advertencias", "aviso", "avisos", "atención", "obsoleto",
    "avviso", "avvisi", "attenzione",
    "waarschuwing", "waarschuwingen", "verouderd",
    "ostrzeżenie", "ostrzeżenia", "ostrzeżeń", "uwaga", "przestarzały",
    "atenção",
    "предупреждение", "предупреждения", "предупреждений", "внимание", "устарело",
    "попередження", "попереджень", "увага", "застаріло",
];

#[rustfmt::skip]
const SUCCESSES: &[&str] = &[
    "ok", "success", "successful", "successfully", "succeeded", "done", "passed",
    "succès", "réussi", "réussie",
    "erfolg", "erfolgreich", "fertig",
    "éxito", "correctamente",
    "successo", "riuscito", "riuscita", "completato",
    "gelukt", "geslaagd", "voltooid",
    "sukces", "pomyślnie", "powodzeniem", "gotowe",
    "sucesso", "concluído", "concluída",
    "успешно", "готово",
    "успішно",
];

#[rustfmt::skip]
const HINTS: &[&str] = &[
    "hint", "hints", "info", "note", "notice",
    "conseil", "astuce",
    "hinweis", "tipp",
    "nota", "consejo",
    "suggerimento",
    "opmerking", "tip",
    "wskazówka",
    "dica",
    "примечание", "подсказка",
    "примітка", "підказка",
];

/// Ce qui précède le mot « erreur » quand il n'y en a pas : « 0 erreur », « sans erreur ».
#[rustfmt::skip]
const NONE: &[&str] = &[
    "0", "no", "aucun", "aucune", "sans", "kein", "keine", "ohne", "ningún", "ninguna", "sin",
    "nessun", "nessuna", "senza", "geen", "zonder", "brak", "bez", "nenhum", "nenhuma", "sem",
    "нет", "без", "немає",
];

/// Ce que le terminal affiche : mots d'erreur, d'avertissement et de succès, chaînes entre
/// guillemets, adresses web. Le reste garde la couleur du texte.
fn output(content: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    for (index, line) in content.split('\n').enumerate() {
        if index > 0 {
            tokens.push((Kind::Plain, "\n".to_string()));
        }
        output_line(&mut tokens, line);
    }
    tokens
}

fn output_line(tokens: &mut Vec<Token>, line: &str) {
    let mut previous = String::new();
    let mut rest = line;
    while !rest.is_empty() {
        let blank = rest
            .find(|letter: char| !letter.is_whitespace())
            .unwrap_or(rest.len());
        if blank > 0 {
            tokens.push((Kind::Plain, rest[..blank].to_string()));
            rest = &rest[blank..];
            continue;
        }
        // Une chaîne entre guillemets, si elle se referme sur la même ligne.
        let first = rest.chars().next().unwrap_or_default();
        if matches!(first, '"' | '`' | '«' | '“') {
            let close = match first {
                '«' => '»',
                '“' => '”',
                other => other,
            };
            if let Some(end) = rest[first.len_utf8()..].find(close) {
                let end = first.len_utf8() + end + close.len_utf8();
                tokens.push((Kind::String, rest[..end].to_string()));
                rest = &rest[end..];
                previous.clear();
                continue;
            }
        }
        let length = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let word = &rest[..length];
        let kind = output_word(word, &previous);
        tokens.push((kind, word.to_string()));
        previous = word.to_lowercase();
        rest = &rest[length..];
    }
}

fn output_word(word: &str, previous: &str) -> Kind {
    let lower = word.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Kind::Path;
    }
    if matches!(word, "->" | "=>" | "→" | "<-") {
        return Kind::Operator;
    }
    // « ! [rejected] » (git), « ✗ », « ✘ ».
    if matches!(word, "!" | "✗" | "✘" | "×") && previous.is_empty() {
        return Kind::Error;
    }
    if matches!(word, "✓" | "✔") {
        return Kind::Success;
    }
    let bare = lower.trim_matches(|letter: char| {
        matches!(
            letter,
            '[' | ']' | '(' | ')' | ':' | ',' | '.' | ';' | '!' | '*'
        )
    });
    let is = |words: &[&str]| words.contains(&bare);
    let count_is_zero = NONE.contains(&previous);
    if is(ERRORS) || is(WARNINGS) {
        return if count_is_zero {
            Kind::Success
        } else if is(ERRORS) {
            Kind::Error
        } else {
            Kind::Warning
        };
    }
    if is(SUCCESSES) {
        return Kind::Success;
    }
    if is(HINTS) {
        return Kind::Info;
    }
    Kind::Plain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(language: &str, content: &str) -> Vec<(Kind, String)> {
        tokens(language, content)
            .into_iter()
            .filter(|(_, text)| !text.trim().is_empty())
            .collect()
    }

    #[test]
    fn messages_stand_out_in_every_language() {
        for (message, error, fine, none) in [
            ("Error: access denied", "Error:", "Done", "no errors"),
            ("Erreur : accès refusé", "refusé", "réussi", "sans erreur"),
            (
                "Fehler: Zugriff verweigert",
                "Fehler:",
                "erfolgreich",
                "keine Fehler",
            ),
            ("Error: acceso denegado", "denegado", "éxito", "sin errores"),
            (
                "Errore: accesso negato",
                "Errore:",
                "completato",
                "nessun errore",
            ),
            (
                "Fout: toegang geweigerd",
                "Fout:",
                "voltooid",
                "geen fouten",
            ),
            ("Błąd: odmowa dostępu", "Błąd:", "pomyślnie", "brak błędów"),
            ("Erro: acesso negado", "Erro:", "sucesso", "sem erros"),
            (
                "Ошибка: отказано в доступе",
                "Ошибка:",
                "успешно",
                "без ошибок",
            ),
            (
                "Помилка: відмовлено в доступі",
                "Помилка:",
                "успішно",
                "немає помилок",
            ),
        ] {
            has("", message, Kind::Error, error);
            has("", &format!("» {fine}"), Kind::Success, fine);
            let word = none.split(' ').next_back().unwrap();
            has("", &format!("» {none}"), Kind::Success, word);
        }
    }

    fn has(language: &str, content: &str, kind: Kind, text: &str) {
        assert!(
            kinds(language, content).contains(&(kind, text.to_string())),
            "{content:?} : {text:?} devrait être {kind:?}, obtenu {:?}",
            kinds(language, content)
        );
    }

    #[test]
    fn the_text_never_changes() {
        for (language, content) in [
            (
                "bash",
                "cd /srv/dbb && docker compose exec server dbb-server user add thomas",
            ),
            (
                "bash",
                "sudo -u postgres psql -c \"SELECT '$x' FROM t;\" 2>&1 | tail -n 5 # fin",
            ),
            (
                "bash",
                "for f in *.log; do\n  gzip \"$f\" \\\n    --best\ndone",
            ),
            (
                "sh",
                "PORT=8080 npm start > out.log\necho $(date +%F) ${HOME} 'a b'",
            ),
            (
                "powershell",
                "Get-Process -Name chrome | Stop-Process -Force\n$env:PATH",
            ),
            ("cmd", "dir /S C:\\Users\\moi\necho %USERPROFILE%"),
            ("console", "$ ls -la\ntotal 0\n# apt update\n# une note"),
            (
                "",
                "! [rejected]        main -> main (fetch first)\nerror: failed to push some refs",
            ),
            ("", "« ça » \"pas fermé\nhttps://exemple.fr ✓ 0 errors"),
            ("json", "{\"a\": \"<b>\"}"),
            ("bash", "echo 'pas fermé\\"),
        ] {
            let joined: String = tokens(language, content)
                .into_iter()
                .map(|(_, text)| text)
                .collect();
            assert_eq!(joined, content);
        }
    }

    #[test]
    fn commands_options_and_arguments_are_told_apart() {
        let line = "cd /srv/dbb && docker compose exec server dbb-server user add thomas";
        has("bash", line, Kind::Command, "cd");
        has("bash", line, Kind::Path, "/srv/dbb");
        has("bash", line, Kind::Operator, "&&");
        has("bash", line, Kind::Command, "docker");
        has("bash", line, Kind::Subcommand, "compose");
        has("bash", line, Kind::Subcommand, "exec");
        has("bash", line, Kind::Plain, "server");

        let line = "sudo -u postgres psql --port=5432 \"$DB\" 2>&1 | grep -v foo # note";
        has("sh", line, Kind::Command, "sudo");
        has("sh", line, Kind::Command, "psql");
        has("sh", line, Kind::Flag, "--port");
        has("sh", line, Kind::Number, "5432");
        has("sh", line, Kind::Variable, "$DB");
        has("sh", line, Kind::Operator, "2>&1");
        has("sh", line, Kind::Command, "grep");
        has("sh", line, Kind::Comment, "# note");

        has("bash", "FOO=bar npm run dev", Kind::Variable, "FOO");
        has("bash", "FOO=bar npm run dev", Kind::Command, "npm");
        has("bash", "echo $(whoami)", Kind::Command, "whoami");
        has(
            "powershell",
            "Stop-Process -Name x",
            Kind::Command,
            "Stop-Process",
        );
        has("cmd", "dir /S", Kind::Flag, "/S");
    }

    #[test]
    fn terminal_messages_show_what_went_wrong() {
        let message = "! [rejected] main -> main (fetch first)\nerror: failed to push some refs";
        assert_eq!(syntax("", message), Syntax::Output);
        assert_eq!(syntax("code", message), Syntax::Output);
        has("", message, Kind::Error, "!");
        has("", message, Kind::Error, "[rejected]");
        has("", message, Kind::Error, "error:");
        has("", "warning: 0 errors", Kind::Warning, "warning:");
        has("", "warning: 0 errors", Kind::Success, "errors");
        has("", "Ouvre https://x.fr", Kind::Path, "https://x.fr");
    }

    #[test]
    fn blocks_without_a_language_are_recognized() {
        assert_eq!(syntax("", "git push\ncargo test"), Syntax::Shell);
        assert_eq!(syntax("", "# étape 1\ngit pull --rebase"), Syntax::Shell);
        assert_eq!(syntax("", "$ git push\nerror: x"), Syntax::Session);
        assert_eq!(syntax("bash", "$ ls\nfichier"), Syntax::Session);
        assert_eq!(syntax("", "bind() to 0.0.0.0:80 failed"), Syntax::Output);
        assert_eq!(syntax("json", "{}"), Syntax::Plain);
        assert_eq!(syntax("rust", "fn main() {}"), Syntax::Plain);
    }

    #[test]
    fn only_commands_go_to_the_terminal() {
        assert_eq!(
            commands("bash", "# étape 1\ncd /tmp # ici\n\nls -la"),
            Some("cd /tmp\nls -la".into())
        );
        assert_eq!(
            commands(
                "console",
                "$ git add . && \\\n  git commit\n[main 1a2b] ok\nthomas@mac ~ % ls"
            ),
            Some("git add . && \\\n  git commit\nls".into())
        );
        assert_eq!(commands("", "error: failed"), None);
        assert_eq!(commands("json", "{}"), None);
        assert_eq!(commands("bash", "# rien d'autre"), None);
        assert_eq!(
            commands("bash", "echo '# pas un commentaire'"),
            Some("echo '# pas un commentaire'".into())
        );
    }

    #[test]
    fn html_is_escaped_and_colored() {
        let html = html("bash", "echo \"<b>\" && rm -rf ./x");
        assert!(html.contains("<span class=\"tok-cmd\">echo</span>"));
        assert!(html.contains("&lt;b&gt;"));
        assert!(html.contains("<span class=\"tok-flag\">-rf</span>"));
        assert!(!html.contains("<b>"));
    }

    #[test]
    fn prompts_are_recognized() {
        assert_eq!(prompt_len("$ ls"), Some(2));
        assert_eq!(prompt_len("thomas@mac ~ % ls"), Some(15));
        assert_eq!(prompt_len("root@vps:~# apt update"), Some(12));
        assert_eq!(prompt_len("PS C:\\Users\\moi> dir"), Some(17));
        assert_eq!(prompt_len("C:\\>dir"), Some(4));
        assert_eq!(prompt_len("écris à a@b.fr # merci"), None);
        assert_eq!(prompt_len("ls $HOME"), None);
    }
}
