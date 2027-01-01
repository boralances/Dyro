# Standard library reference

See the [media reference](media.md) for the browser-only `std::three` and `std::audio` modules.

Signatures below use AI mode names. Replace T, K, V and E with concrete types. Methods are called on a receiver. Use `use std::fs;` in AI View or `import std::fs` in Human View to enable the corresponding namespace.

## Global operations

| Call | Purpose |
| --- | --- |
| print(ref x) | Write a value followed by a newline, !io |
| len(ref xs) | Get length as int |
| push(mutref xs, own x) | Append an element to a mutable list |
| assert(own condition) | Fail if the boolean is false |
| assert_eq(ref a, ref b) | Fail if the values differ |

## Strings

| Method | Return |
| --- | --- |
| len() | int |
| trim(), to_lower(), to_upper() | str |
| split(ref separator) | list<str> |
| contains(ref part), starts_with(ref prefix), ends_with(ref suffix) | bool |
| replace(ref from, ref to) | str |
| parse_int() | Result<int, str> |

Use a match to handle invalid numeric input. See the [ledger](../stress-v08/ledger.dya) for validation before recording a charge.

## Lists and maps

| Receiver | Method | Result |
| --- | --- | --- |
| list<T> | len(), contains(ref x) | int, bool respectively |
| mutable list<T> | push(own x), pop() | void, Option<T> respectively |
| list<str> | join(ref separator) | str |
| list<T> | map(own transform) | list<U> |
| list<T> | filter(own predicate) | list<T> |
| list<T> | any(own predicate), all(own predicate) | bool |
| Map<K, V> | len(), contains_key(ref k) | int, bool respectively |
| Map<K, V> | get(ref k), remove(ref k) | Option<V> |
| Map<K, V> | insert(own k, own v) | Stores or replaces an entry |
| Map<K, V> | keys() | list<K> with unspecified order |

Use mutable receivers for insert and remove. Empty AI literals need a type, e.g. `mut counts: Map<str, int> = Map<str, int>{};`. Do not depend on key order for tie-breaking. For empty lists, all is true and any is false.

## std::fs · !io

All path and contents parameters are borrowed strings. Handle errors through Result.

| Function | Return |
| --- | --- |
| read_to_string(ref path) | Result<str, str> |
| write(ref path, ref contents), append(ref path, ref contents) | Result<void, str> |
| exists(ref path), is_dir(ref path) | bool |
| remove_file(ref path), create_dir_all(ref path) | Result<void, str> |
| read_dir(ref path) | Result<list<str>, str> |

## Other modules

| Module | Calls | Result and effect |
| --- | --- | --- |
| std::env | args() | list<str>, !io |
| std::env | var(ref key) | Option<str>, !io |
| std::env | current_dir() | Result<str, str>, !io |
| std::env | set_var(ref key, ref value) | void, !io |
| std::time | now_ms(), sleep_ms(own ms) | int, void respectively, !io |
| std::math | sqrt, abs, sin, cos, floor, ceil | One own float to float, !pure |
| std::math | pow, min, max | Two own floats to float, !pure |
| std::web | log(ref message) | void, !dom |

See [target APIs](targets.md) for game functions, event signatures and web builds.
