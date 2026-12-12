pub(super) fn lex(source: &str) -> Vec<String> {
    lex_mode(source, false)
}

pub(super) fn lex_sql(source: &str) -> Vec<String> {
    lex_mode(source, true)
}

fn lex_mode(source: &str, sql: bool) -> Vec<String> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        if sql && chars[i] == '-' && chars.get(i + 1) == Some(&'-') {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if chars[i] == '/' && chars.get(i + 1) == Some(&'/') {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
        } else if matches!(chars[i], '\'' | '"' | '`') {
            let quote = chars[i];
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i = (i + 2).min(chars.len());
                    continue;
                }
                if chars[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
        } else if chars[i].is_alphanumeric() || matches!(chars[i], '_' | '$') {
            i += 1;
            while i < chars.len() && (chars[i].is_alphanumeric() || matches!(chars[i], '_' | '$')) {
                i += 1;
            }
        } else {
            let operators = [
                "===", "!==", ">>>", "**=", "...", "=>", "==", "!=", "<=", ">=", "&&", "||", "??",
                "?.", "++", "--", "+=", "-=", "*=", "/=", "%=", "**", "<<", ">>",
            ];
            let rest: String = chars[i..].iter().take(3).collect();
            let found = operators.iter().find(|op| rest.starts_with(**op)).copied();
            i += found.map_or(1, str::len);
        }
        tokens.push(chars[start..i].iter().collect());
    }
    tokens
}
