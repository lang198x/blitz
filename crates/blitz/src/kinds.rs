//! The kinds of tokens and nodes in a Blitz program.
//!
//! Whitespace, newlines and comments use the kinds that every Lang198x language
//! shares, from [`SyntaxKind`]. Everything else is numbered here.

use lang198x_syntax::SyntaxKind;

const fn kind(offset: u16) -> SyntaxKind {
    match SyntaxKind::language(SyntaxKind::FIRST_LANGUAGE + offset) {
        Some(kind) => kind,
        None => panic!("language kinds start at SyntaxKind::FIRST_LANGUAGE"),
    }
}

/// Declares each kind as a constant, numbered in order, and the table of their names,
/// so that a kind and its name cannot drift apart.
macro_rules! kinds {
    ($($(#[$doc:meta])* $name:ident,)*) => {
        kinds!(@number 0u16; $($(#[$doc])* $name,)*);

        const NAMES: &[&str] = &[$(stringify!($name),)*];
    };
    (@number $n:expr; $(#[$doc:meta])* $name:ident, $($rest:tt)*) => {
        $(#[$doc])*
        pub const $name: SyntaxKind = kind($n);
        kinds!(@number $n + 1; $($rest)*);
    };
    (@number $n:expr;) => {};
}

kinds! {
    /// A word that this version of Blitz knows, such as `NPrint`, `AND` or `MOVE`.
    WORD,
    /// A name that the program chose, with the `$` of a string, such as `name$`.
    IDENT,
    /// A whole number, such as `42`, `$2A` or `%101010`.
    INTEGER,
    /// A number with a decimal point or an exponent.
    DECIMAL,
    /// A string with its quotes.
    STRING,
    /// A string that its line ends before its closing quote.
    UNTERMINATED_STRING,
    /// An operator made of symbols, such as `+`, `<>` or `<<`.
    OPERATOR,
    /// `` ` `` and what follows it, which stands for a value given to a macro.
    MACRO_PARAMETER,
    /// `:`, between statements, or after a label.
    COLON,
    /// `,`
    COMMA,
    /// `.`, before a type or a label.
    DOT,
    /// `#`, before a constant or a value in assembly.
    HASH,
    /// `$`, where no digits or name go with it.
    DOLLAR,
    /// `!`, before the name of a macro.
    BANG,
    /// `@`, before a variable or a character.
    AT,
    /// `?`, before a label whose address is wanted.
    QUESTION,
    /// `'`, before a label that belongs to the last full one.
    APOSTROPHE,
    /// `\`, before an item of a `NEWTYPE`.
    BACKSLASH,
    /// `(`
    L_PAREN,
    /// `)`
    R_PAREN,
    /// `[`
    L_BRACK,
    /// `]`
    R_BRACK,
    /// `{`
    L_BRACE,
    /// `}`
    R_BRACE,
    /// `@@`, which joins the next line to this one. The rest of its own line is ignored.
    CONTINUATION,
    /// A character that has none of these meanings.
    UNKNOWN,
    /// A whole program.
    SOURCE_FILE,
    /// `a=1` or `Let a=1`, or the short form `a+1`, which means `a=a+1`. The short form
    /// holds one expression, and no `=` of its own.
    ASSIGNMENT,
    /// A variable on its own, such as `x.w` or `Let x.w`, which makes the variable.
    DECLARATION,
    /// `#width=320`
    CONSTANT_DEFINITION,
    /// `DEFTYPE .w x,y`, or `DEFTYPE .w` to choose the type of later names.
    DEFTYPE,
    /// `Dim`, with the arrays or lists that it makes.
    DIM,
    /// `NEWTYPE` to `End NEWTYPE`.
    NEWTYPE,
    /// One item of a `NEWTYPE`, such as `x.w` or `name.b[30]`.
    FIELD_DEFINITION,
    /// `If`, with its condition, and its `Then` if it has one.
    IF,
    /// A `Then` on its own, which AmiBlitz 3 ignores.
    THEN,
    /// `Else`
    ELSE,
    /// The end of a block: `End If`, `EndIf`, `Wend`, `End Select` and so on.
    END_BLOCK,
    /// `While`, with its condition.
    WHILE,
    /// `Repeat`
    REPEAT,
    /// `Until`, with its condition.
    UNTIL,
    /// `Forever`
    FOREVER,
    /// `For i=1 To 10 Step 2`
    FOR,
    /// `Next`, with the variables of the loops that it ends if it names them.
    NEXT,
    /// `Select`, with its value.
    SELECT,
    /// `Case`, with its value.
    CASE,
    /// `Default`
    DEFAULT,
    /// `SetErr`
    SET_ERR,
    /// `SetInt`, with the number of its interrupt.
    SET_INT,
    /// A label where it is made, such as `here:`, `.here` or `'here`, with its colon.
    LABEL,
    /// The name of a label where it is used.
    LABEL_NAME,
    /// `Goto` or `Gosub`, with its label.
    JUMP,
    /// `On x Goto a,b` or `On x Gosub a,b`
    ON,
    /// `Return`
    RETURN,
    /// `Restore`, with its label if it has one.
    RESTORE,
    /// `Pop For` and the like.
    POP,
    /// The first line of a procedure: `Statement` or `Function`, its name and its values.
    PROCEDURE,
    /// The variables in brackets that a procedure is given.
    PARAMETERS,
    /// `Statement Return`, `Function Return` with its value, or `AsmExit`.
    PROCEDURE_RETURN,
    /// `SHARED`, with the variables that a procedure uses from outside it.
    SHARED,
    /// `Macro` to `End Macro`, with its body as words. `Object` too.
    MACRO_DEFINITION,
    /// `CNIF` or `CSIF`, with its condition.
    CNIF,
    /// `CELSE`
    CELSE,
    /// `CEND`
    CEND,
    /// `CERR`, with its message.
    CERR,
    /// `INCLUDE`, `XINCLUDE`, `IncBin` or `INCDIR`, with the name of a file.
    INCLUDE,
    /// `End`, which ends the program.
    END,
    /// A command, such as `NPrint a,b`, with its values.
    COMMAND,
    /// A statement that the parser does not read yet.
    UNSUPPORTED,
    /// A number or a string.
    LITERAL,
    /// The use of a constant, such as `#width`.
    CONSTANT,
    /// A name, with its `*` and its type if it has them.
    VARIABLE,
    /// `.w`, or the name of a `NEWTYPE` after its dot.
    TYPE_NAME,
    /// An item of an array, such as `a(1)`, or of a list, such as `a()`.
    ARRAY_ITEM,
    /// An item of a `NEWTYPE`, such as `ship\x` or `ship\shots[2]`. After `USEPATH` it
    /// can start with the `\`.
    FIELD,
    /// Values in their brackets.
    ARGUMENTS,
    /// A function that a library gives, such as `Abs(x)`, or a value such as `Pi`.
    FUNCTION,
    /// A call of the program's own function, such as `area{w,h}`.
    CALL,
    /// `SizeOf`, with a type or a variable.
    SIZE_OF,
    /// `&name`, the address of a variable.
    ADDRESS_OF,
    /// `?name`, the address of a label.
    LABEL_ADDRESS,
    /// `(.type)` and the value that it changes the type of.
    CAST,
    /// `-` or `NOT`, and its value.
    UNARY,
    /// An operator between two values.
    BINARY,
    /// An expression in brackets.
    PAREN,
    /// An instruction of the 68000, such as `MOVE.w d0,(a0)+`, with its operands.
    INSTRUCTION,
    /// `Dc`, `Ds`, `Dcb`, `Even` and the like, which put data in the program. `BSS` and
    /// `Chip` too, which say where AmiBlitz 3 puts it.
    ASSEMBLY_DATA,
    /// `GetReg d0,x` or `PutReg d0,x`, which moves a value between Blitz and a register.
    REGISTER_STATEMENT,
    /// The size of an instruction or of its operand, such as `.w`.
    SIZE,
    /// A register, such as `d0`, `sp` or `pc`.
    REGISTER,
    /// Registers such as `d0-d7/a0-a6`.
    REGISTER_LIST,
    /// `#5`, a value that is in the instruction itself.
    IMMEDIATE,
    /// An operand that a register points to, such as `(a0)+` or `4(a0,d0.w)`.
    INDIRECT,
    /// An operand at an address, such as a label or `$100`.
    ADDRESS,
}

/// Returns the name of a kind, such as `"WORD"`, or `None` for a number that is not a
/// Blitz kind.
#[must_use]
pub fn name(kind: SyntaxKind) -> Option<&'static str> {
    if let Some(name) = kind.shared_name() {
        return Some(name);
    }
    let index = kind.get().checked_sub(SyntaxKind::FIRST_LANGUAGE)?;
    NAMES.get(usize::from(index)).copied()
}
