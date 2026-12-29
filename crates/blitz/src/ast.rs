//! Typed views over the syntax tree.
//!
//! Each view wraps one kind of node and names its parts. It holds no data of its own.
//! Every part is optional, because a broken program may lack it.
//!
//! ```
//! use lang198x_blitz::ast::{SourceFile, Statement, View};
//! use lang198x_blitz::{Profile, parse};
//!
//! let found = parse("score.l=10\n", Profile::AMIBLITZ_3_15_0)?;
//! let file = SourceFile::cast(found.tree().root()).expect("the root is a program");
//! let Some(Statement::Assignment(assignment)) = file.statements().next() else { panic!() };
//! let target = assignment.target().expect("it has a target");
//! assert_eq!(target.syntax().text(), "score.l");
//! assert_eq!(assignment.values().next().expect("it has a value").syntax().text(), "10");
//! # Ok::<(), lang198x_blitz::ParseError>(())
//! ```

use lang198x_syntax::{SyntaxKind, SyntaxNode, SyntaxToken};

use crate::kinds;

/// A typed view of a node.
pub trait View: Sized {
    /// Returns the view of `node`, if `node` is of the view's kind.
    fn cast(node: SyntaxNode) -> Option<Self>;

    /// Returns the node that the view wraps.
    fn syntax(&self) -> &SyntaxNode;
}

macro_rules! views {
    ($($(#[$doc:meta])* $name:ident = $kind:ident,)*) => {
        $(
            $(#[$doc])*
            #[derive(Debug, Clone, PartialEq, Eq, Hash)]
            pub struct $name(SyntaxNode);

            impl View for $name {
                fn cast(node: SyntaxNode) -> Option<Self> {
                    (node.kind() == kinds::$kind).then_some(Self(node))
                }

                fn syntax(&self) -> &SyntaxNode {
                    &self.0
                }
            }
        )*
    };
}

macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $($(#[$variant_doc:meta])* $variant:ident,)* }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum $name {
            $($(#[$variant_doc])* $variant($variant),)*
        }

        impl View for $name {
            fn cast(node: SyntaxNode) -> Option<Self> {
                None$(.or_else(|| $variant::cast(node.clone()).map(Self::$variant)))*
            }

            fn syntax(&self) -> &SyntaxNode {
                match self {
                    $(Self::$variant(view) => view.syntax(),)*
                }
            }
        }
    };
}

views! {
    /// A whole program.
    SourceFile = SOURCE_FILE,
    /// `a=1`, or the short form `a+1`, which means `a=a+1`.
    Assignment = ASSIGNMENT,
    /// A variable on its own, such as `x.w`, which makes the variable.
    Declaration = DECLARATION,
    /// `#width=320`
    ConstantDefinition = CONSTANT_DEFINITION,
    /// `DEFTYPE .w x,y`
    DefType = DEFTYPE,
    /// `Dim`, with the arrays or lists that it makes.
    Dim = DIM,
    /// `NEWTYPE` to `End NEWTYPE`.
    NewType = NEWTYPE,
    /// One item of a `NEWTYPE`.
    FieldDefinition = FIELD_DEFINITION,
    /// `If`, with its condition.
    If = IF,
    /// A `Then` on its own, which AmiBlitz 3 ignores.
    Then = THEN,
    /// `Else`
    Else = ELSE,
    /// The end of a block, such as `End If` or `Wend`.
    EndBlock = END_BLOCK,
    /// `While`, with its condition.
    While = WHILE,
    /// `Repeat`
    Repeat = REPEAT,
    /// `Until`, with its condition.
    Until = UNTIL,
    /// `Forever`
    Forever = FOREVER,
    /// `For i=1 To 10 Step 2`
    For = FOR,
    /// `Next`
    Next = NEXT,
    /// `Select`, with its value.
    Select = SELECT,
    /// `Case`, with its value.
    Case = CASE,
    /// `Default`
    Default = DEFAULT,
    /// `SetErr`
    SetErr = SET_ERR,
    /// `SetInt`, with the number of its interrupt.
    SetInt = SET_INT,
    /// A label where it is made, such as `here:`.
    Label = LABEL,
    /// The name of a label where it is used.
    LabelName = LABEL_NAME,
    /// `Goto` or `Gosub`
    Jump = JUMP,
    /// `On x Goto a,b`
    On = ON,
    /// `Return`
    Return = RETURN,
    /// `Restore`
    Restore = RESTORE,
    /// `Pop For` and the like.
    Pop = POP,
    /// The first line of a procedure: `Statement` or `Function`.
    Procedure = PROCEDURE,
    /// The variables in brackets that a procedure is given.
    Parameters = PARAMETERS,
    /// `Statement Return`, `Function Return` or `AsmExit`.
    ProcedureReturn = PROCEDURE_RETURN,
    /// `SHARED`, with the variables that a procedure uses from outside it.
    Shared = SHARED,
    /// `Macro` to `End Macro`.
    MacroDefinition = MACRO_DEFINITION,
    /// `CNIF` or `CSIF`, with its condition.
    ConditionalIf = CNIF,
    /// `CELSE`
    ConditionalElse = CELSE,
    /// `CEND`
    ConditionalEnd = CEND,
    /// `CERR`, with its message.
    CompileError = CERR,
    /// `INCLUDE`, `XINCLUDE`, `IncBin` or `INCDIR`.
    Include = INCLUDE,
    /// `End`, which ends the program.
    End = END,
    /// A command, such as `NPrint a,b`.
    Command = COMMAND,
    /// A statement that the parser does not read yet.
    Unsupported = UNSUPPORTED,
    /// A number or a string.
    Literal = LITERAL,
    /// The use of a constant, such as `#width`.
    Constant = CONSTANT,
    /// A name, with its `*` and its type if it has them.
    Variable = VARIABLE,
    /// A type after a name, such as `.w`.
    TypeName = TYPE_NAME,
    /// An item of an array or a list.
    ArrayItem = ARRAY_ITEM,
    /// An item of a `NEWTYPE`, such as `ship\x`.
    Field = FIELD,
    /// Values in their brackets.
    Arguments = ARGUMENTS,
    /// A function that a library gives, such as `Abs(x)`.
    Function = FUNCTION,
    /// A call of the program's own function, such as `area{w,h}`.
    Call = CALL,
    /// `SizeOf`, with a type or a variable.
    SizeOf = SIZE_OF,
    /// `&name`, the address of a variable.
    AddressOf = ADDRESS_OF,
    /// `?name`, the address of a label.
    LabelAddress = LABEL_ADDRESS,
    /// `(.type)` and the value that it changes the type of.
    Cast = CAST,
    /// `-` or `NOT`, and its value.
    Unary = UNARY,
    /// An operator between two values.
    Binary = BINARY,
    /// An expression in brackets.
    Paren = PAREN,
    /// An instruction of the 68000, such as `MOVE.w d0,(a0)+`.
    Instruction = INSTRUCTION,
    /// `Dc`, `Ds`, `Dcb`, `Even` and the like.
    AssemblyData = ASSEMBLY_DATA,
    /// `GetReg d0,x` or `PutReg d0,x`
    RegisterStatement = REGISTER_STATEMENT,
    /// The size of an instruction or of its operand, such as `.w`.
    Size = SIZE,
    /// A register, such as `d0`.
    Register = REGISTER,
    /// Registers such as `d0-d7/a0-a6`.
    RegisterList = REGISTER_LIST,
    /// `#5`
    Immediate = IMMEDIATE,
    /// An operand that a register points to, such as `(a0)+` or `4(a0,d0.w)`.
    Indirect = INDIRECT,
    /// An operand at an address, such as a label or `$100`.
    Address = ADDRESS,
}

choices! {
    /// One statement.
    Statement {
        /// `a=1`
        Assignment,
        /// `x.w`
        Declaration,
        /// `#width=320`
        ConstantDefinition,
        /// `DEFTYPE`
        DefType,
        /// `Dim`
        Dim,
        /// `NEWTYPE`
        NewType,
        /// `If`, with its condition.
        If,
        /// A `Then` on its own, which AmiBlitz 3 ignores.
        Then,
        /// `Else`
        Else,
        /// The end of a block, such as `End If` or `Wend`.
        EndBlock,
        /// `While`, with its condition.
        While,
        /// `Repeat`
        Repeat,
        /// `Until`, with its condition.
        Until,
        /// `Forever`
        Forever,
        /// `For i=1 To 10 Step 2`
        For,
        /// `Next`
        Next,
        /// `Select`, with its value.
        Select,
        /// `Case`, with its value.
        Case,
        /// `Default`
        Default,
        /// `SetErr`
        SetErr,
        /// `SetInt`, with the number of its interrupt.
        SetInt,
        /// A label where it is made, such as `here:`.
        Label,
        /// `Goto` or `Gosub`
        Jump,
        /// `On x Goto a,b`
        On,
        /// `Return`
        Return,
        /// `Restore`
        Restore,
        /// `Pop For` and the like.
        Pop,
        /// The first line of a procedure: `Statement` or `Function`.
        Procedure,
        /// `Statement Return`, `Function Return` or `AsmExit`.
        ProcedureReturn,
        /// `SHARED`, with the variables that a procedure uses from outside it.
        Shared,
        /// `Macro` to `End Macro`.
        MacroDefinition,
        /// `CNIF` or `CSIF`, with its condition.
        ConditionalIf,
        /// `CELSE`
        ConditionalElse,
        /// `CEND`
        ConditionalEnd,
        /// `CERR`, with its message.
        CompileError,
        /// `INCLUDE`, `XINCLUDE`, `IncBin` or `INCDIR`.
        Include,
        /// `End`, which ends the program.
        End,
        /// A call of the program's own procedure, such as `draw{x,y}`.
        Call,
        /// `NPrint a,b`
        Command,
        /// `MOVE.w d0,(a0)+`
        Instruction,
        /// `Dc.w 1,2`
        AssemblyData,
        /// `GetReg d0,x` or `PutReg d0,x`
        RegisterStatement,
        /// Anything that the parser does not read yet.
        Unsupported,
    }
}

choices! {
    /// What an instruction works on.
    Operand {
        /// `d0`
        Register,
        /// `d0-d7/a0-a6`
        RegisterList,
        /// `#5`
        Immediate,
        /// `(a0)+`
        Indirect,
        /// `label`
        Address,
    }
}

choices! {
    /// Something that gives a value.
    Expression {
        /// A number or a string.
        Literal,
        /// `#width`
        Constant,
        /// `x`
        Variable,
        /// `x(1)`
        ArrayItem,
        /// `ship\x`
        Field,
        /// `Abs(x)`
        Function,
        /// `area{w,h}`
        Call,
        /// `SizeOf.w`
        SizeOf,
        /// `&x`
        AddressOf,
        /// `?name`
        LabelAddress,
        /// `(.w)x`
        Cast,
        /// `-x`
        Unary,
        /// `x+1`
        Binary,
        /// `(x)`
        Paren,
        /// `name`, a label or a constant in assembly.
        LabelName,
    }
}

impl SourceFile {
    /// The program's statements, in order.
    pub fn statements(&self) -> impl Iterator<Item = Statement> + use<> {
        children(&self.0)
    }
}

impl Assignment {
    /// What is given a value.
    #[must_use]
    pub fn target(&self) -> Option<Expression> {
        let mut first: Expression = children(&self.0).next()?;
        // The target of the short form is as far left as it goes.
        while let Expression::Binary(binary) = &first {
            first = binary.left()?;
        }
        Some(first)
    }

    /// Whether this is the short form, such as `a+1`.
    #[must_use]
    pub fn is_short(&self) -> bool {
        !tokens(&self.0).any(|token| token.text() == "=")
    }

    /// The values after the `=`, in order. The short form has the ones after its first
    /// comma here.
    pub fn values(&self) -> impl Iterator<Item = Expression> + use<> {
        children(&self.0).skip(1)
    }
}

impl Declaration {
    /// The variable.
    #[must_use]
    pub fn variable(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl ConstantDefinition {
    /// The constant's name, without its `#`.
    #[must_use]
    pub fn name(&self) -> String {
        constant_name(&self.0)
    }

    /// The constant's value, if it has one.
    #[must_use]
    pub fn value(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl Constant {
    /// The constant's name, without its `#`.
    #[must_use]
    pub fn name(&self) -> String {
        constant_name(&self.0)
    }
}

impl DefType {
    /// The type.
    #[must_use]
    pub fn type_name(&self) -> Option<TypeName> {
        children(&self.0).next()
    }

    /// The variables that get the type. With none, it is the type of later names.
    pub fn variables(&self) -> impl Iterator<Item = Variable> + use<> {
        children(&self.0)
    }
}

impl Dim {
    /// The arrays and lists that it makes.
    pub fn arrays(&self) -> impl Iterator<Item = ArrayItem> + use<> {
        children(&self.0)
    }
}

impl NewType {
    /// The type's name.
    #[must_use]
    pub fn type_name(&self) -> Option<TypeName> {
        children(&self.0).next()
    }

    /// The type's items, in order.
    pub fn fields(&self) -> impl Iterator<Item = FieldDefinition> + use<> {
        children(&self.0)
    }
}

impl FieldDefinition {
    /// The item's name.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        name(&self.0)
    }

    /// The item's type, if it has its own.
    #[must_use]
    pub fn type_name(&self) -> Option<TypeName> {
        children(&self.0).next()
    }

    /// How many there are, for an item such as `name.b[30]`.
    #[must_use]
    pub fn count(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl Variable {
    /// The name, with its `$` but without its `*` and its type.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        name(&self.0)
    }

    /// Whether the name has a `*`, so that it holds an address.
    #[must_use]
    pub fn is_pointer(&self) -> bool {
        tokens(&self.0).any(|token| token.text() == "*")
    }

    /// Whether an `@` follows the name. In AmiBlitz 3, `total@` is not the variable's value
    /// but its place in memory, counted from the address in `a5`.
    #[must_use]
    pub fn is_place(&self) -> bool {
        tokens(&self.0).any(|token| token.kind() == kinds::AT)
    }

    /// The type, if it is written here.
    #[must_use]
    pub fn type_name(&self) -> Option<TypeName> {
        children(&self.0).next()
    }
}

impl TypeName {
    /// The type's name, without its dot.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        name(&self.0)
    }
}

impl ArrayItem {
    /// The array or the list.
    #[must_use]
    pub fn array(&self) -> Option<Variable> {
        children(&self.0).next()
    }

    /// Which item, in brackets.
    #[must_use]
    pub fn arguments(&self) -> Option<Arguments> {
        children(&self.0).next()
    }
}

impl Field {
    /// What the item belongs to. It is `None` after `USEPATH`, as in `\x`.
    #[must_use]
    pub fn owner(&self) -> Option<Expression> {
        let first = self.0.children().next()?;
        first.into_node().and_then(Expression::cast)
    }

    /// The item's name.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        name(&self.0)
    }
}

impl Arguments {
    /// The values, in order.
    pub fn values(&self) -> impl Iterator<Item = Expression> + use<> {
        children(&self.0)
    }
}

impl Function {
    /// The word, such as `Abs`.
    #[must_use]
    pub fn name(&self) -> Option<SyntaxToken> {
        tokens(&self.0).next()
    }

    /// The values that it is given, if it has brackets.
    #[must_use]
    pub fn arguments(&self) -> Option<Arguments> {
        children(&self.0).next()
    }
}

impl Command {
    /// The command's word, such as `NPrint`.
    #[must_use]
    pub fn name(&self) -> Option<SyntaxToken> {
        tokens(&self.0).next()
    }

    /// The type after the word, as in `Poke.w` or `Data$`.
    #[must_use]
    pub fn type_name(&self) -> Option<TypeName> {
        children(&self.0).next()
    }

    /// The kind of object that `Free` or `Use` names, such as `Bank`.
    #[must_use]
    pub fn object(&self) -> Option<SyntaxToken> {
        tokens(&self.0)
            .filter(|token| token.kind() == kinds::WORD)
            .nth(1)
    }

    /// The values, in order. For `Read`, `Exchange` and `MaxLen` the variables are here
    /// too.
    pub fn values(&self) -> impl Iterator<Item = Expression> + use<> {
        children(&self.0)
    }
}

impl If {
    /// The condition.
    #[must_use]
    pub fn condition(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl While {
    /// The condition.
    #[must_use]
    pub fn condition(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl Until {
    /// The condition.
    #[must_use]
    pub fn condition(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl ConditionalIf {
    /// The condition.
    #[must_use]
    pub fn condition(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl Select {
    /// The value that each `Case` is compared with.
    #[must_use]
    pub fn value(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl Case {
    /// The value.
    #[must_use]
    pub fn value(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl For {
    /// The variable that counts. `For 1 To 3` has none.
    #[must_use]
    pub fn variable(&self) -> Option<Expression> {
        self.value(0)
    }

    /// The first value.
    #[must_use]
    pub fn from(&self) -> Option<Expression> {
        self.value(1)
    }

    /// The last value.
    #[must_use]
    pub fn to(&self) -> Option<Expression> {
        self.value(2)
    }

    /// The value after `Step`, if it has one.
    #[must_use]
    pub fn step(&self) -> Option<Expression> {
        self.value(3)
    }

    fn value(&self, place: usize) -> Option<Expression> {
        let has_variable = tokens(&self.0).any(|token| token.text() == "=");
        let place = place.checked_sub(usize::from(!has_variable))?;
        children(&self.0).nth(place)
    }
}

impl Next {
    /// The variables of the loops that it ends. With none, it ends the last one.
    pub fn variables(&self) -> impl Iterator<Item = Expression> + use<> {
        children(&self.0)
    }
}

impl Label {
    /// The label's name, without its dot, its apostrophe and its colon.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        label_name(&self.0)
    }

    /// Whether it has an apostrophe, so that it belongs to the last full label.
    #[must_use]
    pub fn is_local(&self) -> bool {
        tokens(&self.0).any(|token| token.kind() == kinds::APOSTROPHE)
    }
}

impl Instruction {
    /// Its name, such as `MOVE`.
    #[must_use]
    pub fn name(&self) -> Option<SyntaxToken> {
        tokens(&self.0).next()
    }

    /// Its size, if it has one.
    #[must_use]
    pub fn size(&self) -> Option<Size> {
        children(&self.0).next()
    }

    /// What it works on: none, one or two.
    pub fn operands(&self) -> impl Iterator<Item = Operand> + use<> {
        children(&self.0)
    }
}

impl AssemblyData {
    /// `Dc`, `Ds`, `Dcb`, `Even` and the like.
    #[must_use]
    pub fn name(&self) -> Option<SyntaxToken> {
        tokens(&self.0).next()
    }

    /// The size of each value, if it has one.
    #[must_use]
    pub fn size(&self) -> Option<Size> {
        children(&self.0).next()
    }

    /// Its values.
    pub fn values(&self) -> impl Iterator<Item = Expression> + use<> {
        children(&self.0)
    }
}

impl RegisterStatement {
    /// `GetReg` or `PutReg`.
    #[must_use]
    pub fn name(&self) -> Option<SyntaxToken> {
        tokens(&self.0).next()
    }

    /// The register.
    #[must_use]
    pub fn register(&self) -> Option<Register> {
        children(&self.0).next()
    }

    /// The value that the register gets, or the variable that gets the register's value.
    #[must_use]
    pub fn value(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl Size {
    /// Its letter, as the program has it.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        name(&self.0)
    }
}

impl Register {
    /// Its name, as the program has it.
    #[must_use]
    pub fn name(&self) -> Option<SyntaxToken> {
        tokens(&self.0).next()
    }
}

impl RegisterList {
    /// Each register that it names. `d0-d2` names two.
    pub fn registers(&self) -> impl Iterator<Item = Register> + use<> {
        children(&self.0)
    }
}

impl Immediate {
    /// The value after `#`.
    #[must_use]
    pub fn value(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl Indirect {
    /// The value before the brackets, as in `4(a0)`.
    #[must_use]
    pub fn offset(&self) -> Option<Expression> {
        children(&self.0).next()
    }

    /// The registers in the brackets: the base, then the index if there is one.
    pub fn registers(&self) -> impl Iterator<Item = Register> + use<> {
        children(&self.0)
    }
}

impl Address {
    /// The label or the number.
    #[must_use]
    pub fn value(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl LabelName {
    /// The label's name, without its apostrophe.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        label_name(&self.0)
    }
}

impl Jump {
    /// Whether this is a `Gosub`, which comes back.
    #[must_use]
    pub fn is_gosub(&self) -> bool {
        tokens(&self.0).any(|token| token.text() == "Gosub")
    }

    /// Where it goes.
    #[must_use]
    pub fn label(&self) -> Option<LabelName> {
        children(&self.0).next()
    }
}

impl On {
    /// The value that chooses a label.
    #[must_use]
    pub fn value(&self) -> Option<Expression> {
        children(&self.0).next()
    }

    /// The labels, in order.
    pub fn labels(&self) -> impl Iterator<Item = LabelName> + use<> {
        children(&self.0)
    }
}

impl Restore {
    /// Where the data is, if it says.
    #[must_use]
    pub fn label(&self) -> Option<LabelName> {
        children(&self.0).next()
    }
}

impl Procedure {
    /// The procedure's name.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        // `FAST` can come before the name.
        name_among(tokens(&self.0).filter(|token| token.text() != "FAST"))
    }

    /// Whether this is a `Function`, which gives a value.
    #[must_use]
    pub fn is_function(&self) -> bool {
        tokens(&self.0).any(|token| token.text() == "Function")
    }

    /// The type of what a `Function` gives, if it is written with a dot.
    #[must_use]
    pub fn type_name(&self) -> Option<TypeName> {
        children(&self.0).next()
    }

    /// The variables that it is given.
    pub fn parameters(&self) -> impl Iterator<Item = Variable> + use<> {
        let list: Option<Parameters> = children(&self.0).next();
        list.into_iter().flat_map(|list| children(&list.0))
    }
}

impl ProcedureReturn {
    /// What a `Function Return` gives.
    #[must_use]
    pub fn value(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl MacroDefinition {
    /// The macro's name.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        tokens(&self.0).nth(1).map(|token| token.text().to_owned())
    }
}

impl Include {
    /// The name of the file, without its quotes. `INCDIR` can have none.
    #[must_use]
    pub fn path(&self) -> Option<String> {
        let literal: Literal = children(&self.0).next()?;
        Some(literal.0.text().trim_matches('"').to_owned())
    }
}

impl Call {
    /// The function's name.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        name(&self.0)
    }

    /// The values that it is given.
    #[must_use]
    pub fn arguments(&self) -> Option<Arguments> {
        children(&self.0).next()
    }
}

impl Cast {
    /// The type.
    #[must_use]
    pub fn type_name(&self) -> Option<TypeName> {
        children(&self.0).next()
    }

    /// The value that gets the type.
    #[must_use]
    pub fn value(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl Unary {
    /// `-` or `NOT`.
    #[must_use]
    pub fn operator(&self) -> Option<SyntaxToken> {
        tokens(&self.0).next()
    }

    /// The value that it changes.
    #[must_use]
    pub fn value(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

impl Binary {
    /// The value before the operator.
    #[must_use]
    pub fn left(&self) -> Option<Expression> {
        children(&self.0).next()
    }

    /// The operator, without any space inside it.
    #[must_use]
    pub fn operator(&self) -> String {
        tokens(&self.0)
            .filter(|token| matches!(token.kind(), kinds::OPERATOR | kinds::WORD))
            .map(|token| token.text().to_owned())
            .collect()
    }

    /// The value after the operator.
    #[must_use]
    pub fn right(&self) -> Option<Expression> {
        children(&self.0).nth(1)
    }
}

impl Paren {
    /// What is in the brackets.
    #[must_use]
    pub fn inside(&self) -> Option<Expression> {
        children(&self.0).next()
    }
}

/// Every child of the node that `T` views, in order.
fn children<T: View>(node: &SyntaxNode) -> impl Iterator<Item = T> + use<T> {
    node.children()
        .filter_map(|child| child.into_node())
        .filter_map(T::cast)
}

/// The node's own tokens, in order, without spaces.
fn tokens(node: &SyntaxNode) -> impl Iterator<Item = SyntaxToken> + use<> {
    node.children()
        .filter_map(|child| child.into_token())
        .filter(|token| token.kind() != SyntaxKind::WHITESPACE)
}

/// The name among the node's own tokens. It can have apostrophes in it.
fn name(node: &SyntaxNode) -> Option<String> {
    name_among(tokens(node))
}

fn name_among(tokens: impl Iterator<Item = SyntaxToken>) -> Option<String> {
    let mut parts = tokens
        .skip_while(|token| token.kind() != kinds::IDENT)
        .take_while(|token| {
            let kind = token.kind();
            matches!(
                kind,
                kinds::IDENT | kinds::APOSTROPHE | kinds::QUESTION | kinds::INTEGER
            )
        })
        .peekable();
    parts.peek()?;
    Some(parts.map(|token| token.text().to_owned()).collect())
}

/// A label's name among the node's own tokens. It can be a number.
fn label_name(node: &SyntaxNode) -> Option<String> {
    let mut parts = tokens(node)
        .skip_while(|token| !matches!(token.kind(), kinds::IDENT | kinds::INTEGER))
        .take_while(|token| token.kind() != kinds::COLON)
        .peekable();
    parts.peek()?;
    Some(parts.map(|token| token.text().to_owned()).collect())
}

/// A constant's name among the node's own tokens. It can start with a digit. `width equ 320`
/// makes one without a `#`.
fn constant_name(node: &SyntaxNode) -> String {
    let mut parts = tokens(node).peekable();
    let has_hash = parts.next_if(|token| token.kind() == kinds::HASH).is_some();
    let count = if has_hash { usize::MAX } else { 1 };
    parts
        .take(count)
        .filter(|token| token.kind() != kinds::AT)
        .take_while(|token| token.kind() != kinds::OPERATOR)
        .map(|token| token.text().to_owned())
        .collect()
}
