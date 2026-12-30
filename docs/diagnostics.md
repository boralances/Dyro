# Diagnostics

Run `dyro check source.dya --json` for structured diagnostics. Look at severity, code, location, message and optional hint. Start with the earliest parse error, then recheck. Recovery may produce unrelated follow-up messages.

| Code | Meaning | First action |
| --- | --- | --- |
| E0001 | Token, string or indentation error | Check escapes, quotes and indentation |
| E0002 | Invalid syntax | Check delimiters, block bodies and enum qualification |
| E0101 | Incompatible or missing type information | Compare expected and actual types. Annotate empty or ambiguous values |
| E0102 | Unknown name or method | Check spelling and imports |
| E0103 | Immutable mutation | Use mut or a mutref parameter when mutation is intended |
| E0104 | Value used after a move | Borrow at the consuming call if ownership can stay with the caller |
| E0105 | Passing mode mismatch | Match the declared mode at the call |
| E0106 | Effect violation | Move effects into an appropriate caller or declare the required effect |
| E0107 | Required AI annotation missing | Supply explicit types, effects, ownership and generic arguments |
| E0108 | Missing return path | Check every branch of non-void functions |
| E0109 | Incomplete match | Add missing variants or an intentional wildcard |
| E0110 | Import cycle | Extract common code into a third module |
| E0111 | Missing module | Check sibling filenames and standard imports |

## Worked diagnosis

A pure function containing `print(ref x);` performs I/O. Return x to an I/O caller or declare the function !io and review callers. Changing only the argument mode cannot remove an effect violation.

If checking passes and rustc fails, capture both the original source and `dyro build source.dya --emit-rs -o generated.rs`. A Rust error location refers to the generated file. Use the [bug report recipe](../wiki/Reporting-bugs.md) to isolate it.
