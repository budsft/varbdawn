//! Syntax highlighting of fenced code. One small scanner per family of
//! languages, not a grammar for each: it runs over every code block whenever
//! the note changes, and it has to cope with code that is being typed.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::OnceLock;

/// What a piece of code is (colours: `syntax` in qml/Theme.qml).
pub mod token {
    pub const COMMENT: u32 = 1;
    pub const KEYWORD: u32 = 2;
    pub const STRING: u32 = 3;
    /// Numbers and constants.
    pub const VALUE: u32 = 4;
    pub const FUNCTION: u32 = 5;
    pub const TYPE: u32 = 6;
    /// Variables with a sigil, keys, attributes.
    pub const PROPERTY: u32 = 7;
    pub const TAG: u32 = 8;
    pub const OPERATOR: u32 = 9;
    pub const PUNCTUATION: u32 = 10;
}
use token::*;

pub type Token = (Range<usize>, u32);

/// A language that looks more or less like C or Python.
#[derive(Default)]
struct Spec {
    names: &'static str,
    keywords: &'static str,
    constants: &'static str,
    types: &'static str,
    line: &'static [&'static str],
    block: &'static [(&'static str, &'static str)],
    /// Quotes of strings that end with the line.
    quotes: &'static str,
    /// Strings over several lines, and ones without `\` escapes.
    long: &'static [(&'static str, &'static str)],
    raw: &'static [(&'static str, &'static str)],
    /// `r"…"`, `f'…'`
    prefixes: &'static str,
    flags: u32,
}

// Flags of a `Spec`.
/// `'x'` is a character; a lone `'` is not a string.
const CHARS: u32 = 1 << 0;
/// Names that start with a capital are types.
const CAPITAL_TYPES: u32 = 1 << 1;
/// `@name` is a decorator or annotation.
const AT: u32 = 1 << 2;
/// `#include`, `#if`
const PREPROCESSOR: u32 = 1 << 3;
/// `$name`
const DOLLAR: u32 = 1 << 4;
const NO_CASE: u32 = 1 << 5;
/// Block comments nest.
const NESTED: u32 = 1 << 6;
/// Lifetimes, `#[attributes]`, `macro!` and `r#"…"#`.
const RUST: u32 = 1 << 7;
/// `/regular expressions/` and `${…}` in backquotes.
const JS: u32 = 1 << 8;
/// `-` is part of names.
const DASHES: u32 = 1 << 9;
/// `:name` is a constant.
const SYMBOLS: u32 = 1 << 10;
/// A comment sign only counts at the start of a word.
const SPACED_COMMENT: u32 = 1 << 11;
/// The word behind `(` is a function.
const LISP: u32 = 1 << 12;

const C_BLOCK: &[(&str, &str)] = &[("/*", "*/")];
const NONE: Spec =
    Spec { names: "", keywords: "", constants: "", types: "", line: &[], block: &[], quotes: "\"", long: &[], raw: &[], prefixes: "", flags: 0 };

static SPECS: &[Spec] = &[
    Spec {
        names: "rust rs",
        keywords: "as async await break const continue crate dyn else enum extern fn for if impl in let loop match mod move mut pub ref return static struct super trait type union unsafe use where while yield macro_rules",
        constants: "true false self Self None Some Ok Err",
        types: "bool char str u8 u16 u32 u64 u128 usize i8 i16 i32 i64 i128 isize f32 f64",
        line: &["//"],
        block: C_BLOCK,
        quotes: "",
        long: &[("\"", "\"")],
        prefixes: "b c",
        flags: CHARS | CAPITAL_TYPES | NESTED | RUST,
        ..NONE
    },
    Spec {
        names: "c h objc objective-c arduino ino glsl hlsl opencl",
        keywords: "auto break case const continue default do else enum extern for goto if inline register restrict return sizeof static struct switch typedef union volatile while _Atomic _Static_assert uniform varying in out inout layout",
        constants: "NULL true false nullptr",
        types: "void char short int long float double signed unsigned bool _Bool size_t ssize_t ptrdiff_t int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t FILE vec2 vec3 vec4 mat3 mat4 sampler2D",
        line: &["//"],
        block: C_BLOCK,
        prefixes: "L u U u8",
        flags: CHARS | PREPROCESSOR,
        ..NONE
    },
    Spec {
        names: "cpp c++ cc cxx hpp hxx h++",
        keywords: "alignas alignof and asm auto break case catch class co_await co_return co_yield concept const consteval constexpr constinit const_cast continue decltype default delete do dynamic_cast else enum explicit export extern final for friend goto if inline mutable namespace new noexcept not operator or override private protected public register reinterpret_cast requires return sizeof static static_assert static_cast struct switch template this thread_local throw try typedef typeid typename union using virtual volatile while import module",
        constants: "NULL nullptr true false",
        types: "void char char8_t char16_t char32_t wchar_t short int long float double signed unsigned bool size_t string vector map int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t",
        line: &["//"],
        block: C_BLOCK,
        raw: &[("R\"(", ")\"")],
        prefixes: "L u U u8",
        flags: CHARS | PREPROCESSOR | CAPITAL_TYPES,
        ..NONE
    },
    Spec {
        names: "javascript js jsx mjs cjs typescript ts tsx mts cts qml node",
        keywords: "abstract as asserts async await break case catch class const continue debugger declare default delete do else enum export extends finally for from function get if implements import in infer instanceof interface is keyof let namespace new of package private protected public readonly required return satisfies set signal static super switch this throw try type typeof var void while with yield",
        constants: "true false null undefined NaN Infinity",
        types: "any boolean never number object string symbol unknown bigint int real bool url color",
        line: &["//"],
        block: C_BLOCK,
        quotes: "\"'",
        flags: CAPITAL_TYPES | AT | JS,
        ..NONE
    },
    Spec {
        names: "python py python3 py3 gdscript starlark bazel sage",
        keywords: "and as assert async await break case class continue def del elif else except finally for from global if import in is lambda match nonlocal not or pass raise return try while with yield func extends var",
        constants: "True False None self cls NotImplemented Ellipsis",
        types: "bool bytes bytearray complex dict float frozenset int list object set str tuple type",
        line: &["#"],
        quotes: "\"'",
        long: &[("\"\"\"", "\"\"\""), ("'''", "'''")],
        prefixes: "r R b B f F u U t rb br Rb bR RB fr rf Fr fR F rF",
        flags: CAPITAL_TYPES | AT,
        ..NONE
    },
    Spec {
        names: "java groovy gradle",
        keywords: "abstract assert break case catch class const continue default def do else enum extends final finally for goto if implements import in instanceof interface native new non-sealed package permits private protected public record return sealed static strictfp super switch synchronized this throw throws transient try var volatile while yield",
        constants: "true false null",
        types: "boolean byte char double float int long short void",
        line: &["//"],
        block: C_BLOCK,
        quotes: "\"'",
        long: &[("\"\"\"", "\"\"\"")],
        flags: CAPITAL_TYPES | AT,
        ..NONE
    },
    Spec {
        names: "kotlin kt kts",
        keywords: "abstract actual annotation as break by catch class companion const constructor continue crossinline data do else enum expect external final finally for fun get if import in infix init inline inner interface internal is lateinit noinline object open operator out override package private protected public reified return sealed set super suspend tailrec this throw try typealias val var vararg when where while",
        constants: "true false null it",
        line: &["//"],
        block: C_BLOCK,
        long: &[("\"\"\"", "\"\"\"")],
        flags: CHARS | CAPITAL_TYPES | AT | NESTED,
        ..NONE
    },
    Spec {
        names: "csharp cs c# dotnet",
        keywords: "abstract as async await base break case catch checked class const continue default delegate do else enum event explicit extern finally fixed for foreach get goto if implicit in init interface internal is lock namespace new operator out override params partial private protected public readonly record ref required return sealed set sizeof stackalloc static struct switch this throw try typeof unchecked unsafe using var virtual volatile when where while with yield",
        constants: "true false null value",
        types: "bool byte char decimal double dynamic float int long nint nuint object sbyte short string uint ulong ushort void",
        line: &["//"],
        block: C_BLOCK,
        long: &[("\"\"\"", "\"\"\"")],
        raw: &[("@\"", "\""), ("$@\"", "\"")],
        flags: CHARS | CAPITAL_TYPES | PREPROCESSOR,
        ..NONE
    },
    Spec {
        names: "go golang",
        keywords: "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var",
        constants: "true false nil iota",
        types: "any bool byte comparable complex64 complex128 error float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr",
        line: &["//"],
        block: C_BLOCK,
        raw: &[("`", "`")],
        flags: CHARS,
        ..NONE
    },
    Spec {
        names: "swift",
        keywords: "actor any as associatedtype async await break case catch class continue convenience default defer deinit didSet do dynamic else enum extension fallthrough fileprivate final for func get guard if import in indirect infix init inout internal is isolated lazy let mutating nonisolated open operator optional override postfix precedencegroup prefix private protocol public repeat required rethrows return set some static struct subscript super switch throw throws try typealias unowned var weak where while willSet",
        constants: "true false nil self Self",
        line: &["//"],
        block: C_BLOCK,
        long: &[("\"\"\"", "\"\"\"")],
        flags: CAPITAL_TYPES | AT | NESTED | PREPROCESSOR,
        ..NONE
    },
    Spec {
        names: "dart",
        keywords: "abstract as assert async await base break case catch class const continue covariant default deferred do else enum export extends extension external factory final finally for get hide if implements import in interface is late library mixin new on operator part required rethrow return sealed set show static super switch sync this throw try typedef var when while with yield",
        constants: "true false null",
        types: "bool double dynamic int num void",
        line: &["//"],
        block: C_BLOCK,
        quotes: "\"'",
        long: &[("\"\"\"", "\"\"\""), ("'''", "'''")],
        prefixes: "r",
        flags: CAPITAL_TYPES | AT,
        ..NONE
    },
    Spec {
        names: "scala sbt sc",
        keywords: "abstract case catch class def derives do else end enum export extends extension final finally for forSome given if implicit import inline lazy match new object opaque open override package private protected return sealed super then this throw trait transparent try type using val var while with yield",
        constants: "true false null None Some Nil",
        line: &["//"],
        block: C_BLOCK,
        long: &[("\"\"\"", "\"\"\"")],
        prefixes: "s f raw",
        flags: CHARS | CAPITAL_TYPES | AT | NESTED,
        ..NONE
    },
    Spec {
        names: "php",
        keywords: "abstract and as break case catch class clone const continue declare default do echo else elseif empty enddeclare endfor endforeach endif endswitch endwhile enum extends final finally fn for foreach function global goto if implements include include_once instanceof insteadof interface isset list match namespace new or print private protected public readonly require require_once return static switch throw trait try unset use var while xor yield php",
        constants: "true false null TRUE FALSE NULL self parent",
        types: "array bool callable float int iterable mixed never object string void",
        line: &["//", "#"],
        block: C_BLOCK,
        quotes: "",
        long: &[("\"", "\""), ("'", "'")],
        flags: CAPITAL_TYPES | DOLLAR,
        ..NONE
    },
    Spec {
        names: "ruby rb crystal cr",
        keywords: "alias and begin break case class def defined? do else elsif end ensure for if in include extend module next not or private protected public raise redo require require_relative rescue retry return super then undef unless until when while yield attr_accessor attr_reader attr_writer",
        constants: "true false nil self __FILE__ __LINE__",
        line: &["#"],
        block: &[("\n=begin", "\n=end")],
        quotes: "`",
        long: &[("\"", "\""), ("'", "'")],
        flags: CAPITAL_TYPES | AT | DOLLAR | SYMBOLS | SPACED_COMMENT,
        ..NONE
    },
    Spec {
        names: "elixir ex exs",
        keywords: "after alias and case catch cond def defdelegate defexception defguard defimpl defmacro defmacrop defmodule defp defprotocol defstruct do else end fn for if import in not or quote raise receive require rescue try unless unquote use when with",
        constants: "true false nil",
        line: &["#"],
        long: &[("\"\"\"", "\"\"\""), ("\"", "\"")],
        quotes: "'",
        flags: CAPITAL_TYPES | AT | SYMBOLS,
        ..NONE
    },
    Spec {
        names: "lua luau",
        keywords: "and break do else elseif end for function goto if in local not or repeat return then until while continue",
        constants: "true false nil self",
        line: &["--"],
        block: &[("--[[", "]]"), ("--[=[", "]=]")],
        quotes: "\"'",
        raw: &[("[[", "]]"), ("[=[", "]=]")],
        ..NONE
    },
    Spec {
        names: "sql mysql postgres postgresql pgsql plsql tsql sqlite",
        keywords: "add all alter analyze and as asc begin between by cascade case check collate column commit conflict constraint create cross database default delete desc distinct do drop else end escape except exists explain foreign from full function grant group having if ilike in index inner insert intersect into is join key language left like limit natural not offset on or order outer over partition pragma primary procedure recursive references replace returning revoke right rollback row rows select set table temporary then to transaction trigger truncate union unique update using vacuum values view when where window with",
        constants: "null true false current_date current_time current_timestamp",
        types: "bigint bigserial blob boolean bytea char character date datetime decimal double float int integer interval json jsonb money nchar numeric nvarchar real serial smallint text time timestamp timestamptz tinyint uuid varchar varying",
        line: &["--", "#"],
        block: C_BLOCK,
        quotes: "`",
        long: &[("'", "'"), ("\"", "\"")],
        flags: NO_CASE,
        ..NONE
    },
    Spec {
        names: "haskell hs purescript elm",
        keywords: "as case class data default deriving do else family forall foreign hiding if import in infix infixl infixr instance let mdo module newtype of pattern proc qualified rec then type where port exposing",
        constants: "True False Nothing Just Left Right otherwise",
        line: &["--"],
        block: &[("{-", "-}")],
        flags: CHARS | CAPITAL_TYPES | NESTED,
        ..NONE
    },
    Spec {
        names: "ocaml ml mli fsharp fs f# fsx sml",
        keywords: "and as assert begin class constraint do done downto else end exception external for fun function functor if in include inherit initializer lazy let match member method module mutable namespace new object of open or override private rec sig static struct then to try type use val virtual when while with yield async",
        constants: "true false None Some Ok Error null",
        types: "bool char exn float int list option string unit array",
        line: &["//"],
        block: &[("(*", "*)")],
        long: &[("\"\"\"", "\"\"\""), ("\"", "\"")],
        quotes: "",
        flags: CHARS | CAPITAL_TYPES | NESTED,
        ..NONE
    },
    Spec {
        names: "zig",
        keywords: "addrspace align allowzero and anyframe anytype asm async await break callconv catch comptime const continue defer else enum errdefer error export extern fn for if inline linksection noalias noinline nosuspend opaque or orelse packed pub resume return struct suspend switch test threadlocal try union unreachable usingnamespace var volatile while",
        constants: "true false null undefined",
        types: "bool void noreturn type anyerror u8 u16 u32 u64 u128 usize i8 i16 i32 i64 i128 isize f16 f32 f64 f128 c_int",
        line: &["//"],
        flags: CHARS | CAPITAL_TYPES | AT,
        ..NONE
    },
    Spec {
        names: "r rlang splus",
        keywords: "break else for function if in next repeat return while library require",
        constants: "TRUE FALSE NULL NA NaN Inf T F",
        line: &["#"],
        quotes: "`",
        long: &[("\"", "\""), ("'", "'")],
        ..NONE
    },
    Spec {
        names: "julia jl",
        keywords: "abstract baremodule begin break catch const continue do else elseif end export finally for function global if import in isa let local macro module mutable primitive quote return struct try type using where while",
        constants: "true false nothing missing NaN Inf",
        line: &["#"],
        block: &[("#=", "=#")],
        long: &[("\"\"\"", "\"\"\""), ("\"", "\"")],
        quotes: "`",
        prefixes: "r raw b v",
        flags: CHARS | CAPITAL_TYPES | AT | NESTED | SYMBOLS,
        ..NONE
    },
    Spec {
        names: "perl pl pm raku",
        keywords: "and bless cmp continue die do each else elsif eq for foreach ge given gt if import keys last le local lt my ne next no not or our package print printf push redo require return say shift splice sub undef unless unshift until use values wantarray when while xor",
        line: &["#"],
        block: &[("\n=pod", "\n=cut"), ("\n=head1", "\n=cut")],
        quotes: "`",
        long: &[("\"", "\""), ("'", "'")],
        flags: DOLLAR | SPACED_COMMENT,
        ..NONE
    },
    Spec {
        names: "powershell ps1 pwsh ps",
        keywords: "begin break catch class continue data do dynamicparam else elseif end enum exit filter finally for foreach from function if in param process return switch throw trap try until using while",
        constants: "$true $false $null",
        line: &["#"],
        block: &[("<#", "#>")],
        quotes: "",
        raw: &[("@\"", "\"@"), ("@'", "'@"), ("\"", "\""), ("'", "'")],
        flags: DOLLAR | NO_CASE | DASHES,
        ..NONE
    },
    Spec {
        names: "nix",
        keywords: "assert else if in inherit let or rec then with import",
        constants: "true false null builtins",
        line: &["#"],
        block: C_BLOCK,
        long: &[("\"", "\"")],
        raw: &[("''", "''")],
        quotes: "",
        flags: DASHES,
        ..NONE
    },
    Spec {
        names: "lisp commonlisp elisp emacs-lisp scheme scm racket rkt clojure clj cljs edn",
        keywords: "and begin case cond def defmacro defmethod defn defn- defstruct defun define define-syntax defvar defcustom defconst do dolist dotimes else fn for if lambda let let* letrec loop ns or progn quote recur require setq set! unless use-package when while",
        constants: "nil t true false #t #f",
        line: &[";"],
        block: &[("#|", "|#")],
        quotes: "",
        long: &[("\"", "\"")],
        flags: DASHES | SYMBOLS | LISP,
        ..NONE
    },
    Spec {
        names: "erlang erl",
        keywords: "after and andalso band begin bnot bor bsl bsr bxor case catch cond div end fun if let maybe not of or orelse receive rem try when xor",
        constants: "true false undefined ok error",
        line: &["%"],
        long: &[("\"", "\"")],
        quotes: "'",
        flags: CAPITAL_TYPES,
        ..NONE
    },
    Spec {
        names: "matlab octave",
        keywords: "break case catch classdef continue else elseif end enumeration events for function global if methods otherwise parfor persistent properties return spmd switch try while endif endfor endfunction endwhile",
        constants: "true false pi Inf NaN eps",
        line: &["%", "#"],
        block: &[("%{", "%}")],
        ..NONE
    },
    Spec {
        names: "pascal delphi objectpascal ada vhdl",
        keywords: "and array as begin case class const constructor destructor div do downto else elsif end entity architecture except exit finally for function generic if implementation in inherited interface is loop mod nil not object of or out override package port private procedure process program property protected public raise record repeat return set shl shr signal string then to try type unit until uses var virtual when while with xor",
        constants: "true false null",
        types: "boolean byte char double integer longint natural real single std_logic std_logic_vector string word",
        line: &["//", "--"],
        block: &[("{", "}"), ("(*", "*)")],
        quotes: "'\"",
        flags: NO_CASE,
        ..NONE
    },
    Spec {
        names: "verilog systemverilog sv v",
        keywords: "always always_comb always_ff always_latch and assign begin case casex casez class default defparam else end endcase endclass endfunction endgenerate endinterface endmodule endpackage endtask enum for forever function generate genvar if import initial inout input interface localparam modport module negedge or output package parameter posedge repeat return struct task typedef while",
        types: "bit byte int integer logic real reg signed time tri unsigned wire",
        line: &["//"],
        block: C_BLOCK,
        flags: DOLLAR,
        ..NONE
    },
    Spec {
        names: "asm nasm gas assembly x86asm armasm",
        keywords: "mov lea add sub mul imul div idiv inc dec and or xor not neg shl shr sal sar cmp test jmp je jne jz jnz jg jge jl jle ja jae jb jbe call ret push pop syscall int nop leave enter ldr str b bl bx beq bne adr svc section global extern db dw dd dq resb resq equ bits default rel",
        types: "rax rbx rcx rdx rsi rdi rbp rsp r8 r9 r10 r11 r12 r13 r14 r15 eax ebx ecx edx esi edi ebp esp ax bx cx dx al bl cl dl xmm0 xmm1 xmm2 xmm3 x0 x1 x2 x3 x8 w0 w1 w2 lr sp pc byte word dword qword ptr",
        line: &[";", "#", "//"],
        block: C_BLOCK,
        quotes: "\"'",
        flags: NO_CASE | SPACED_COMMENT,
        ..NONE
    },
    Spec {
        names: "protobuf proto thrift graphql gql solidity sol wgsl",
        keywords: "address break const constructor continue contract directive else emit enum event extend external for fn fragment function if implements import input interface internal is let library mapping memory message modifier mutation oneof option optional override package payable private public pure query repeated require required reserved return returns rpc scalar schema service storage stream struct subscription syntax type union using var view virtual while",
        constants: "true false null this",
        types: "bool bytes double fixed32 fixed64 float int32 int64 sint32 sint64 string uint32 uint64 uint256 uint int f32 i32 u32 vec2 vec3 vec4 mat4x4",
        line: &["//", "#"],
        block: C_BLOCK,
        quotes: "\"'",
        flags: CAPITAL_TYPES | AT | DOLLAR,
        ..NONE
    },
    Spec {
        names: "hcl terraform tf",
        keywords: "data dynamic for for_each if in locals module output provider resource terraform variable",
        constants: "true false null",
        line: &["#", "//"],
        block: C_BLOCK,
        ..NONE
    },
    Spec {
        names: "dockerfile docker containerfile",
        keywords: "add arg as cmd copy entrypoint env expose from healthcheck label maintainer onbuild run shell stopsignal user volume workdir",
        line: &["#"],
        quotes: "\"'",
        flags: NO_CASE | DOLLAR | DASHES | SPACED_COMMENT,
        ..NONE
    },
    Spec {
        names: "cmake",
        keywords: "if elseif else endif foreach endforeach while endwhile function endfunction macro endmacro return break continue include find_package and or not",
        constants: "on off true false required public private interface",
        line: &["#"],
        quotes: "",
        long: &[("\"", "\"")],
        flags: NO_CASE | DOLLAR,
        ..NONE
    },
    Spec {
        names: "vim viml vimscript",
        keywords: "augroup autocmd call catch command echo else elseif endfor endfunction endif endtry endwhile execute finally for function if in inoremap let map nmap nnoremap noremap return set syntax try vmap vnoremap while",
        quotes: "'",
        ..NONE
    },
    Spec {
        names: "basic vb vbnet vba visual-basic",
        keywords: "and as byref byval call case class const declare dim do each else elseif end enum exit for friend function get goto if imports in inherits is let loop me mod module namespace new next not on option or overrides private property protected public redim resume return select set shared static step sub then to try using until wend while with xor",
        constants: "true false nothing",
        types: "boolean byte char date decimal double integer long object short single string variant",
        line: &["'"],
        flags: NO_CASE,
        ..NONE
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    /// An entry of `SPECS`.
    Generic(usize),
    Markup,
    /// With `//` comments (SCSS, Less) or not.
    Css(bool),
    Json,
    Yaml,
    Ini,
    Shell,
    /// Commands behind a prompt, and what they print.
    Session,
    Diff,
    Tex,
    Make,
}

/// The language of a fence, from what is written behind it: `rust,ignore`,
/// `js {1,3}`, `{python}`.
pub fn language(info: &str) -> Option<Lang> {
    static NAMES: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    let name = info.trim_start_matches(['{', '.', ' ', '\t']);
    let name = name[..name.find(|c: char| c.is_whitespace() || matches!(c, ',' | '{' | '}' | ':' | '(' | '=')).unwrap_or(name.len())].to_ascii_lowercase();
    Some(match name.as_str() {
        "" => return None,
        "html" | "xml" | "svg" | "xhtml" | "htm" | "vue" | "svelte" | "astro" | "rss" | "plist" | "xsl" | "xslt" | "mathml" | "xaml" | "handlebars" | "hbs" => Lang::Markup,
        "css" => Lang::Css(false),
        "scss" | "less" | "sass" | "stylus" => Lang::Css(true),
        "json" | "jsonc" | "json5" | "jsonl" | "geojson" | "webmanifest" => Lang::Json,
        "yaml" | "yml" => Lang::Yaml,
        "toml" | "ini" | "conf" | "cfg" | "desktop" | "properties" | "dotenv" | "env" | "systemd" | "editorconfig" | "gitconfig" => Lang::Ini,
        "bash" | "sh" | "shell" | "zsh" | "fish" | "ksh" | "pkgbuild" => Lang::Shell,
        "console" | "shell-session" | "shellsession" | "sh-session" | "terminal" => Lang::Session,
        "diff" | "patch" => Lang::Diff,
        "latex" | "tex" | "bibtex" => Lang::Tex,
        "make" | "makefile" | "mk" | "just" | "justfile" => Lang::Make,
        n => Lang::Generic(*NAMES.get_or_init(|| SPECS.iter().enumerate().flat_map(|(i, s)| s.names.split(' ').map(move |n| (n, i))).collect()).get(n)?),
    })
}

/// The words of a language that mean something.
fn words(lang: usize) -> &'static HashMap<&'static str, u32> {
    static WORDS: [OnceLock<HashMap<&'static str, u32>>; 64] = [const { OnceLock::new() }; 64];
    WORDS[lang].get_or_init(|| {
        let s = &SPECS[lang];
        let list = |l: &'static str, t: u32| l.split(' ').filter(|w| !w.is_empty()).map(move |w| (w, t));
        list(s.types, TYPE).chain(list(s.constants, VALUE)).chain(list(s.keywords, KEYWORD)).collect()
    })
}

/// The coloured parts of `src`, in order and without overlaps.
pub fn tokens(lang: Lang, src: &str) -> Vec<Token> {
    let mut l = Lexer { src, s: src.as_bytes(), i: 0, end: src.len(), out: Vec::new(), depth: 0 };
    l.run(lang);
    l.out
}

fn ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}
fn ident(c: u8) -> bool {
    ident_start(c) || c.is_ascii_digit()
}

struct Lexer<'a> {
    src: &'a str,
    s: &'a [u8],
    i: usize,
    end: usize,
    out: Vec<Token>,
    depth: u8,
}

impl Lexer<'_> {
    fn run(&mut self, lang: Lang) {
        match lang {
            Lang::Generic(n) => self.generic(n),
            Lang::Markup => self.markup(),
            Lang::Css(line) => self.css(line),
            Lang::Json => self.json(),
            Lang::Yaml => self.yaml(),
            Lang::Ini => self.ini(),
            Lang::Shell => self.shell(),
            Lang::Session => self.session(),
            Lang::Diff => self.diff(),
            Lang::Tex => self.tex(),
            Lang::Make => self.make(),
        }
    }

    /// Highlight `start..end` as another language.
    fn inner(&mut self, lang: Lang, start: usize, end: usize) {
        if self.depth >= 6 {
            self.i = end;
            return;
        }
        let outer = std::mem::replace(&mut self.end, end);
        self.depth += 1;
        self.i = start;
        self.run(lang);
        self.depth -= 1;
        self.end = outer;
        self.i = end;
    }

    fn at(&self, i: usize) -> u8 {
        if i < self.end { self.s[i] } else { 0 }
    }
    fn prev(&self) -> u8 {
        if self.i > 0 { self.s[self.i - 1] } else { b'\n' }
    }
    fn starts(&self, p: &str) -> bool {
        self.s[self.i..self.end].starts_with(p.as_bytes())
    }
    fn push(&mut self, start: usize, kind: u32) {
        if start >= self.i {
            return;
        }
        // Runs of signs become one token.
        if let Some((r, k)) = self.out.last_mut() {
            if *k == kind && r.end == start {
                r.end = self.i;
                return;
            }
        }
        self.out.push((start..self.i, kind));
    }
    fn find(&self, from: usize, what: &str) -> Option<usize> {
        let from = from.min(self.end);
        // Bytes, because `from` may be inside a character behind a `\`.
        let w = what.as_bytes();
        (from..self.end.saturating_sub(w.len() - 1)).find(|&i| self.s[i] == w[0] && self.s[i..self.end].starts_with(w))
    }
    fn line_end(&self, from: usize) -> usize {
        self.find(from, "\n").unwrap_or(self.end)
    }
    fn take_while(&mut self, f: impl Fn(u8) -> bool) -> usize {
        let start = self.i;
        while self.i < self.end && f(self.s[self.i]) {
            self.i += 1;
        }
        start
    }
    /// Skip a `\` and the character behind it.
    fn escape(&mut self) {
        let next = self.src[self.i + 1..self.end].chars().next();
        self.i += 1 + next.map_or(0, char::len_utf8);
    }
    fn rest_of_line(&mut self, kind: u32) {
        let start = self.i;
        self.i = self.line_end(start);
        self.push(start, kind);
    }
    /// Only spaces before `i` on its line.
    fn line_start(&self) -> bool {
        self.s[..self.i].iter().rev().find(|&&c| c != b' ' && c != b'\t').is_none_or(|&c| c == b'\n')
    }
    /// The next character that isn't a space.
    fn ahead(&self) -> u8 {
        self.s[self.i..self.end].iter().copied().find(|&c| c != b' ' && c != b'\t').unwrap_or(0)
    }

    /// A string from `start` on, `i` being behind its opening quote.
    fn string(&mut self, start: usize, close: &str, escapes: bool, lines: bool) {
        while self.i < self.end {
            let c = self.s[self.i];
            if c == b'\\' && escapes {
                self.escape();
            } else if self.starts(close) {
                self.i += close.len();
                break;
            } else if c == b'\n' && !lines {
                break;
            } else {
                self.i += 1;
            }
        }
        self.push(start, STRING);
    }

    fn number(&mut self) {
        let start = self.i;
        let hex = self.s[self.i] == b'0' && matches!(self.at(self.i + 1), b'x' | b'X');
        while self.i < self.end {
            let c = self.s[self.i];
            let exponent = matches!(c, b'+' | b'-') && !hex && matches!(self.s[self.i - 1.min(self.i)], b'e' | b'E') && self.i > start && self.at(self.i + 1).is_ascii_digit();
            let point = c == b'.' && self.at(self.i + 1).is_ascii_digit();
            if !(c.is_ascii_alphanumeric() || c == b'_' || point || exponent) {
                break;
            }
            self.i += 1;
        }
        self.push(start, VALUE);
    }

    fn sign(&mut self) {
        let start = self.i;
        let c = self.s[self.i];
        self.i += 1;
        match c {
            b'(' | b')' | b'[' | b']' | b'{' | b'}' | b';' | b',' | b'.' | b':' => self.push(start, PUNCTUATION),
            b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'<' | b'>' | b'!' | b'&' | b'|' | b'^' | b'~' | b'?' => self.push(start, OPERATOR),
            _ => {}
        }
    }

    fn generic(&mut self, lang: usize) {
        let spec = &SPECS[lang];
        let words = words(lang);
        let has = |f: u32| spec.flags & f != 0;
        // Whether a `/` would divide: behind a name, number or bracket.
        let mut operand = false;
        // Behind `fn`, `def` and the like comes a function's name.
        let mut defines = false;
        'next: while self.i < self.end {
            let (start, c) = (self.i, self.s[self.i]);
            for &(open, close) in spec.block {
                // Pod and the like start on a line of their own.
                let own_line = open.starts_with('\n');
                let sign = open.trim_start_matches('\n');
                if self.starts(sign) && (!own_line || self.prev() == b'\n') {
                    self.i += sign.len();
                    let mut open_count = 1;
                    while self.i < self.end && open_count > 0 {
                        if self.starts(close) {
                            open_count -= 1;
                            self.i += close.len();
                        } else if has(NESTED) && self.starts(sign) {
                            open_count += 1;
                            self.i += sign.len();
                        } else {
                            self.i += 1;
                        }
                    }
                    self.push(start, COMMENT);
                    continue 'next;
                }
            }
            if c.is_ascii_whitespace() {
                self.i += 1;
                continue;
            }
            if spec.line.iter().any(|l| self.starts(l)) && (!has(SPACED_COMMENT) || self.prev().is_ascii_whitespace()) {
                self.rest_of_line(COMMENT);
                continue;
            }
            if has(RUST) {
                if c == b'#' && (self.starts("#[") || self.starts("#![")) {
                    let end = self.line_end(start);
                    self.i = self.s[start..end].iter().rposition(|&c| c == b']').map_or(end, |p| start + p + 1);
                    self.push(start, PROPERTY);
                    continue;
                }
                if matches!(c, b'r' | b'b' | b'c') && !ident(self.prev()) {
                    let mut p = start + 1;
                    if self.at(p) == b'r' && c != b'r' {
                        p += 1;
                    }
                    let hashes = self.s[p.min(self.end)..self.end].iter().take_while(|&&c| c == b'#').count();
                    if self.s[p - 1] == b'r' && self.at(p + hashes) == b'"' {
                        self.i = p + hashes + 1;
                        self.string(start, &format!("\"{}", "#".repeat(hashes)), false, true);
                        operand = true;
                        continue;
                    }
                }
            }
            if c == b'#' && has(PREPROCESSOR) && self.line_start() {
                self.i += 1;
                self.take_while(|c| c == b' ');
                let name = self.take_while(ident);
                let include = matches!(&self.s[name..self.i], b"include" | b"import");
                self.push(start, KEYWORD);
                self.take_while(|c| c == b' ');
                if include && self.at(self.i) == b'<' {
                    let path = self.i;
                    self.i += 1;
                    self.string(path, ">", false, false);
                }
                continue;
            }
            for (list, escapes) in [(spec.raw, false), (spec.long, true)] {
                if let Some(&(open, close)) = list.iter().find(|(open, _)| self.starts(open)) {
                    self.i += open.len();
                    self.string(start, close, escapes, true);
                    operand = true;
                    continue 'next;
                }
            }
            if spec.quotes.as_bytes().contains(&c) {
                self.i += 1;
                self.string(start, if c == b'"' { "\"" } else if c == b'\'' { "'" } else { "`" }, true, false);
                operand = true;
                continue;
            }
            if has(JS) && c == b'`' {
                self.template(lang);
                operand = true;
                continue;
            }
            if has(CHARS) && c == b'\'' {
                let end = if self.at(start + 1) == b'\\' {
                    (start + 3..(start + 14).min(self.end)).find(|&e| self.s[e] == b'\'')
                } else {
                    // One character, however many bytes it has.
                    let len = self.src[start + 1..].chars().next().map_or(1, char::len_utf8);
                    Some(start + 1 + len).filter(|&e| self.at(e) == b'\'')
                };
                if let Some(e) = end {
                    self.i = e + 1;
                    self.push(start, STRING);
                } else {
                    self.i += 1;
                    self.take_while(ident);
                    if has(RUST) {
                        self.push(start, TYPE); // a lifetime
                    }
                }
                operand = true;
                continue;
            }
            if c.is_ascii_digit() || (c == b'.' && self.at(start + 1).is_ascii_digit() && !operand && self.prev() != b'.') {
                self.number();
                operand = true;
                continue;
            }
            if (c == b'@' && has(AT) || c == b'$' && has(DOLLAR)) && (ident_start(self.at(start + 1)) || self.at(start + 1) == b'{') {
                self.i += 1;
                if self.at(self.i) == b'{' {
                    self.i = self.find(self.i, "}").map_or(self.end, |e| e + 1).min(self.line_end(start));
                } else {
                    self.take_while(|b| ident(b) || (c == b'@' && b == b'.'));
                }
                let constant = words.get(&self.src[start..self.i]) == Some(&VALUE);
                self.push(start, if constant { VALUE } else if c == b'@' { FUNCTION } else { PROPERTY });
                operand = true;
                continue;
            }
            if c == b':' && has(SYMBOLS) && ident_start(self.at(start + 1)) && !ident(self.prev()) && self.prev() != b':' {
                self.i += 1;
                self.take_while(|b| ident(b) || b == b'-' || b == b'?' || b == b'!');
                self.push(start, VALUE);
                operand = true;
                continue;
            }
            if ident_start(c) || (c == b'$' && has(JS)) || (c == b'#' && has(LISP)) {
                let more = |b: u8| ident(b) || (has(DASHES) && b == b'-') || (has(JS) && b == b'$') || (has(LISP) && matches!(b, b'*' | b'!' | b'?' | b'>' | b'/'));
                self.i += 1;
                self.take_while(more);
                let word = &self.src[start..self.i];
                if matches!(self.at(self.i), b'"' | b'\'') && !spec.prefixes.is_empty() && spec.prefixes.split(' ').any(|p| p == word) {
                    let rest = self.i;
                    let long = spec.long.iter().find(|(open, _)| self.starts(open));
                    let close = long.map_or(if self.s[rest] == b'"' { "\"" } else { "'" }, |l| l.1);
                    self.i += long.map_or(1, |l| l.0.len());
                    self.string(start, close, true, long.is_some());
                    operand = true;
                    continue;
                }
                let before = self.s[..start].iter().rev().copied().find(|b| !b.is_ascii_whitespace()).unwrap_or(0);
                let member = before == b'.' && self.s[..start].ends_with(b".") && !self.s[..start].ends_with(b"..");
                let known = if has(NO_CASE) { words.get(word.to_ascii_lowercase().as_str()) } else { words.get(word) }.copied().filter(|_| !member || word == "await");
                let next = self.at(self.i);
                let letters = word.bytes().filter(u8::is_ascii_alphabetic).count();
                let kind = if let Some(k) = known {
                    k
                } else if defines {
                    FUNCTION
                } else if has(RUST) && next == b'!' && matches!(self.at(self.i + 1), b'(' | b'[' | b'{' | b' ') && self.at(self.i + 2) != b'=' {
                    self.i += 1;
                    FUNCTION
                } else if next == b'(' && !has(LISP) || (has(LISP) && before == b'(') {
                    if has(CAPITAL_TYPES) && c.is_ascii_uppercase() { TYPE } else { FUNCTION }
                } else if letters > 1 && !has(NO_CASE) && word.bytes().all(|b| !b.is_ascii_lowercase() && b < 0x80) {
                    VALUE
                } else if has(CAPITAL_TYPES) && c.is_ascii_uppercase() {
                    TYPE
                } else {
                    0
                };
                if kind != 0 {
                    self.push(start, kind);
                }
                defines = kind == KEYWORD && matches!(word, "fn" | "def" | "func" | "function" | "fun" | "sub" | "defp" | "defmacro" | "macro_rules");
                operand = kind != KEYWORD || word == "this" || word == "super";
                continue;
            }
            if has(JS) && c == b'/' && !operand {
                // A regular expression, if it ends on this line.
                let (mut p, end, mut class) = (start + 1, self.line_end(start), false);
                while p < end && (self.s[p] != b'/' || class) {
                    match self.s[p] {
                        b'\\' => p += 1,
                        b'[' => class = true,
                        b']' => class = false,
                        _ => {}
                    }
                    p += 1;
                }
                if p < end && p > start + 1 {
                    self.i = p + 1;
                    self.take_while(|b| b.is_ascii_alphabetic());
                    self.push(start, STRING);
                    operand = true;
                    continue;
                }
            }
            operand = matches!(c, b')' | b']' | b'}');
            defines = false; // `fn(x)`, a function without a name
            self.sign();
        }
    }

    /// A string in backquotes, with code in `${…}`.
    fn template(&mut self, lang: usize) {
        let mut start = self.i;
        self.i += 1;
        while self.i < self.end {
            match self.s[self.i] {
                b'\\' => self.escape(),
                b'`' => {
                    self.i += 1;
                    break;
                }
                b'$' if self.at(self.i + 1) == b'{' => {
                    let (mut open, mut p) = (0usize, self.i + 1);
                    while p < self.end {
                        match self.s[p] {
                            b'{' => open += 1,
                            b'}' => open -= 1,
                            _ => {}
                        }
                        if open == 0 {
                            break;
                        }
                        p += 1;
                    }
                    if p >= self.end {
                        self.i += 2; // not closed (yet)
                        continue;
                    }
                    self.push(start, STRING);
                    self.sign_range(self.i, self.i + 2);
                    self.inner(Lang::Generic(lang), self.i, p);
                    self.sign_range(p, p + 1);
                    start = self.i;
                }
                _ => self.i += 1,
            }
        }
        self.push(start, STRING);
    }

    fn sign_range(&mut self, start: usize, end: usize) {
        self.i = end;
        self.push(start, PUNCTUATION);
    }

    fn markup(&mut self) {
        while self.i < self.end {
            let start = self.i;
            if self.starts("<!--") {
                self.i = self.find(start, "-->").map_or(self.end, |e| e + 3);
                self.push(start, COMMENT);
            } else if self.starts("<![CDATA[") {
                self.i = self.find(start, "]]>").map_or(self.end, |e| e + 3);
                self.push(start, STRING);
            } else if self.s[start] == b'<' && (ident_start(self.at(start + 1)) || matches!(self.at(start + 1), b'/' | b'!' | b'?')) {
                self.i += 1;
                self.take_while(|c| matches!(c, b'/' | b'!' | b'?'));
                self.push(start, PUNCTUATION);
                let closing = self.s[self.i - 1] == b'/';
                let name = self.take_while(|c| ident(c) || matches!(c, b'-' | b':' | b'.'));
                let tag = self.src[name..self.i].to_ascii_lowercase();
                self.push(name, TAG);
                while self.i < self.end && self.s[self.i] != b'>' && self.s[self.i] != b'<' {
                    let at = self.i;
                    match self.s[at] {
                        q @ (b'"' | b'\'') => {
                            self.i += 1;
                            self.string(at, if q == b'"' { "\"" } else { "'" }, false, true);
                        }
                        b'=' => {
                            self.sign();
                            // A value without quotes.
                            let v = self.take_while(|c| !c.is_ascii_whitespace() && !matches!(c, b'"' | b'\'' | b'>' | b'{'));
                            self.push(v, STRING);
                        }
                        b'/' | b'?' => self.sign_range(at, at + 1),
                        c if c.is_ascii_whitespace() => self.i += 1,
                        _ => {
                            self.i += 1;
                            self.take_while(|c| !c.is_ascii_whitespace() && !matches!(c, b'=' | b'>' | b'/' | b'"' | b'\'' | b'<'));
                            self.push(at, PROPERTY);
                        }
                    }
                }
                if self.at(self.i) == b'>' {
                    let own = self.s[self.i - 1] == b'/';
                    self.sign_range(self.i, self.i + 1);
                    let lang = match tag.as_str() {
                        "script" => language("js"),
                        "style" => Some(Lang::Css(false)),
                        _ => None,
                    };
                    if let Some(lang) = lang.filter(|_| !closing && !own) {
                        let end = self.find(self.i, &format!("</{tag}")).unwrap_or(self.end);
                        self.inner(lang, self.i, end);
                    }
                }
            } else if self.s[start] == b'&' {
                self.i += 1;
                self.take_while(|c| c.is_ascii_alphanumeric() || c == b'#');
                if self.at(self.i) == b';' && self.i > start + 1 {
                    self.i += 1;
                    self.push(start, VALUE);
                }
            } else {
                self.i += 1;
            }
        }
    }

    fn css(&mut self, line_comments: bool) {
        // Whether the statement at hand is a selector, and where it ends.
        let (mut until, mut selector) = (self.i, false);
        while self.i < self.end {
            let (start, c) = (self.i, self.s[self.i]);
            if self.starts("/*") {
                self.i = self.find(start + 2, "*/").map_or(self.end, |e| e + 2);
                self.push(start, COMMENT);
                continue;
            }
            if line_comments && self.starts("//") {
                self.rest_of_line(COMMENT);
                continue;
            }
            if c.is_ascii_whitespace() {
                self.i += 1;
                continue;
            }
            if start >= until && !matches!(c, b'{' | b'}' | b';') {
                until = (start..self.end).find(|&p| matches!(self.s[p], b';' | b'}') || (self.s[p] == b'{' && self.s[p - 1.min(p)] != b'#')).unwrap_or(self.end);
                selector = self.at(until) == b'{';
                if c != b'@' && c != b'$' && !selector {
                    self.take_while(|c| ident(c) || c == b'-');
                    self.push(start, PROPERTY);
                    if self.i > start {
                        continue;
                    }
                }
            }
            match c {
                b'"' | b'\'' => {
                    self.i += 1;
                    self.string(start, if c == b'"' { "\"" } else { "'" }, true, false);
                }
                b'@' | b'$' => {
                    self.i += 1;
                    self.take_while(|c| ident(c) || c == b'-');
                    self.push(start, if c == b'@' { KEYWORD } else { PROPERTY });
                    selector &= c != b'@';
                }
                b'#' | b'.' if selector && (ident_start(self.at(start + 1)) || self.at(start + 1) == b'-') => {
                    self.i += 1;
                    self.take_while(|c| ident(c) || c == b'-');
                    self.push(start, TYPE);
                }
                b'#' => {
                    self.i += 1;
                    self.take_while(|c| c.is_ascii_hexdigit());
                    self.push(start, VALUE);
                }
                b'!' => {
                    self.i += 1;
                    self.take_while(ident);
                    self.push(start, KEYWORD);
                }
                b'0'..=b'9' => {
                    self.number();
                    let percent = self.take_while(|c| c == b'%');
                    self.push(percent, VALUE);
                }
                _ if ident_start(c) || (c == b'-' && (ident_start(self.at(start + 1)) || self.at(start + 1) == b'-')) => {
                    self.i += 1;
                    self.take_while(|c| ident(c) || c == b'-');
                    let call = self.at(self.i) == b'(';
                    if selector {
                        self.push(start, if self.s[..start].ends_with(b":") { FUNCTION } else { TAG });
                    } else if call {
                        self.push(start, FUNCTION);
                    }
                }
                _ => self.sign(),
            }
        }
    }

    fn json(&mut self) {
        while self.i < self.end {
            let (start, c) = (self.i, self.s[self.i]);
            match c {
                b'"' | b'\'' => {
                    self.i += 1;
                    self.string(start, if c == b'"' { "\"" } else { "'" }, true, false);
                    if self.ahead() == b':' {
                        if let Some(t) = self.out.last_mut() {
                            t.1 = PROPERTY;
                        }
                    }
                }
                b'/' if self.starts("//") => self.rest_of_line(COMMENT),
                b'/' if self.starts("/*") => {
                    self.i = self.find(start + 2, "*/").map_or(self.end, |e| e + 2);
                    self.push(start, COMMENT);
                }
                b'0'..=b'9' => self.number(),
                _ if ident_start(c) => {
                    self.take_while(ident);
                    let key = self.ahead() == b':';
                    self.push(start, if key { PROPERTY } else { VALUE });
                }
                _ if c.is_ascii_whitespace() => self.i += 1,
                _ => self.sign(),
            }
        }
    }

    /// A value in YAML, TOML or an INI file that isn't in quotes.
    fn scalar(&mut self, start: usize, end: usize) {
        let t = self.src[start..end].trim_end();
        self.i = start + t.len();
        let constant = matches!(t.to_ascii_lowercase().as_str(), "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "~" | "inf" | "nan");
        let digits = t.trim_start_matches(['-', '+']);
        let number = digits.starts_with(|c: char| c.is_ascii_digit()) && digits.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-' | b'+'));
        self.push(start, if constant || number { VALUE } else { STRING });
        self.i = end;
    }

    fn yaml(&mut self) {
        let mut line = self.i;
        // Deeper lines than this belong to the text behind `|` or `>`.
        let mut text: Option<usize> = None;
        while line < self.end {
            let end = self.line_end(line);
            let indent = self.s[line..end].iter().take_while(|&&c| c == b' ').count();
            self.i = line + indent;
            line = end + 1;
            if self.i >= end || self.s[self.i] == b'\r' {
                continue;
            }
            if text.is_some_and(|t| indent > t) {
                let start = self.i;
                self.i = end;
                self.push(start, STRING);
                continue;
            }
            text = None;
            if self.starts("---") || self.starts("...") {
                self.sign_range(self.i, self.i + 3);
            }
            let mut first = true;
            while self.i < end {
                let (start, c) = (self.i, self.s[self.i]);
                let spaced = self.prev().is_ascii_whitespace();
                if c == b'#' && spaced {
                    self.rest_of_line(COMMENT);
                } else if c.is_ascii_whitespace() {
                    self.i += 1;
                } else if matches!(c, b'[' | b']' | b'{' | b'}' | b',' | b':') || (matches!(c, b'-' | b'?') && first && matches!(self.at(start + 1), b' ' | b'\n' | 0)) {
                    self.sign_range(start, start + 1);
                } else if matches!(c, b'&' | b'*' | b'!') {
                    self.take_while(|c| !c.is_ascii_whitespace() && c != b',');
                    self.push(start, TYPE);
                } else if matches!(c, b'|' | b'>') && !first {
                    self.take_while(|c| matches!(c, b'|' | b'>' | b'+' | b'-' | b'0'..=b'9'));
                    self.push(start, OPERATOR);
                    text = Some(indent);
                } else {
                    // A key or a value, up to `: `, ` #` or, in brackets, `,`.
                    let quoted = matches!(c, b'"' | b'\'');
                    if quoted {
                        self.i += 1;
                        self.string(start, if c == b'"' { "\"" } else { "'" }, c == b'"', false);
                    } else {
                        let flow = self.s[self.line_begin(start)..start].iter().any(|b| matches!(b, b'[' | b'{'));
                        let mut p = start;
                        while p < end {
                            let after = self.at(p + 1);
                            if (self.s[p] == b':' && (after.is_ascii_whitespace() || after == 0)) || (self.s[p] == b'#' && self.s[p - 1.min(p)] == b' ' && p > start) || (flow && matches!(self.s[p], b',' | b']' | b'}')) {
                                break;
                            }
                            p += 1;
                        }
                        self.scalar(start, p.max(start + 1));
                    }
                    if self.at(self.i) == b':' && matches!(self.at(self.i + 1), b' ' | b'\n' | b'\r' | b'\t' | 0) {
                        if let Some(t) = self.out.last_mut() {
                            t.1 = PROPERTY;
                        }
                        self.sign_range(self.i, self.i + 1);
                    }
                    first = false;
                }
            }
        }
        self.i = self.end;
    }

    fn line_begin(&self, i: usize) -> usize {
        self.s[..i].iter().rposition(|&c| c == b'\n').map_or(0, |p| p + 1)
    }

    fn ini(&mut self) {
        // Behind the `=` of a line; brackets there are lists.
        let mut value = false;
        let mut open = 0usize;
        while self.i < self.end {
            let (start, c) = (self.i, self.s[self.i]);
            let end = self.line_end(start);
            match c {
                b'\n' => {
                    value = open > 0;
                    self.i += 1;
                }
                _ if c.is_ascii_whitespace() => self.i += 1,
                b'#' | b';' if self.prev().is_ascii_whitespace() => self.rest_of_line(COMMENT),
                b'[' if !value => {
                    self.i = self.s[start..end].iter().rposition(|&c| c == b']').map_or(end, |p| start + p + 1);
                    self.push(start, TAG);
                }
                b'"' | b'\'' => {
                    let long = if c == b'"' { "\"\"\"" } else { "'''" };
                    let lines = self.starts(long);
                    self.i += if lines { 3 } else { 1 };
                    self.string(start, if lines { long } else { &long[..1] }, c == b'"', lines);
                    if !value {
                        if let Some(t) = self.out.last_mut() {
                            t.1 = PROPERTY;
                        }
                    }
                }
                b'=' | b':' if !value => {
                    self.sign_range(start, start + 1);
                    value = true;
                }
                b'[' | b'{' => {
                    open += 1;
                    self.sign_range(start, start + 1);
                    value = c == b'[';
                }
                b']' | b'}' => {
                    open = open.saturating_sub(1);
                    self.sign_range(start, start + 1);
                }
                b',' => {
                    self.sign_range(start, start + 1);
                    // The next key of `{ a = 1, b = 2 }`.
                    let line = &self.s[self.line_begin(start)..start];
                    value = line.iter().rposition(|&c| c == b'{').is_none_or(|b| line[b..].contains(&b'}') || line[b..].iter().rposition(|&c| c == b'[').is_some_and(|l| !line[b + l..].contains(&b']')));
                }
                _ if value => {
                    let stop = (start + 1..end)
                        .find(|&p| (self.s[p] == b'#' && self.s[p - 1] == b' ') || (open > 0 && matches!(self.s[p], b',' | b']' | b'}')))
                        .unwrap_or(end);
                    self.scalar(start, stop);
                }
                _ => {
                    self.i += 1;
                    self.take_while(|c| !matches!(c, b'=' | b':' | b'\n' | b'"' | b' '));
                    self.push(start, PROPERTY);
                }
            }
        }
    }

    fn shell(&mut self) {
        const WORDS: &[&str] = &["if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac", "in", "function", "select", "time", "return", "break", "continue", "exit", "local", "export", "declare", "readonly", "set", "unset", "shift", "end", "begin"];
        // The next word is a command.
        let mut command = true;
        let mut heredoc: Option<(String, bool)> = None;
        while self.i < self.end {
            let (start, c) = (self.i, self.s[self.i]);
            match c {
                b'\n' => {
                    self.i += 1;
                    command = true;
                    if let Some((mark, tabs)) = heredoc.take() {
                        let text = self.i;
                        while self.i < self.end {
                            let end = self.line_end(self.i);
                            let line = &self.src.as_bytes()[self.i..end];
                            let line = if tabs { &line[line.iter().take_while(|&&c| c == b'\t').count()..] } else { line };
                            if line == mark.as_bytes() {
                                break;
                            }
                            self.i = (end + 1).min(self.end);
                        }
                        self.push(text, STRING);
                        let at = self.i;
                        self.i = self.line_end(at);
                        self.push(at, OPERATOR);
                    }
                }
                b' ' | b'\t' | b'\r' => self.i += 1,
                b'#' if self.prev().is_ascii_whitespace() || self.prev() == b';' => self.rest_of_line(COMMENT),
                b'\\' => self.escape(),
                b'\'' => {
                    self.i += 1;
                    self.string(start, "'", false, true);
                    command = false;
                }
                b'"' => {
                    self.quoted();
                    command = false;
                }
                b'$' | b'`' => {
                    command = self.variable();
                }
                b'<' if self.starts("<<") && !self.starts("<<<") => {
                    self.i += 2;
                    let tabs = self.at(self.i) == b'-';
                    self.i += usize::from(tabs);
                    self.push(start, OPERATOR);
                    self.take_while(|c| c == b' ');
                    let mark = self.take_while(|c| ident(c) || matches!(c, b'"' | b'\'' | b'\\'));
                    let name = self.src[mark..self.i].replace(['"', '\'', '\\'], "");
                    self.push(mark, OPERATOR);
                    if !name.is_empty() {
                        heredoc = Some((name, tabs));
                    }
                }
                b'|' | b'&' | b';' | b'(' | b'{' => {
                    self.sign();
                    command = true;
                }
                b')' | b'}' | b'[' | b']' | b'<' | b'>' | b'=' | b'!' | b'*' | b'?' => self.sign(),
                _ => {
                    self.i += 1;
                    self.take_while(|c| !c.is_ascii_whitespace() && !matches!(c, b'|' | b'&' | b';' | b'(' | b')' | b'<' | b'>' | b'"' | b'\'' | b'$' | b'`' | b'=' | b'\\' | b'}' | b']'));
                    let word = &self.src[start..self.i];
                    let next = self.at(self.i);
                    if command && next == b'=' {
                        self.push(start, PROPERTY); // NAME=value
                        self.sign_range(self.i, self.i + 1);
                        self.take_while(|c| !c.is_ascii_whitespace() && !matches!(c, b'"' | b'\'' | b'$' | b'(' | b'`' | b';' | b'&' | b'|'));
                        command = self.at(self.i) == b' ';
                    } else if WORDS.contains(&word) && (command || word == "in" || word == "do" || word == "then") {
                        self.push(start, KEYWORD);
                        command = !matches!(word, "for" | "case" | "in" | "select" | "function" | "export" | "local" | "declare" | "readonly" | "set" | "unset");
                        if matches!(word, "export" | "local" | "declare" | "readonly") {
                            self.take_while(|c| c == b' ');
                            let name = self.take_while(ident);
                            self.push(name, PROPERTY);
                        }
                    } else if command {
                        self.push(start, FUNCTION);
                        // `sudo pacman`: both are commands.
                        command = matches!(word, "sudo" | "doas" | "env" | "exec" | "command" | "nohup" | "xargs" | "time");
                    } else if (word.starts_with('-') && word.len() > 1) || word.bytes().all(|b| b.is_ascii_digit()) {
                        self.push(start, VALUE);
                    }
                }
            }
        }
    }

    /// `"…"` with variables in it.
    fn quoted(&mut self) {
        let mut start = self.i;
        self.i += 1;
        while self.i < self.end {
            match self.s[self.i] {
                b'\\' => self.escape(),
                b'"' => {
                    self.i += 1;
                    break;
                }
                b'$' if ident(self.at(self.i + 1)) || matches!(self.at(self.i + 1), b'{' | b'(' | b'@' | b'?' | b'#' | b'*') => {
                    self.push(start, STRING);
                    if self.at(self.i + 1) == b'(' {
                        // `$(…)` up to its bracket, or just the sign.
                        let (mut open, mut p) = (0usize, self.i + 1);
                        while p < self.end {
                            match self.s[p] {
                                b'(' => open += 1,
                                b')' => open -= 1,
                                _ => {}
                            }
                            if open == 0 {
                                break;
                            }
                            p += 1;
                        }
                        self.sign_range(self.i, self.i + 2);
                        if p < self.end {
                            self.inner(Lang::Shell, self.i, p);
                            self.sign_range(p, p + 1);
                        }
                    } else {
                        self.variable();
                    }
                    start = self.i;
                }
                _ => self.i += 1,
            }
        }
        self.push(start, STRING);
    }

    /// `$name`, `${…}`; returns whether a command follows (`$(`, `` ` ``).
    fn variable(&mut self) -> bool {
        let start = self.i;
        let backquote = self.s[start] == b'`';
        self.i += 1;
        match self.at(self.i) {
            _ if backquote => {
                self.push(start, PUNCTUATION);
                return true;
            }
            b'(' => {
                self.i += 1;
                self.push(start, PUNCTUATION);
                return true;
            }
            b'{' => {
                self.i = self.find(self.i, "}").map_or(self.end, |e| e + 1).min(self.line_end(start));
            }
            c if ident(c) => {
                self.take_while(ident);
            }
            b'@' | b'?' | b'#' | b'*' | b'$' | b'!' | b'-' => self.i += 1,
            _ => {}
        }
        self.push(start, PROPERTY);
        false
    }

    fn session(&mut self) {
        while self.i < self.end {
            let (start, end) = (self.i, self.line_end(self.i));
            let line = &self.src[start..end];
            let prompt = if line.starts_with("$ ") || line.starts_with("# ") || line.starts_with("% ") || line.starts_with("> ") {
                2
            } else {
                // `user@host:~$ `
                line.find("$ ").filter(|&p| line[..p].contains('@') && !line[..p].contains(' ') || line.starts_with('[') && line[..p].ends_with(']')).map_or(0, |p| p + 2)
            };
            if prompt > 0 {
                self.i = start + prompt - 1;
                self.push(start, COMMENT);
                self.inner(Lang::Shell, start + prompt, end);
            }
            self.i = end + 1;
        }
        self.i = self.end;
    }

    fn diff(&mut self) {
        while self.i < self.end {
            let kind = if self.starts("+++") || self.starts("---") || self.starts("diff ") || self.starts("index ") {
                COMMENT
            } else {
                match self.s[self.i] {
                    b'+' | b'>' => STRING,
                    b'-' | b'<' => TAG,
                    b'@' => FUNCTION,
                    b'!' => VALUE,
                    _ => 0,
                }
            };
            if kind == 0 {
                self.i = self.line_end(self.i);
            } else {
                self.rest_of_line(kind);
            }
            self.i += 1;
        }
        self.i = self.end;
    }

    fn tex(&mut self) {
        while self.i < self.end {
            let (start, c) = (self.i, self.s[self.i]);
            match c {
                b'%' => self.rest_of_line(COMMENT),
                b'\\' => {
                    self.i += 1;
                    if self.take_while(|c| c.is_ascii_alphabetic() || c == b'@') == self.i {
                        // `\%`, `\\`; whole characters only.
                        self.i += usize::from(self.at(self.i) < 0x80 && self.i < self.end);
                    }
                    let name = &self.src[start..self.i];
                    let env = matches!(name, "\\begin" | "\\end");
                    self.push(start, if env || name.starts_with("\\documentclass") || name.starts_with("\\usepackage") { KEYWORD } else { FUNCTION });
                    if env && self.at(self.i) == b'{' {
                        self.sign_range(self.i, self.i + 1);
                        let n = self.take_while(|c| c != b'}' && c != b'\n');
                        self.push(n, TYPE);
                    }
                }
                b'$' | b'&' | b'^' | b'_' | b'~' => {
                    self.i += 1;
                    self.push(start, OPERATOR);
                }
                b'@' if ident_start(self.at(start + 1)) => {
                    self.i += 1;
                    self.take_while(ident);
                    self.push(start, KEYWORD);
                }
                b'{' | b'}' | b'[' | b']' => self.sign(),
                b'0'..=b'9' if !ident(self.prev()) => self.number(),
                _ => self.i += 1,
            }
        }
    }

    fn make(&mut self) {
        while self.i < self.end {
            let start = self.i;
            let end = self.line_end(start);
            let line = &self.src[start..end];
            if line.starts_with(['\t', ' ']) {
                self.inner(Lang::Shell, start, end);
            } else if line.starts_with('#') {
                self.rest_of_line(COMMENT);
            } else if let Some(p) = line.find(['=', ':']).filter(|&p| p > 0) {
                let assign = line[p..].starts_with('=') || line[p..].starts_with(":=") || line[p..].starts_with("::=");
                let name = line[..p].trim_end_matches([' ', '?', '+', '!', '\t']);
                self.i = start + name.len();
                self.push(start, if assign { PROPERTY } else { FUNCTION });
                let sign = start + p + line[p..].bytes().take_while(|b| matches!(b, b':' | b'=')).count();
                let op = self.i + (start + p - self.i).min(self.src[self.i..start + p].bytes().take_while(|&b| b == b' ').count());
                self.i = sign;
                self.push(op, OPERATOR);
                self.variables(end);
            } else {
                let word = line.find(' ').unwrap_or(line.len());
                if matches!(&line[..word], "ifeq" | "ifneq" | "ifdef" | "ifndef" | "else" | "endif" | "include" | "-include" | "define" | "endef" | "export" | "override" | "vpath") {
                    self.i = start + word;
                    self.push(start, KEYWORD);
                }
                self.variables(end);
            }
            self.i = end + 1;
        }
        self.i = self.end;
    }

    /// `$(NAME)`, `${NAME}` and `$@` up to `end`, and a comment.
    fn variables(&mut self, end: usize) {
        while self.i < end {
            let start = self.i;
            match self.s[start] {
                b'#' => return self.rest_of_line(COMMENT),
                b'$' => {
                    let close = match self.at(start + 1) {
                        b'(' => ")",
                        b'{' => "}",
                        _ => "",
                    };
                    self.i = if close.is_empty() { (start + 2).min(end) } else { self.find(start, close).map_or(end, |e| e + 1).min(end) };
                    while !self.src.is_char_boundary(self.i) {
                        self.i += 1;
                    }
                    self.push(start, PROPERTY);
                }
                _ => self.i += 1,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: &[&str] = &["rust", "c", "cpp", "js", "python", "java", "cs", "go", "php", "ruby", "lua", "sql", "haskell", "html", "css", "scss", "json", "yaml", "toml", "bash", "console", "diff", "latex", "make", "lisp", "powershell", "perl", "elixir", "julia", "dockerfile", "nix"];

    #[track_caller]
    fn has(lang: &str, src: &str, want: &[(&str, u32)]) {
        let got: Vec<_> = tokens(language(lang).unwrap(), src).into_iter().map(|(r, k)| (&src[r], k)).collect();
        for w in want {
            assert!(got.contains(w), "{w:?} not in {got:?}");
        }
    }

    #[test]
    fn names() {
        assert_eq!(language("rust,ignore"), language("rs"));
        assert_eq!(language("js {1,3}"), language("JavaScript"));
        assert_eq!(language("{python}"), language("py"));
        assert_eq!(language("c++"), language("cpp"));
        assert_ne!(language("c"), language("c#"));
        assert_eq!(language("mermaid"), None);
        assert_eq!(language(""), None);
        assert!(SPECS.len() <= 64);
    }

    #[test]
    fn c_like() {
        has("rust", "#[derive(Debug)]\nfn main<'a>(x: &'a str) -> Vec<u8> { println!(\"a\\\"b {}\", 'c', 0x1f, 1..2); /* a /* b */ c */ r#\"x\"y\"# } // end", &[
            ("#[derive(Debug)]", PROPERTY), ("fn", KEYWORD), ("main", FUNCTION), ("'a", TYPE), ("str", TYPE), ("Vec", TYPE), ("println!", FUNCTION),
            ("\"a\\\"b {}\"", STRING), ("'c'", STRING), ("0x1f", VALUE), ("1", VALUE), ("/* a /* b */ c */", COMMENT), ("r#\"x\"y\"#", STRING), ("// end", COMMENT),
        ]);
        has("c", "#include <stdio.h>\n#define MAX 10\nint main(void) { return '\\n' + 1e-5f; }", &[("#include", KEYWORD), ("<stdio.h>", STRING), ("MAX", VALUE), ("int", TYPE), ("'\\n'", STRING), ("1e-5f", VALUE)]);
        has("js", "const a = `x ${b + `y`} z`, r = /a[/]b/gi, d = a / b / 2; x.type; f(null)", &[("const", KEYWORD), ("`x ", STRING), ("/a[/]b/gi", STRING), ("2", VALUE), ("f", FUNCTION), ("null", VALUE)]);
        has("python", "@app.route('/')\ndef f(self):\n    \"\"\"Doc\n    more\"\"\"\n    return f\"{x}\" # c", &[("@app.route", FUNCTION), ("def", KEYWORD), ("self", VALUE), ("\"\"\"Doc\n    more\"\"\"", STRING), ("f\"{x}\"", STRING), ("# c", COMMENT)]);
        has("sql", "SELECT count(*) FROM t WHERE a = 'x' -- c", &[("SELECT", KEYWORD), ("count", FUNCTION), ("'x'", STRING), ("-- c", COMMENT)]);
        has("ruby", "x = :sym # c\n=begin\nno\n=end\nputs \"a\"", &[(":sym", VALUE), ("# c", COMMENT), ("=begin\nno\n=end", COMMENT)]);
        has("lisp", "(defun my-fn (x) (other-fn x)) ; c", &[("defun", KEYWORD), ("other-fn", FUNCTION), ("; c", COMMENT)]);
    }

    #[test]
    fn data_and_markup() {
        has("html", "<!-- c --><a href=\"x\" id=y>&amp;</a><script>let a = 1;</script><style>p { color: red }</style>", &[
            ("<!-- c -->", COMMENT), ("a", TAG), ("href", PROPERTY), ("\"x\"", STRING), ("y", STRING), ("&amp;", VALUE), ("let", KEYWORD), ("color", PROPERTY),
        ]);
        has("css", ".a > p:hover { margin: 1.5em 10%; background: url(\"x\") #fff !important }\n@media print { a { b: c } }", &[
            (".a", TYPE), ("p", TAG), ("hover", FUNCTION), ("margin", PROPERTY), ("1.5em", VALUE), ("10%", VALUE), ("url", FUNCTION), ("#fff", VALUE), ("!important", KEYWORD), ("@media", KEYWORD), ("b", PROPERTY),
        ]);
        has("json", "{\"a\": \"b\", \"c\": [1, true, null]}", &[("\"a\"", PROPERTY), ("\"b\"", STRING), ("1", VALUE), ("true", VALUE)]);
        has("yaml", "a: 1 # c\nb: some text\nc:\n  - x: true\n  - \"q\"\nd: |\n  one: two\n  three\ne: [1, b]\nurl: http://x.org", &[
            ("a", PROPERTY), ("1", VALUE), ("# c", COMMENT), ("some text", STRING), ("x", PROPERTY), ("true", VALUE), ("\"q\"", STRING), ("one: two", STRING), ("three", STRING), ("e", PROPERTY), ("b", STRING), ("http://x.org", STRING),
        ]);
        has("toml", "[a.b]\nkey = \"v\" # c\nn = 1.5\nl = [\n  \"x\",\n  2,\n]\nt = { a = 1, b = \"c\" }", &[("[a.b]", TAG), ("key", PROPERTY), ("\"v\"", STRING), ("# c", COMMENT), ("1.5", VALUE), ("\"x\"", STRING), ("2", VALUE), ("b", PROPERTY), ("\"c\"", STRING)]);
        has("diff", "--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n same", &[("--- a", COMMENT), ("@@ -1 +1 @@", FUNCTION), ("-old", TAG), ("+new", STRING)]);
    }

    #[test]
    fn shells() {
        has("bash", "#!/bin/bash\nA=1 sudo pacman -S foo | grep \"x $HOME $(ls -l)\" # c\nif [ -f x ]; then echo 'a'; fi\ncat <<EOF\nnot a command\nEOF\nls", &[
            ("#!/bin/bash", COMMENT), ("A", PROPERTY), ("sudo", FUNCTION), ("pacman", FUNCTION), ("-S", VALUE), ("grep", FUNCTION), ("\"x ", STRING), ("$HOME", PROPERTY), ("ls", FUNCTION),
            ("# c", COMMENT), ("if", KEYWORD), ("then", KEYWORD), ("echo", FUNCTION), ("'a'", STRING), ("not a command\n", STRING), ("EOF", OPERATOR),
        ]);
        has("console", "$ ls -l\ntotal 0\nme@pc:~$ cd x", &[("$", COMMENT), ("ls", FUNCTION), ("-l", VALUE), ("cd", FUNCTION)]);
        has("make", "CC := gcc\nall: main.o # c\n\t$(CC) -o x\nifdef X", &[("CC", PROPERTY), ("all", FUNCTION), ("# c", COMMENT), ("ifdef", KEYWORD)]);
        has("latex", "\\begin{a}\n\\frac{1}{2} % c", &[("\\begin", KEYWORD), ("a", TYPE), ("\\frac", FUNCTION), ("% c", COMMENT)]);
    }

    /// Any text in any language: no panics, tokens in order and on characters.
    #[test]
    fn survives_anything() {
        let bits = ["\"", "'", "`", "/*", "*/", "//", "#", "<", ">", "{", "}", "(", ")", "[", "]", "\\", "\n", " ", "é", "😀", "a", "Fn", "1", ".", "$", "@", ":", "=", "-", "|", "<<", "EOF", "r#", "<!--", "${", "$(", "%", "&", ";", ",", "!", "'''", "\"\"\"", "\t", "=begin", "<script>", "</"];
        let mut seed = 1u64;
        for round in 0..6000 {
            let mut s = String::new();
            for _ in 0..(round % 40) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                s.push_str(bits[(seed >> 33) as usize % bits.len()]);
            }
            for lang in ALL {
                let mut at = 0;
                for (r, k) in tokens(language(lang).unwrap(), &s) {
                    assert!(r.start >= at && r.end > r.start && r.end <= s.len() && k > 0, "{lang}: {r:?} in {s:?}");
                    assert!(s.is_char_boundary(r.start) && s.is_char_boundary(r.end), "{lang}: {r:?} in {s:?}");
                    at = r.end;
                }
            }
        }
    }
}
