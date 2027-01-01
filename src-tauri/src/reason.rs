//! Why an installer failed, in one line for the screen. Folders are cut out: players see only the name of the file.

/// "File not found: D:\Games\DCS World\Mods\x.lua" -> "File not found: x.lua"
pub fn hide_paths(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let drive = |i: usize| i + 2 < c.len() && c[i].is_ascii_alphabetic() && c[i + 1] == ':' && matches!(c[i + 2], '\\' | '/') && (i == 0 || !c[i - 1].is_alphanumeric());
    let quote = |x: char| matches!(x, '\'' | '"' | '«' | '»' | '“' | '”' | '\n' | '\r');
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        let start = i;
        if drive(i) {
            // names have spaces in them, so a full path goes on up to a quote, a colon or the next full path
            i += 3;
            while i < c.len() && !quote(c[i]) && c[i] != ':' && !drive(i) {
                i += 1;
            }
        } else if quote(c[i]) || c[i].is_whitespace() || c[i] == '(' {
            out.push(c[i]);
            i += 1;
            continue;
        } else {
            while i < c.len() && !quote(c[i]) && !c[i].is_whitespace() && (i == start || !drive(i)) {
                i += 1;
            }
        }
        let part: String = c[start..i].iter().collect();
        if drive(start) {
            out.push_str(part[2..].split(['\\', '/']).rfind(|x| !x.trim().is_empty()).unwrap_or("").trim_start());
        } else if part.contains('\\') {
            out.push_str(part.split('\\').rfind(|x| !x.is_empty()).unwrap_or(""));
        } else {
            out.push_str(&part);
        }
    }
    out
}

/// Puts *** in place of the Windows user: the folder after "Users" and every folder with that name.
pub fn hide_user(s: &str, names: &[&str]) -> String {
    let names: Vec<String> = names.iter().map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()).collect();
    let line = |l: &str| {
        let mut after_users = false;
        let parts: Vec<&str> = l.split('\\').collect();
        let last = parts.len() - 1;
        let out: Vec<&str> = parts.iter().enumerate().map(|(i, p)| {
            let hide = i > 0 && (after_users || names.contains(&p.trim().to_lowercase()));
            after_users = i < last && i > 0 && p.eq_ignore_ascii_case("users");
            if hide { "***" } else { p }
        }).collect();
        out.join("\\")
    };
    s.split("\r\n").map(line).collect::<Vec<_>>().join("\r\n")
}

/// The line "ERROR: ..." of the installer (the last one), else the first thing PowerShell itself complained about.
pub fn find(out: &[String], err: &[String]) -> Option<String> {
    let told = out.iter().chain(err).rev().find_map(|l| l.trim().strip_prefix("ERROR").map(|x| x.trim_start_matches(':').trim())).filter(|x| !x.is_empty());
    let line = told.or_else(|| err.iter().map(|l| l.trim()).find(|l| !l.is_empty()))?;
    let text = hide_paths(line);
    let mut short: String = text.trim().chars().take(300).collect();
    if !short.ends_with(['.', '!', '?', '…']) {
        short.push(if text.trim().chars().count() > 300 { '…' } else { '.' });
    }
    Some(short)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_of_files_are_left() {
        for (from, to) in [
            (r"File not found: D:\SteamLibrary\steamapps\common\DCS World\Input\keyboard\default.lua", "File not found: default.lua"),
            (r"The process cannot access the file 'C:\Users\Іван Петров\Saved Games\DCS\web.dds' because it is used.", "The process cannot access the file 'web.dds' because it is used."),
            (r"The package is incomplete: files\FCTabletWeb\web\M29Video.dll is missing. Unpack it.", "The package is incomplete: M29Video.dll is missing. Unpack it."),
            (r"C:\Program Files (x86)\Steam\a.lua: Access is denied", "a.lua: Access is denied"),
            (r"from D:\a b\x.lua to E:\c d\", "from x.lua to c d"),
            ("DCS is running. Close DCS completely (100%).", "DCS is running. Close DCS completely (100%)."),
        ] {
            assert_eq!(hide_paths(from), to);
        }
    }

    #[test]
    fn a_report_does_not_name_the_user() {
        let s = "Saved Games: C:\\Users\\Ivan P\\Saved Games\\DCS\r\nMods folder: D:\\ivan\\HyperWest Mods\r\nDCS folder: D:\\SteamLibrary\\DCSWorld";
        assert_eq!(hide_user(s, &["ivan", ""]), "Saved Games: C:\\Users\\***\\Saved Games\\DCS\r\nMods folder: D:\\***\\HyperWest Mods\r\nDCS folder: D:\\SteamLibrary\\DCSWorld");
    }

    #[test]
    fn the_reason_is_the_line_of_the_installer() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(find(&v(&["DCS: D:\\x", "", "ERROR: no 'return res' line in D:\\DCS World\\default.lua\r"]), &v(&["noise"])).unwrap(), "no 'return res' line in default.lua.");
        assert_eq!(find(&v(&["Done"]), &v(&["", "Access is denied."])).unwrap(), "Access is denied.");
        assert_eq!(find(&v(&["Done"]), &[]), None);
    }
}
