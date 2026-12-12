mod lexer;
use lexer::{lex, lex_sql};

const SQL_CLAUSES: &[&str] = &[
    "SELECT",
    "FROM",
    "WHERE",
    "GROUP BY",
    "HAVING",
    "ORDER BY",
    "LIMIT",
    "OFFSET",
    "UNION",
    "EXCEPT",
    "INTERSECT",
    "JOIN",
    "LEFT JOIN",
    "RIGHT JOIN",
    "INNER JOIN",
    "CROSS JOIN",
    "ON",
    "VALUES",
    "SET",
    "RETURNING",
    "WHEN",
    "ELSE",
    "END",
];

pub(super) fn format_sql(source: &str) -> String {
    let tokens = lex_sql(source);
    let mut output = String::new();
    let mut indent = 0usize;
    let mut parens = 0usize;
    let mut previous = String::new();
    let mut skip_next = false;

    for (index, token) in tokens.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        let upper = token.to_ascii_uppercase();
        let next = tokens.get(index + 1).map(String::as_str).unwrap_or("");
        let phrase = match (upper.as_str(), next.to_ascii_uppercase().as_str()) {
            ("GROUP", "BY") => Some("GROUP BY"),
            ("ORDER", "BY") => Some("ORDER BY"),
            ("LEFT", "JOIN") => Some("LEFT JOIN"),
            ("RIGHT", "JOIN") => Some("RIGHT JOIN"),
            ("INNER", "JOIN") => Some("INNER JOIN"),
            ("CROSS", "JOIN") => Some("CROSS JOIN"),
            _ => None,
        };
        let clause_text = phrase.unwrap_or(upper.as_str());
        if phrase.is_some() {
            skip_next = true;
        }
        let clause = SQL_CLAUSES.contains(&clause_text);
        if clause && !output.trim().is_empty() {
            trim_spaces(&mut output);
            output.push('\n');
            indent = if matches!(
                clause_text,
                "JOIN" | "LEFT JOIN" | "RIGHT JOIN" | "INNER JOIN" | "CROSS JOIN" | "ON"
            ) {
                1
            } else {
                0
            };
            push_indent(&mut output, indent);
        } else if output.is_empty() {
            push_indent(&mut output, indent);
        } else if token == "," {
            trim_spaces(&mut output);
            output.push_str(",\n");
            push_indent(&mut output, indent + usize::from(parens > 0));
        } else if token == ")" {
            trim_spaces(&mut output);
            parens = parens.saturating_sub(1);
        } else if token == "(" {
            trim_spaces(&mut output);
            output.push('(');
            parens += 1;
            previous.clone_from(token);
            continue;
        } else if token == ";" {
            trim_spaces(&mut output);
            output.push(';');
            output.push('\n');
            push_indent(&mut output, 0);
            previous.clone_from(token);
            continue;
        } else if !output.ends_with([' ', '\n', '(']) && !matches!(token.as_str(), "." | ";") {
            output.push(' ');
        }

        if token.starts_with("--") || token.starts_with("/*") {
            trim_spaces(&mut output);
            output.push_str(token);
            if token.starts_with("--") {
                output.push('\n');
                push_indent(&mut output, indent);
            }
        } else if !matches!(token.as_str(), ")" | ".") && matches!(previous.as_str(), ".") {
            trim_spaces(&mut output);
            output.push_str(token);
        } else {
            output.push_str(if phrase.is_some() {
                clause_text
            } else if is_sql_keyword(&upper) {
                upper.as_str()
            } else {
                token
            });
        }
        previous.clone_from(token);
    }
    output.trim().to_string() + "\n"
}

pub(super) fn format_source(source: &str) -> String {
    let tokens = lex(source);
    let mut output = String::new();
    let mut indent = 0usize;
    let mut parens = 0usize;
    let mut previous = String::new();
    let mut line_start = true;

    for (index, token) in tokens.iter().enumerate() {
        let next = tokens.get(index + 1).map(String::as_str).unwrap_or("");
        match token.as_str() {
            "{" => {
                trim_spaces(&mut output);
                if !output.is_empty() && !output.ends_with([' ', '\n']) {
                    output.push(' ');
                }
                output.push('{');
                indent += 1;
                newline(&mut output);
                line_start = true;
            }
            "}" => {
                trim_spaces(&mut output);
                indent = indent.saturating_sub(1);
                if !line_start {
                    output.push('\n');
                }
                push_indent(&mut output, indent);
                output.push('}');
                line_start = false;
                if !matches!(next, ";" | ")" | "]" | "," | "." | "?.")
                    && !matches!(next, "else" | "catch" | "finally")
                {
                    newline(&mut output);
                    line_start = true;
                }
            }
            "(" => {
                if matches!(
                    previous.as_str(),
                    "if" | "for" | "while" | "switch" | "catch" | "synchronized"
                ) {
                    output.push(' ');
                }
                output.push('(');
                parens += 1;
                line_start = false;
            }
            ")" => {
                trim_spaces(&mut output);
                output.push(')');
                parens = parens.saturating_sub(1);
                line_start = false;
            }
            "[" => {
                trim_spaces(&mut output);
                output.push('[');
                line_start = false;
            }
            "]" => {
                trim_spaces(&mut output);
                output.push(']');
                line_start = false;
            }
            "." | "?." => {
                trim_spaces(&mut output);
                output.push_str(token);
                line_start = false;
            }
            ";" => {
                trim_spaces(&mut output);
                output.push(';');
                if parens == 0 {
                    newline(&mut output);
                    line_start = true;
                } else {
                    output.push(' ');
                    line_start = false;
                }
            }
            "," => {
                trim_spaces(&mut output);
                output.push_str(", ");
                line_start = false;
            }
            "++" | "--" => {
                trim_spaces(&mut output);
                output.push_str(token);
                line_start = false;
            }
            "!" | "~" => {
                trim_spaces(&mut output);
                output.push_str(token);
                line_start = false;
            }
            operator if is_operator(operator) => {
                trim_spaces(&mut output);
                let unary = matches!(operator, "+" | "-")
                    && (previous.is_empty()
                        || is_operator(&previous)
                        || matches!(previous.as_str(), "(" | "[" | "," | "return"));
                if !unary && !output.is_empty() && !output.ends_with('\n') {
                    output.push(' ');
                }
                output.push_str(operator);
                output.push(' ');
                line_start = false;
            }
            _ if token.starts_with("//") => {
                ensure_token_spacing(&mut output);
                output.push_str(token);
                newline(&mut output);
                line_start = true;
            }
            _ if token.starts_with("/*") => {
                ensure_token_spacing(&mut output);
                output.push_str(token);
                newline(&mut output);
                line_start = true;
            }
            _ => {
                if line_start {
                    push_indent(&mut output, indent);
                    line_start = false;
                }
                if needs_word_space(&previous, token) {
                    output.push(' ');
                }
                output.push_str(token);
            }
        }
        previous.clone_from(token);
    }
    output.trim().to_string() + "\n"
}

fn is_sql_keyword(word: &str) -> bool {
    SQL_CLAUSES.contains(&word)
        || matches!(
            word,
            "AS" | "DISTINCT"
                | "ALL"
                | "AND"
                | "OR"
                | "NOT"
                | "NULL"
                | "IS"
                | "IN"
                | "LIKE"
                | "BETWEEN"
                | "CASE"
                | "ASC"
                | "DESC"
                | "WITH"
                | "RECURSIVE"
                | "CREATE"
                | "TABLE"
                | "INDEX"
                | "INSERT"
                | "INTO"
                | "UPDATE"
                | "DELETE"
                | "EXPLAIN"
                | "QUERY"
                | "PLAN"
                | "IF"
                | "EXISTS"
                | "PRIMARY"
                | "KEY"
                | "FOREIGN"
                | "REFERENCES"
                | "DEFAULT"
                | "UNIQUE"
                | "CHECK"
                | "CONSTRAINT"
                | "INTEGER"
                | "TEXT"
                | "REAL"
                | "BLOB"
                | "BOOLEAN"
                | "INT"
                | "VARCHAR"
        )
}

fn is_operator(token: &str) -> bool {
    matches!(
        token,
        "=" | "+"
            | "-"
            | "*"
            | "/"
            | "%"
            | "=="
            | "==="
            | "!="
            | "!=="
            | "<"
            | ">"
            | "<="
            | ">="
            | "&&"
            | "||"
            | "??"
            | "=>"
            | "+="
            | "-="
            | "*="
            | "/="
            | "**"
            | "|"
            | "&"
            | "^"
            | "in"
            | "instanceof"
            | "as"
    )
}

fn needs_word_space(previous: &str, token: &str) -> bool {
    if previous.is_empty() || token.starts_with(['/', '*']) {
        return false;
    }
    !matches!(previous, "(" | "[" | "." | "?." | "!" | "~")
        && !matches!(token, ")" | "]" | "." | "?." | ";" | ",")
}

fn ensure_token_spacing(output: &mut String) {
    if !output.is_empty() && !output.ends_with([' ', '\n']) {
        output.push(' ');
    }
}

fn trim_spaces(output: &mut String) {
    while output.ends_with(' ') {
        output.pop();
    }
}

fn newline(output: &mut String) {
    trim_spaces(output);
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
}

fn push_indent(output: &mut String, indent: usize) {
    output.push_str(&"    ".repeat(indent));
}
