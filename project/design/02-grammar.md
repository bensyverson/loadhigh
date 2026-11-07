# LoadHigh: grammar

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). This is the normative grammar for edition 1. It is written to be LL(2) with one lexer-level rule (newline termination); spike S4 checks that it parses the nine-game corpus unambiguously once the corpus is transcribed.

## Lexical rules

- **Encoding:** UTF-8. Identifiers are ASCII `[A-Za-z_][A-Za-z0-9_]*`. Non-ASCII appears only inside string literals (the font maps `♥ ● ▼ ▶` and whatever a `font` declaration adds).
- **Comments:** `//` to end of line. `/* */` is not supported (one form; the formatter never has to choose).
- **Newlines terminate statements.** A newline is a terminator unless the line ends with a binary operator, a comma, an opening bracket (`( [ {`), or the next line begins with `.`, `)`, `]`, `}` or `else`. `;` separates statements on one line. The lexer applies this rule and emits `TERM` tokens; the parser never sees raw newlines.
- **Keywords** (reserved; cannot be identifiers): `actor and as asm await back break camera const continue cut cycles disabled edition else emit enum every fade false fn for from game goto held hit if in is kill let lines loop map match menu model music none not on or palette par play pool pressed press proc race raster reads record release released repeat return saved say scene self sfx song spawn sprite start suspend table targets task test text then tiles true union until use var wait when while with writes yield`.
- **Button names** `a b start select up down left right` are keywords only after `press`, `release`, `held.`, `pressed.`, `released.`.
- **Literals:** decimal integers `123`, hex `0xFF`, binary `0b1010`, fixed-point `1.5` / `.25` / `-0.5`, `true`, `false`, `none`, `back`, strings `"…"` with `\"`, `\\`, `\n` and `{…}` holes (03-types ▸ templates), raw triple-quoted `"""…"""` for map and picture literals (no escapes, newlines significant), and character literals `'#'` in legends.
- **Operators**, highest precedence first: postfix `. [] ()`, unary `- not ~`, `as`, `* / %`, `+ -`, `<< >>`, `&`, `^`, `|`, `.. ..=`, `< <= > >= == != is in has`, `and`, `or`, `if then else` (expression form, lowest). `+= -= *= /= %= &= |= ^= <<= >>=` are statement-level only.

## Grammar (EBNF)

`{x}` zero or more, `[x]` optional, `|` alternatives, `'…'` literals, UPPER tokens.

```ebnf
file        = { item TERM } ;
item        = game | use | const | var | enum | union | record | table | map
            | asset | fn | proc | task | actor | pool | scene | start | test | raster ;

game        = 'game' IDENT '{' field_init { ',' field_init } '}' ;          (* target, edition, mapper, sram, title *)
use         = 'use' path [ '{' IDENT { ',' IDENT } '}' ] ;                   (* use std.platformer { Body, step } *)
path        = IDENT { '.' IDENT } ;

const       = 'const' IDENT [ ':' type ] '=' expr ;
var         = 'var' IDENT ':' type [ '=' expr ] [ 'saved' ] ;
enum        = 'enum' IDENT '{' IDENT { ',' IDENT } '}' ;
union       = 'union' IDENT '{' variant { ',' variant } '}' ;
variant     = IDENT [ '(' params ')' ] ;
record      = 'record' IDENT '{' params '}' ;
params      = param { ',' param } ;
param       = IDENT ':' type [ '=' expr ] ;
table       = 'table' IDENT ':' type '(' IDENT { ',' IDENT } ')' '{' { row TERM } '}' ;
row         = [ IDENT ':' ] expr { expr } ;
map         = 'map' IDENT { map_opt } 'legend' '{' legend_entry { ',' legend_entry } '}' RAWSTRING ;
map_opt     = 'cell' INT | 'bank' ( 'auto' | INT ) | 'tiles' IDENT ;
legend_entry= CHAR ':' ( IDENT | 'spawn' IDENT [ '(' args ')' ] [ 'in' IDENT ] [ 'on' IDENT ] | 'point' IDENT ) ;

asset       = sprite | tiles | animtiles | picture | font | sfx | song | palette | tilepal ;
sprite      = 'sprite' IDENT size [ 'from' STRING ] '(' IDENT { ',' IDENT } ')' [ anims ] ;
anims       = '{' { IDENT ':' '[' IDENT { ',' IDENT } ']' [ 'every' INT ] TERM } '}' ;
tiles       = 'tiles' IDENT { IDENT } [ 'from' STRING ] ;
animtiles   = 'animtiles' IDENT '(' IDENT { ',' IDENT } ')' 'every' INT ;
picture     = 'picture' IDENT size 'from' STRING ;
font        = 'font' IDENT 'from' STRING ;
sfx         = 'sfx' IDENT { IDENT } ;
song        = 'song' IDENT [ 'from' STRING ] ;
palette     = 'palette' IDENT '(' color { ',' color } ')' ;
tilepal     = 'tilepal' IDENT IDENT { IDENT IDENT } ;                      (* tile kind, palette *)
size        = INT 'x' INT ;                                                 (* lexed as one token: 16x16 *)

fn          = 'fn'   IDENT '(' [ params ] ')' [ '->' type ] block ;
proc        = 'proc' IDENT '(' [ params ] ')' [ '->' type ] block ;
task        = 'task' IDENT '(' [ params ] ')' [ '->' type ] block ;
asm_item    = 'asm' ( 'fn' | 'proc' ) IDENT '(' [ asm_params ] ')' [ '->' type 'in' REG ]
              { effect } '{' 'model' block ASMBLOCK '}' ;
asm_params  = IDENT ':' type 'in' REG { ',' IDENT ':' type 'in' REG } ;
effect      = 'reads' '[' path { ',' path } ']' | 'writes' '[' path { ',' path } ']' | 'cycles' '<=' INT ;

actor       = 'actor' IDENT size [ 'hitbox' size [ 'at' '(' INT ',' INT ')' ] ] [ 'sprite' IDENT ]
              '{' { field TERM } { handler TERM } [ script ] '}' ;
field       = IDENT ':' type [ '=' expr ] ;
pool        = 'pool' IDENT ':' IDENT '[' INT ']' ;
scene       = 'scene' IDENT '{' { field TERM } { handler TERM } [ script ] '}' ;
start       = 'start' IDENT ;
script      = { stmt TERM } ;
handler     = trigger [ 'when' expr ] block ;
trigger     = 'on' 'press' BUTTON | 'on' 'release' BUTTON
            | 'on' 'hit' IDENT [ 'as' IDENT ]
            | 'on' IDENT [ '(' IDENT { ',' IDENT } ')' ]                     (* an event *)
            | 'every' ( INT | 'frame' ) | 'when' expr ;

raster      = 'raster' IDENT '{' { 'lines' INT '..' INT ':' expr TERM } '}' ;  (* IDENT ∈ scx scy wx wy bgp obp0 obp1 lcdc *)

test        = 'test' IDENT STRING [ 'in' IDENT ] block ;                     (* test-only statements: 07-toolchain *)

block       = '{' { stmt TERM } '}' ;
stmt        = 'let' pattern [ ':' type ] '=' expr [ 'else' block ]
            | lvalue assign_op expr
            | 'if' expr block { 'else' 'if' expr block } [ 'else' block ]
            | 'match' expr '{' { arm TERM } '}'
            | 'while' expr block | 'loop' block | 'repeat' expr block
            | 'for' pattern 'in' expr block
            | 'break' | 'continue' | 'return' [ expr ]
            | 'spawn' IDENT [ '(' args ')' ] [ 'in' IDENT ] [ 'else' block ]
            | 'kill' [ expr ] | 'goto' IDENT | 'emit' IDENT [ '(' args ')' ]
            | 'play' IDENT | 'music' ( IDENT | 'stop' )
            | 'text' expr 'at' '(' expr ',' expr ')' [ 'on' layer ]
            | 'say' expr | 'await' wait_expr
            | 'wait' ( expr | 'until' expr | 'press' BUTTON | 'release' BUTTON ) | 'yield'
            | 'race' block 'with' block { 'with' block } [ 'finally' block ]
            | 'par'  block 'with' block { 'with' block } [ 'finally' block ]
            | 'suspend' ( 'others' | IDENT { ',' IDENT } ) block
            | 'cut' [ 'fade' INT ] block
            | 'asm' { effect } '{' 'model' block ASMBLOCK '}'
            | call ;
arm         = pattern [ 'if' expr ] '=>' ( expr | block ) ;
pattern     = '_' | IDENT | IDENT '(' pattern { ',' pattern } ')' | '(' pattern { ',' pattern } ')' | literal ;
assign_op   = '=' | '+=' | '-=' | '*=' | '/=' | '%=' | '&=' | '|=' | '^=' | '<<=' | '>>=' ;
lvalue      = IDENT { '.' IDENT | '[' expr ']' } ;
layer       = 'bg' | 'win' | 'hud' ;
wait_expr   = call | 'say' expr | 'fade' ( 'in' | 'out' ) expr | 'flash' expr expr
            | 'menu' menu_src { menu_opt } | 'dialog' expr [ 'choice' expr ] ;
menu_src    = '[' expr { ',' expr } ']' | 'targets' expr ;
menu_opt    = 'at' '(' expr ',' expr ')' | 'wrap' | 'axis' ( 'horizontal' | 'vertical' )
            | 'disabled' '[' expr { ',' expr } ']' | 'cursor' IDENT | 'start' expr ;

expr        = or_expr [ 'if' expr 'else' expr ] ;                            (* value if cond else other *)
or_expr     = and_expr { 'or' and_expr } ;
and_expr    = not_expr { 'and' not_expr } ;
not_expr    = 'not' not_expr | cmp_expr ;
cmp_expr    = range_expr [ ( '<' | '<=' | '>' | '>=' | '==' | '!=' | 'in' | 'has' ) range_expr | 'is' IDENT ] ;
range_expr  = bit_expr [ ( '..' | '..=' ) bit_expr ] ;
bit_expr    = shift_expr { ( '&' | '^' | '|' ) shift_expr } ;
shift_expr  = add_expr { ( '<<' | '>>' ) add_expr } ;
add_expr    = mul_expr { ( '+' | '-' ) mul_expr } ;
mul_expr    = cast_expr { ( '*' | '/' | '%' ) cast_expr } ;
cast_expr   = unary [ 'as' type ] ;
unary       = ( '-' | '~' ) unary | postfix ;
postfix     = primary { '.' IDENT | '[' expr ']' | '(' [ args ] ')' } ;
primary     = literal | IDENT | 'self' | 'camera' | 'held' | 'pressed' | 'released'
            | '(' expr { ',' expr } ')' | '[' [ expr { ',' expr } ] ']'
            | IDENT '{' field_init { ',' field_init } '}'                     (* record literal *)
            | 'any' '(' expr ',' expr ')' | 'all' '(' expr ',' expr ')' ;     (* `it` bound in the 2nd *)
call        = path '(' [ args ] ')' ;
args        = arg { ',' arg } ;
arg         = [ IDENT '=' ] expr ;
field_init  = IDENT ':' expr ;
literal     = INT | HEX | BIN | FIXED | STRING | CHAR | 'true' | 'false' | 'none' | 'back' ;
type        = 'u8' | 'i8' | 'u16' | 'i16' | 'u32' | 'i32' | 'bool' | 'fx' | 'px' | 'v2' | 'vel2'
            | IDENT [ '?' ]                                                  (* enum, record, union, actor kind; `?` = may be none *)
            | type '[' INT ']' | 'ring' '<' type ',' INT '>' | 'text' | 'map' | 'palette' | 'sfx' | 'song' ;
```

## Notes on the grammar

- **Why `with`, not `|` or `---`:** 01-language ▸ Surface decisions.
- **`if` as an expression** uses `value if cond else other` (Python order), because `cond ? a : b` collided with `?` on optional types and the bake-off agents wrote both forms (inventory: pong/T:56 `? :`, battle.tick:33 `if … else`). One form; the formatter rewrites nothing here because `? :` doesn't parse.
- **`spawn … else`** replaces `== none` checks. A `spawn` used as an expression (`let s = spawn …`) without `else` has type `Kind?` and must be matched or `else`-d before use; D-OPTIONAL-UNCHECKED.
- **`let … else`** (Rust's `let-else`) covers Sokoban's `let (a, b) = history.pop() else return` (inventory: sokoban/T:49).
- **Inline bodies:** `if c { a }` on one line is fine; `if c: a; b` is gone, so the Sokoban ambiguity (`on B: if … : undo(); moves -= 1`, sokoban/T:62) cannot be written.
- **`K.field`** (the single live actor of kind K) is resolved by the type checker: `Ball.pos` is legal only if `Ball` has no pool and at most one live instance is provable (it is spawned outside a loop and never spawned twice without a kill between; otherwise D-KIND-NOT-SINGLETON, remedy: use a pool or a stored reference).
- **Test statements** (`press`, `hold … for`, `tick`, `expect`, `expect within`, `screen`) are legal only inside `test` blocks; they're in [07-toolchain-cli.md](07-toolchain-cli.md) ▸ ldh test.
- **Reserved for edition 2:** `interface`, `impl`, `where`, `static`, `pub`. They lex as keywords now so edition 1 programs never use them as names.
- **Size tokens:** `16x16` is one token (INT `x` INT with no spaces); `a x b` as multiplication needs `*`.

## Things that look like syntax but are library

`platformer.step(...)`, `grid.push(...)`, `tiles_under(...)`, `rand(a, b)`, `sin(t, p)`, `aim(...)`, `save(n)`, `restore(n)`, `has_save(n)`, `link(b)`, `linked()`, `clamp/min/max/abs/sign`, `floor/ceil/round`, `len`, `pool.count/first/any/all`, `ring.push/pop/size/clear`, `camera.x/.y`, `hud top N`, `window`, `clear`, `blit`, `reg.*` are all ordinary calls and fields of the runtime modules ([05-runtime-kernels.md](05-runtime-kernels.md)). Only waiting, spawning, scene changes, events, drawing text, suspension, cuts and raster bands are syntax, because each one changes what the compiler must allocate or schedule.
