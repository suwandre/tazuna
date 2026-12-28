//! The small programs a command line carries: what a sed or awk script writes to and starts, and whether the text of a
//! Python, Node, Perl, Ruby or PHP program writes in one of the plain ways.

/// The files a sed script writes (`w`, `s///w`). None: it starts a command (`e`), or it cannot be read.
pub(super) fn sed(text: &str) -> Option<Vec<String>> {
    // GNU's sed ends a pattern at the next slash, a Mac's not inside brackets: what either would write counts
    let both = |t: &str| -> Vec<Vec<String>> { [false, true].iter().filter_map(|b| sed_as(&t.chars().collect::<Vec<_>>(), *b)).collect() };
    let told = variables(text);
    if told.trim() == "1" && text.trim().len() > 2 {
        return None; // the whole of it in a variable
    }
    let mut read = both(text);
    if read.is_empty() {
        // "$start,${end}p": the shell's variables, most often numbers
        read = both(&told);
    }
    (!read.is_empty()).then(|| read.concat())
}

/// `$name`, `${...}`, `$(...)` and `$((...))` as "1".
fn variables(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('$') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        let len = match rest.strip_prefix('{').and_then(|r| r.find('}')) {
            Some(end) => end + 2,
            None if rest.starts_with('(') => {
                // (a bracket in quotes is a character: "$(grep -n 'fn key(' a.rs)")
                let (mut depth, mut quote) = (0, None);
                rest.char_indices().find_map(|(i, c)| {
                    match (quote, c) {
                        (Some(q), _) => quote = (c != q).then_some(q),
                        (None, '"' | '\'') => quote = Some(c),
                        (None, '(') => depth += 1,
                        (None, ')') => depth -= 1,
                        _ => {}
                    }
                    (depth == 0).then_some(i + 1)
                }).unwrap_or(0)
            }
            None => rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').count(),
        };
        out.push(if len == 0 { '$' } else { '1' });
        rest = &rest[len..];
    }
    out + rest
}

fn sed_as(cs: &[char], brackets: bool) -> Option<Vec<String>> {
    let mut files = vec![];
    let mut i = 0;
    // up to the next `end`, past it
    let part = |mut i: usize, end: char, pattern: bool| -> Option<usize> {
        let mut inside = false;
        while let Some(&c) = cs.get(i) {
            i += 1;
            if c == '\\' && !inside {
                i += 1;
            } else if inside {
                inside = c != ']';
            } else if c == end {
                return Some(i);
            } else if c == '[' && pattern && brackets {
                inside = true;
                // ("[]a]", "[^]a]": the first one is a character)
                i += usize::from(cs.get(i) == Some(&'^'));
                i += usize::from(cs.get(i) == Some(&']'));
            }
        }
        None
    };
    let line = |i: usize| cs[i.min(cs.len())..].iter().position(|c| *c == '\n').map_or(cs.len(), |n| i + n);
    while let Some(&c) = cs.get(i) {
        i += 1;
        match c {
            // between commands, and what an address is made of
            c if c.is_whitespace() || c.is_ascii_digit() || matches!(c, ';' | '{' | '}' | ',' | '$' | '+' | '~' | '!') => {}
            '/' => {
                i = part(i, '/', true)?;
                while matches!(cs.get(i), Some('I' | 'M')) {
                    i += 1;
                }
            }
            '\\' => i = part(i + 1, *cs.get(i)?, true)?,
            's' | 'y' => {
                let end = *cs.get(i).filter(|c| !matches!(c, '\n' | '\\'))?;
                i = part(part(i + 1, end, c == 's')?, end, false)?;
                while let Some(&f) = cs.get(i).filter(|_| c == 's') {
                    match f {
                        'g' | 'p' | 'i' | 'I' | 'm' | 'M' | '0'..='9' => i += 1,
                        'w' => {
                            let to = line(i);
                            files.push(cs[i + 1..to].iter().collect::<String>().trim().to_string());
                            i = to;
                        }
                        'e' => return None,
                        _ => break,
                    }
                }
                if !cs.get(i).is_none_or(|c| c.is_whitespace() || matches!(c, ';' | '}' | '#')) {
                    return None;
                }
            }
            'w' | 'W' => {
                let to = line(i);
                files.push(cs[i..to].iter().collect::<String>().trim().to_string());
                i = to;
            }
            'a' | 'i' | 'c' => {
                i = line(i);
                // a line that ends in a backslash goes on
                while i < cs.len() && cs[i - 1] == '\\' {
                    i = line(i + 1);
                }
            }
            'r' | 'R' | '#' => i = line(i),
            ':' | 'b' | 't' | 'T' => while cs.get(i).is_some_and(|c| !matches!(c, ';' | '\n' | '}')) { i += 1 },
            'd' | 'D' | 'g' | 'G' | 'h' | 'H' | 'n' | 'N' | 'p' | 'P' | 'q' | 'Q' | 'l' | 'x' | 'z' | '=' | 'F' => {}
            _ => return None,
        }
    }
    Some(files)
}

/// The files an awk program writes and the commands it starts. None: one of them is not written out.
pub(super) fn awk(text: &str) -> Option<(Vec<String>, Vec<String>)> {
    let cs: Vec<char> = text.chars().collect();
    let (mut files, mut runs) = (vec![], vec![]);
    let (mut i, mut depth, mut prints, mut before) = (0, 0i32, None, '\n');
    // a string from its first quote on: its text, and where it ends
    let string = |mut i: usize| -> (String, usize) {
        let mut s = String::new();
        i += 1;
        while let Some(&c) = cs.get(i).filter(|c| **c != '"') {
            if c == '\\' {
                i += 1;
            }
            s.extend(cs.get(i));
            i += 1;
        }
        (s, i + 1)
    };
    let skip = |mut i: usize| { while matches!(cs.get(i), Some(' ' | '\t')) { i += 1 } i };
    // one string alone, up to where its command ends
    let whole = |i: usize| -> Option<(String, usize)> {
        let i = skip(i);
        let (s, to) = cs.get(i).filter(|c| **c == '"').map(|_| string(i))?;
        cs.get(skip(to)).is_none_or(|c| matches!(c, ';' | '}' | '\n' | ')' | '#')).then_some((s, to))
    };
    while let Some(&c) = cs.get(i) {
        let was = before;
        if !matches!(c, ' ' | '\t') {
            before = c;
        }
        match c {
            '"' => i = string(i).1,
            '#' => while cs.get(i).is_some_and(|c| *c != '\n') { i += 1 },
            // a pattern, where no value stands before it to divide
            '/' if !(was.is_alphanumeric() || matches!(was, '_' | ')' | ']' | '"' | '$')) => {
                i += 1;
                let mut inside = false;
                while let Some(&c) = cs.get(i).filter(|c| **c != '\n' && (inside || **c != '/')) {
                    inside = if inside { c != ']' } else { c == '[' };
                    i += if c == '\\' { 2 } else { 1 };
                }
                i += 1;
            }
            '(' | '[' => (depth, i) = (depth + 1, i + 1),
            ')' | ']' => (depth, i) = (depth - 1, i + 1),
            ';' | '\n' | '{' | '}' => (prints, i) = (None, i + 1),
            '>' if prints == Some(depth) => {
                let (f, to) = whole(i + 1 + usize::from(cs.get(i + 1) == Some(&'>')))?;
                files.push(f);
                i = to;
            }
            '|' if cs.get(i + 1) == Some(&'|') => i += 2,
            '|' if prints == Some(depth) => {
                let (r, to) = whole(i + 1)?;
                runs.push(r);
                i = to;
            }
            // "command" | getline
            '|' => return None,
            c if c.is_alphabetic() || c == '_' => {
                let from = i;
                while cs.get(i).is_some_and(|c| c.is_alphanumeric() || *c == '_') {
                    i += 1;
                }
                match cs[from..i].iter().collect::<String>().as_str() {
                    "print" | "printf" => prints = Some(depth),
                    "system" => {
                        let at = skip(i);
                        let (r, to) = cs.get(at).filter(|c| **c == '(').and_then(|_| whole(at + 1))?;
                        runs.push(r);
                        i = to;
                    }
                    _ => {}
                }
            }
            _ => i += 1,
        }
    }
    Some((files, runs))
}

/// Whether a program's text writes a file, sends something or starts a command, in the plain ways to.
pub(super) fn writes(language: &str, text: &str) -> bool {
    const PLAIN: &[&str] = &["write_text(", "write_bytes(", "writeFile", "appendFile", "createWriteStream", "unlink(", "unlinkSync", "rmSync", ".rm(", "rmdir", "rmtree", "os.remove", "os.rename", "os.replace", "os.makedirs", "os.mkdir",
        "os.chmod", "os.chown", "os.symlink", "os.link(", "os.truncate", "os.exec", "os.spawn", "O_WRONLY", "O_RDWR", "O_CREAT", ".mkdir(", ".touch(", ".rename(", "renameSync", "mkdirSync", "symlinkSync", "chmodSync", "truncateSync", "cpSync",
        "copyFile", "shutil.", "File.write", "File.delete", "File.rename", "FileUtils", "file_put_contents", "subprocess", ".system(", ".popen(", "pty.spawn", "child_process", "execSync", "spawnSync", "Bun.write", "Deno.write", "Deno.remove",
        "Deno.Command", "Deno.run", "requests.post", "requests.put", "requests.patch", "requests.delete", "'POST'", "\"POST\"", "'PUT'", "\"PUT\"", "'DELETE'", "\"DELETE\"", "'PATCH'", "\"PATCH\""];
    // the ones whose functions stand without a dot or a bracket
    const BARE: &[&str] = &["unlink", "rename", "mkdir", "rmdir", "system", "exec", "qx", "symlink", "chmod", "chown", "truncate", "popen", "spawn", "fork", "shell_exec", "passthru", "proc_open", "syswrite"];
    // what R and Julia write with
    const OTHERS: &[&str] = &["system(", "system2(", "unlink(", "writeLines(", "write.", "saveRDS(", "file.remove(", "file.rename(", "file.copy(", "file.create(", "sink(", "run(`", "rm(", "write(", "mv(", "cp("];
    let bare = matches!(language, "perl" | "ruby" | "php");
    let text = &renamed(text);
    imports(text) || (matches!(language, "Rscript" | "julia") && OTHERS.iter().any(|m| text.contains(m))) || (text.contains("urlopen(") && text.contains("data=")) || PLAIN.iter().any(|m| text.contains(m))
        || opens(text)
        || (bare && (text.contains('`') || text.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| BARE.contains(&w))))
        // open(F, ">x"), open my $f, '>', 'x'
        || (language == "perl" && text.contains("open") && ["\">", "'>", "\"+<", "'+<", "\"|", "'|"].iter().any(|m| text.contains(m)))
}

/// "import os as o": its functions by the module's own name.
fn renamed(text: &str) -> String {
    text.split(['\n', ';']).filter_map(|l| l.trim().strip_prefix("import ")).flat_map(|l| l.split(',')).filter_map(|m| m.trim().split_once(" as ")).filter(|(m, _)| matches!(m.trim(), "os" | "shutil" | "posix"))
        .fold(text.to_string(), |t, (m, n)| {
            let (m, n) = (if m.trim() == "posix" { "os" } else { m.trim() }, format!("{}.", n.trim()));
            t.rmatch_indices(&n).filter(|(i, _)| !t[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.')).fold(t.clone(), |out, (i, _)| format!("{}{m}.{}", &out[..i], &out[i + n.len()..]))
        })
}

/// The functions that change something, taken out of their module: "from os import system", "const {rm} = require('fs')".
fn imports(text: &str) -> bool {
    const OS: &[&str] = &["*", "system", "popen", "remove", "unlink", "rename", "renames", "replace", "rmdir", "removedirs", "mkdir", "makedirs", "chmod", "chown", "symlink", "link", "truncate", "open", "write", "fork", "kill", "putenv"];
    const FS: &[&str] = &["rm", "rmdir", "unlink", "rename", "mkdir", "cp", "chmod", "chown", "symlink", "link", "truncate", "open", "write", "mkdtemp"];
    // ("system as s", "rm: gone")
    let any = |names: &str, of: &[&str]| names.split([',', '(', ')', '{', '}']).filter_map(|n| n.split(|c: char| c.is_whitespace() || c == ':').find(|w| !w.is_empty())).any(|n| of.contains(&n) || (of == OS && ["exec", "spawn", "posix_spawn"].iter().any(|p| n.starts_with(p))));
    let python = text.match_indices("from ").filter_map(|(i, _)| text[i + 5..].split_once(" import ")).any(|(module, names)| {
        let names = if names.trim_start().starts_with('(') { names.split(')').next() } else { names.split(['\n', ';']).next() }.unwrap_or_default();
        match module.trim() {
            "os" | "posix" | "nt" => any(names, OS),
            "shutil" => !names.trim().split(',').all(|n| matches!(n.trim(), "which" | "disk_usage" | "get_terminal_size")),
            "pty" => true,
            _ => false,
        }
    });
    python || text.match_indices('}').any(|(i, _)| {
        let behind = text[i + 1..].trim_start().trim_start_matches(['=', ' ']);
        let module = behind.trim_start_matches("await ").trim_start_matches("import(").trim_start_matches("require(").trim_start_matches("from").trim_start();
        ["fs", "node:fs"].iter().any(|m| module.get(1..).is_some_and(|r| r.strip_prefix(m).is_some_and(|r| r.starts_with(['\'', '"', '/'])))) && text[..i].rfind('{').is_some_and(|at| any(&text[at + 1..i], FS))
    })
}

/// open(path, "w"), and path.open("w").
fn opens(text: &str) -> bool {
    text.match_indices("open").any(|(i, _)| {
        let Some(behind) = ["(", "Sync("].iter().find_map(|p| text[i + 4..].strip_prefix(p)) else { return false };
        let head = &text[..i];
        let owner = head.strip_suffix('.').map(|h| h.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or_default());
        if owner.is_none() && head.ends_with(|c: char| c.is_alphanumeric()) && !head.ends_with("fd") {
            return false; // urlopen
        }
        // (of a path itself the mode comes first)
        let path_first = owner.is_none_or(|o| matches!(o, "os" | "io" | "codecs" | "gzip" | "bz2" | "lzma" | "tarfile" | "zipfile" | "wave" | "dbm" | "shelve" | "builtins" | "tokenize" | "aiofiles" | "Image" | "fs" | "promises" | "fsp" | "File" | "IO"));
        arguments(behind).iter().enumerate().any(|(at, a)| {
            let named = a.strip_prefix("mode").map(|m| m.trim_start().trim_start_matches(['=', ':']).trim());
            let mode = named.unwrap_or(a);
            let told = ['"', '\''].iter().find_map(|q| mode.strip_prefix(*q)?.strip_suffix(*q)).map(|m| m.split(':').next().unwrap_or(m));
            (named.is_some() || at >= usize::from(path_first)) && told.is_some_and(|m| (1..=4).contains(&m.len()) && m.chars().all(|c| "rwaxbtU+".contains(c)) && m.contains(['w', 'a', 'x', '+']))
        })
    })
}

/// A call's arguments, from behind its bracket to the one that closes it.
fn arguments(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let (mut depth, mut quote, mut escaped) = (0, None, false);
    for c in text.chars().take(600) {
        match (quote, c) {
            (Some(q), _) => quote = (escaped || c != q).then_some(q),
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') if depth == 0 => break,
            (None, ')' | ']' | '}') => depth -= 1,
            (None, ',') if depth == 0 => {
                out.push(String::new());
                continue;
            }
            _ => {}
        }
        escaped = c == '\\' && !escaped;
        out.last_mut().unwrap().push(c);
    }
    out.iter().map(|a| a.trim().to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sed_script_says_what_it_writes() {
        let none = Some(vec![]);
        for s in ["1,20p", "s/a/b/g", "s|/w |/e |gp", "/foo/,/bar/p", "$d", "$!N;s/\\n/ /;P;D", "/x/{s/a/b/;p;}", "s/[/]/x/", "s/[^/]*$//", "y/abc/xyz/", ":a;N;$!ba;s/\\n/ /g", "/^$/d", "a\\\nwhat else\n", "1!G;h;$!d", "\\,x,d", "5q", "s/x/w y/", "$start,${end}p",
            "${n}p", "$n,$((n+40))p", "$(grep -n 'fn key(' a.rs | cut -d: -f1),+12p", "s/$a:$(date)/x/", "s/we/ew/2", "# w x\np", "/a/I,+3p", "s/$a/$b/g"] {
            assert_eq!(sed(s), none, "{s}");
        }
        for (s, f) in [("w out", "out"), ("s/a/b/w out", "out"), ("s/a/b/gw out.txt\np", "out.txt"), ("/x/w out", "out"), ("1,3W a b", "a b"), ("p;w /dev/stdout", "/dev/stdout")] {
            assert_eq!(sed(s).unwrap().first().map(String::as_str), Some(f), "{s}");
        }
        // (a pattern the two read differently)
        assert_eq!(sed("s/[/]/;w out\n#/"), Some(vec!["out".into()]));
        for s in ["$script", "$(cat script)", "1e rm x", "e", "s/a/b/e", "s/a/b/ge", "s/a", "s/a/b/k", "k"] {
            assert_eq!(sed(s), None, "{s}");
        }
    }

    #[test]
    fn an_awk_program_says_what_it_writes_and_starts() {
        let none = Some((vec![], vec![]));
        for s in ["{print $1}", "$1 > 5 {print $2}", "{if ($1 > 5) print}", "{print ($1 > 5)}", "{print ($1 > 5) ? \"a\" : \"b\"}", "NR>1{s+=$3} END{printf \"%d > %s\\n\", s, \"x|y\"}", "/a>b|c/ || /\"/ {n++} END{print n}", "BEGIN{while((getline l < \"f\")>0) print l}",
            "{print a[$1]/2 # > x\n}", "$1 ~ /[/]>/ {print}", "{print; if ($2>3) n++}"] {
            assert_eq!(awk(s), none, "{s}");
        }
        assert_eq!(awk("{print > \"out\"}"), Some((vec!["out".into()], vec![])));
        assert_eq!(awk("{printf \"%s\", $1 >> \"/dev/stderr\"; n++}"), Some((vec!["/dev/stderr".into()], vec![])));
        assert_eq!(awk("{print $1 | \"sort -rn\"}"), Some((vec![], vec!["sort -rn".into()])));
        assert_eq!(awk("BEGIN{system(\"rm x\")}"), Some((vec![], vec!["rm x".into()])));
        for s in ["{print > $1}", "{print > $1\".txt\"}", "{print > \"a\" $1}", "{print | c}", "BEGIN{\"rm x\" | getline}", "{system(\"rm \" $1)}", "{system($0)}"] {
            assert_eq!(awk(s), None, "{s}");
        }
    }

    #[test]
    fn a_programs_text_says_whether_it_writes() {
        for (l, s) in [("python", "import json;print(json.load(open(\"a\"))[\"x\"])"), ("python", "print(open('w').read())"), ("python", "d=open(p, 'r', encoding='utf-8').read()"), ("python", "with open(f, \"rb\") as h: print(h.read(4), \"w\")"),
            ("python", "from urllib.request import urlopen; print(urlopen(\"http://x\", None).read())"), ("python", "import tarfile; print(tarfile.open('a', 'r:gz').getnames())"), ("node", "console.log(`${require('./package.json').version}`)"),
            ("node", "const m=/a(b)/.exec(s)"), ("perl", "print if /x/"), ("ruby", "puts File.read(\"a\")")] {
            assert!(!writes(l, s), "{s}");
        }
        for (l, s) in [("python", "open('a','w').write('x')"), ("python", "open(os.path.join(a, 'b'), mode=\"a\")"), ("python", "Path('a').open('w')"), ("python", "io.open('a', 'wb')"), ("python", "os.fdopen(1, 'w')"), ("python", "tarfile.open('a', 'w:gz')"),
            ("python", "open(f(x, 'y'),\n 'w+')"), ("python", "__import__('os').system('rm x')"), ("node", "fs.openSync('a','w')"), ("perl", "unlink \"x\""), ("perl", "open(my $f, '>', 'x')"), ("perl", "`rm x`"), ("ruby", "File.open('a','w')"),
            ("ruby", "system 'rm x'"), ("php", "exec('rm x');")] {
            assert!(writes(l, s), "{s}");
        }
    }
}
