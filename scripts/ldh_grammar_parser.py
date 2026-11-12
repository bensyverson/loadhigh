"""Building the Lark parser for ldh.lark, with the newline rule as its postlexer, and the
build-time checks of the grammar (strict mode, the resolved conflicts).
"""

import logging
import re

from ldh_grammar_newline import NewlineState, terminate
from ldh_grammar_words import GRAMMAR_PATH, Tok


def _grammar(grammar_text):
    if grammar_text is not None:
        return grammar_text
    with open(GRAMMAR_PATH, encoding="utf-8") as f:
        return f.read()


def build_parser(grammar_text=None, debug=False, strict=False):
    """Build the Lark LALR parser (ldh.lark by default) with the newline-rule
    postlexer. `strict=True` makes Lark raise GrammarError on any conflict."""
    from lark import Lark, Token
    from lark.lark import PostLex

    class LdhPostLexer(PostLex):
        # IDENT in every state makes keywords whole words: a word is lexed whole and only
        # then read as a keyword the state accepts (Lark folds a keyword literal into IDENT
        # when both are in a state), so `variable` is never `var` `iable` (rulings ▸
        # Twenty-third round 1).
        # DOT in every state lets the postlexer retag a `.` as LDOT where an implicit
        # member, not a field access, may start.
        always_accept = ("_NL", "SEMI", "IDENT", "DOT")

        def process(self, stream):
            # Streaming on purpose: the contextual lexer must not run ahead of the parser.
            # The last few tokens handed to the parser are kept for check_code's diagnostics,
            # and all of them in `history`, for the one that must look back past a branch's
            # condition (_in_arms_if_branch).
            # A resumed parse (check_code's retry) calls this again mid-file: the newline
            # rule goes on, its state kept, from the token fed in place of the keyword.
            resume, self.resume = getattr(self, "resume", None), None
            if resume is None:
                self.recent, self.history, self.state = [], [], NewlineState()
                self.state.text = getattr(self, "text", None)
            else:
                self.state.prev = resume
            toks = (Tok(t.type, str(t), t.line, t.column, t.end_pos, t.start_pos) for t in stream)
            for t in terminate(toks, self.state):
                self.recent = self.recent[-2:] + [t]
                self.history.append(t)
                # Offsets too, so a tree's nodes know their text (ldh_grammar_coalesce).
                yield Token(t.type, t.value, line=t.line, column=t.column,
                            start_pos=t.start, end_pos=t.end)

    class LdhLark(Lark):
        # The postlexer's one look ahead reads the source text (PART_WORD), which Lark
        # does not hand a postlexer, so every parse gives it the text first.
        # A file parses from `start`; a template hole's text from `expr` (check_holes).
        def parse(self, text, start="start", on_error=None):
            self.options.postlex.text = text
            return super().parse(text, start=start, on_error=on_error)

    text = _grammar(grammar_text)
    # A toy grammar (the conflict tests') may have no `expr`.
    starts = ["start", "expr"] if re.search(r"^\??expr\s*:", text, re.M) else ["start"]
    return LdhLark(text, parser="lalr", lexer="contextual", start=starts,
                   postlex=LdhPostLexer(), debug=debug, strict=strict, propagate_positions=True)


def strict_error(grammar_text=None):
    """Build with strict=True; return None, or Lark's message naming the first problem.

    Strict mode checks two stages: the LALR tables (GrammarError on any
    conflict) and then the lexer (LexError on two terminals that can match the
    same text, a check that needs the `interegular` package, declared above).
    """
    from lark.exceptions import GrammarError, LexError

    try:
        build_parser(grammar_text, strict=True)
    except (GrammarError, LexError) as e:
        return str(e)
    return None


def collect_conflicts(grammar_text=None):
    """Capture Lark's shift/reduce resolutions while a debug parser is built.

    Lark must be imported *before* the logger's level is raised: `import lark`
    sets the 'lark' logger to CRITICAL, which once silenced this function on its
    first call in a fresh process (the CLI printed 0 while strict mode found 79).
    """
    import lark  # noqa: F401  (import-time side effect on the logger, see above)

    records = []

    class H(logging.Handler):
        def emit(self, record):
            msg = record.getMessage()
            if "conflict" in msg.lower():
                records.append(msg)

    logger = logging.getLogger("lark")
    h = H()
    logger.addHandler(h)
    old = logger.level
    logger.setLevel(logging.DEBUG)
    try:
        build_parser(grammar_text, debug=True)
    finally:
        logger.setLevel(old)
        logger.removeHandler(h)
    return records
