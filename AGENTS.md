# AGENTS.md - Sparrow Launcher Contributor Rules

## 1. Dash style rule

1. Never use the em dash character in any file in this repo. This includes prose, comments, UI strings, docs, markdown, and code comments. Use a comma, a colon, parentheses, or a full stop to separate clauses instead.
2. In human readable prose (comments, UI text, docs, markdown body, commit messages), never use the hyphen minus character as sentence punctuation. That means no spaced hyphen as a stand in for a dash, and no double hyphen for a dash. Use a comma, a colon, parentheses, or a full stop instead.
3. The hyphen minus character is allowed only in these places:
   1. Titles and headings as a separator, for example a markdown heading that names a doc plus the project name.
   2. Code syntax and tooling where the character is required for the build to work. Examples are the function arrow, the match arrow, subtraction and negation, decrement style flags, command flags, identifiers that contain hyphens, version numbers, ranges, URLs, file names, TOML keys, and structured markup such as YAML delimiters where required by the format.
   3. Fenced code blocks and inline code spans when quoting exact syntax, commands, or paths.
4. This rule never justifies behavior change. Punctuation edits must keep meaning, identifiers, string keys, URLs, and tests intact. If a UI string is part of an assertion, update the assertion in the same change or leave the string alone and report it as blocked.

## 2. Scope and precedence

1. These rules apply to new and edited text. Do not reformat unrelated files only to satisfy style.
2. Rust formatting, clippy with deny warnings, tests, and the release build take precedence over style. If style and build conflict, keep the build green and report the conflict.
3. Repository local docs and the task specification outrank general style preferences. Follow explicit product wording when it conflicts with this rule, and note the exception in the change report.

## 3. Enforcement

1. Before finishing a change, search for the em dash character across the repo excluding the build output directory and the version control directory.
2. Suggested check: search for the em dash in text files and review any hits. Keep the check read only. Do not delete build output or version control metadata.
3. Verify with formatting, static checks, and the relevant test scope. A style cleanup that breaks the build or tests is rejected.
4. The allowed title separator is the hyphen minus character surrounded by spaces in a heading. Body text must not copy that pattern for clauses.

## 4. Review checklist

1. No em dash character added or left in touched files.
2. No hyphen used as clause punctuation in touched prose, comments, UI strings, or docs body.
3. Hyphens that remain are either in titles, in code syntax, in code spans, or in required markup.
4. Build, formatting, and tests still pass. Unrelated files untouched.
