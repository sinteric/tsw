use oxc_span::Span;

use super::generators::LIKE;
use super::{C, fail};

const RULE: &str = "known-name";

pub(crate) fn unknown_name<T>(name: &str, at: Span) -> C<T> {
    fail(at, RULE, told(format!("unknown `{name}`"), name))
}

pub(crate) fn unknown_function<T>(name: &str, at: Span) -> C<T> {
    fail(at, RULE, told(format!("unknown function `{name}`"), name))
}

pub(crate) fn no_class<T>(written: &str, name: &str, at: Span) -> C<T> {
    fail(
        at,
        "no-new-resource",
        told(format!("`{written}` is not a class"), name),
    )
}

pub(crate) fn unknown_type<T>(name: &str, at: Span) -> C<T> {
    let mut say = format!("unknown type `{name}`");
    if let Some(how) = type_instead(name).or_else(|| instead(name)) {
        say += ": ";
        say += how;
    }
    fail(at, RULE, say)
}

fn told(mut say: String, name: &str) -> String {
    if let Some(how) = instead(name) {
        say += ": ";
        say += how;
    }
    say
}

fn instead(name: &str) -> Option<&'static str> {
    Some(match name {
        "setTimeout"
        | "setInterval"
        | "setImmediate"
        | "clearTimeout"
        | "clearInterval"
        | "clearImmediate"
        | "queueMicrotask"
        | "requestAnimationFrame"
        | "cancelAnimationFrame"
        | "requestIdleCallback" => {
            "a program runs only when its host calls it, so the host has the clock: ask it for a function to wait for, `await pause(100)`, or for one that runs a function later"
        }
        "fetch" | "XMLHttpRequest" | "WebSocket" | "EventSource" | "Request" | "Response"
        | "Headers" | "FormData" => {
            "a program reaches the network only through its host: ask it for a function that gives what you need, `declare function load(id: string): Promise<Row>`"
        }
        "AbortController" | "AbortSignal" => {
            "the host stops a call that waits, by not going on with it: nothing in the program does that"
        }
        "crypto" => {
            "a program gives the same result for the same input, so it makes no random numbers or ids: ask a host function for one"
        }
        "performance" => {
            "the time now is `Temporal.Now.instant()`, and `.epochMilliseconds` its number"
        }
        "Intl" => {
            "it writes by the language settings of the machine it runs on, so two machines can disagree: use `toFixed` for the digits of a number, `toString()` for a date, and put the rest in where you want it"
        }
        "structuredClone" => {
            "a spread makes the copy, `{ ...row }` or `[...rows]`, and one inside it a copy of a part, `{ ...row, tags: [...row.tags] }`"
        }
        "Symbol" => {
            "there are no symbols: write a `string`, or the names it may be, `\"a\" | \"b\"`"
        }
        "BigInt" => {
            "a whole number, `i64`, is exact up to 64 bits: write it as it is, `3`, or `toI64(x)` for a `number`"
        }
        "WeakMap" | "WeakSet" | "WeakRef" | "FinalizationRegistry" => {
            "what nothing holds after a call is gone by itself: use a `Map` or a `Set`, which take objects as keys too"
        }
        "Proxy" | "Reflect" => {
            "an object holds the fields of its type and nothing stands before them: write a function, or a class with `get` and `set`"
        }
        "URL" | "URLSearchParams" => {
            "write an address as a text, with `encodeURIComponent(value)` around each value put into it, and read one with a regular expression"
        }
        "encodeURI" | "escape" => {
            "`encodeURIComponent(value)` writes one value for an address: use it for each value put into one"
        }
        "decodeURI" | "unescape" => {
            "`decodeURIComponent(text)` reads one value of an address: use it for each value taken out of one"
        }
        "eval" | "Function" => {
            "a program is checked before it runs, so no text becomes code: write a function"
        }
        "require" | "module" | "exports" => {
            "write `import { a } from \"./file.ts\"` for a file of the program, and `export` before what other files use"
        }
        "arguments" => "take the rest of the arguments as a list, `(...xs: string[])`",
        "String" | "Number" | "Boolean" => "write the value itself, or its type in small letters",
        "globalThis" | "window" | "self" | "document" | "navigator" | "location" | "history"
        | "localStorage" | "sessionStorage" | "indexedDB" | "alert" | "confirm" | "prompt"
        | "process" | "Deno" | "Bun" | "__dirname" | "__filename" => {
            "a program sees only what its host gives it: ask the host for a function that does this, `declare function ...`"
        }
        _ => return None,
    })
}

fn type_instead(name: &str) -> Option<&'static str> {
    Some(match name {
        _ if LIKE.contains(&name) => {
            "take a list, `readonly T[]`, which `[...x]` makes of anything a loop goes over, or a `Generator<T>`"
        }
        "Array" => "a list says what it holds, `Array<string>` or `string[]`",
        "ArrayLike" => "take a list, `readonly T[]`",
        "PromiseLike" => "write `Promise<T>`",
        "Function" => "write what it takes and gives, `(x: string) => void`",
        "Object" => "write its fields, `{ name: string }`, or `unknown` for a value of any kind",
        "ReturnType" | "Parameters" | "Awaited" | "InstanceType" | "ConstructorParameters" => {
            "give that type a name where the function or class is written, `type Row = { ... }`, and use the name in both places"
        }
        "Uppercase" | "Lowercase" | "Capitalize" | "Uncapitalize" => {
            "a type is not put together from text: write `string`, or the texts it may be, `\"a\" | \"b\"`"
        }
        _ => return None,
    })
}
