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
        /// Anything that the parser does not read yet.
        Unsupported,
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
    let mut parts = tokens(node)
        .skip_while(|token| token.kind() != kinds::IDENT)
        .take_while(|token| {
            let kind = token.kind();
            matches!(kind, kinds::IDENT | kinds::APOSTROPHE | kinds::INTEGER)
        })
        .peekable();
    parts.peek()?;
    Some(parts.map(|token| token.text().to_owned()).collect())
}

/// A constant's name among the node's own tokens. It can start with a digit.
fn constant_name(node: &SyntaxNode) -> String {
    tokens(node)
        .skip(1)
        .filter(|token| token.kind() != kinds::AT)
        .take_while(|token| token.kind() != kinds::OPERATOR)
        .map(|token| token.text().to_owned())
        .collect()
}
