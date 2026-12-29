//! Assembly, constants, numbers and paths.

use lang198x_blitz::ast::{Expression, Operand, SourceFile, Statement, View};
use lang198x_blitz::{Profile, parse};
use lang198x_syntax::DiagnosticKind::{self, Invalid, Unknown};

const AB3: Profile = Profile::AMIBLITZ_3_15_0;
const BB2: Profile = Profile::BLITZ_BASIC_2_10;

/// What is said of a program, with the text at each place.
fn found(source: &str, profile: Profile) -> Vec<(DiagnosticKind, String, String)> {
    let result = parse(source, profile).expect("a tree");
    assert_eq!(result.tree().text(), source);
    let show = result.diagnostics().iter().map(|one| {
        let range = one.range();
        let text = &source[range.start().get() as usize..range.end().get() as usize];
        (one.kind(), text.to_owned(), one.message().to_owned())
    });
    show.collect()
}

fn kinds(source: &str, profile: Profile) -> Vec<DiagnosticKind> {
    let found = found(source, profile);
    found.into_iter().map(|(kind, _, _)| kind).collect()
}

fn accepts(profile: Profile, sources: &[&str]) {
    for source in sources {
        assert_eq!(found(source, profile), [], "{source}");
    }
}

fn refuses(profile: Profile, sources: &[&str]) {
    for source in sources {
        assert_eq!(kinds(source, profile), [Invalid], "{source}");
    }
}

fn both_accept(sources: &[&str]) {
    accepts(AB3, sources);
    accepts(BB2, sources);
}

fn both_refuse(sources: &[&str]) {
    refuses(AB3, sources);
    refuses(BB2, sources);
}

fn both_say(source: &str, text: &str, message: &str) {
    for profile in [AB3, BB2] {
        let expected = [(Invalid, text.to_owned(), message.to_owned())];
        assert_eq!(found(source, profile), expected, "{source}");
    }
}

#[test]
fn instructions_take_their_operands() {
    both_accept(&[
        "NOP",
        "MOVE.l d0,a1",
        "MOVE.w (a0)+,-(a1)",
        "MOVE.b 4(a0,d1.w),d0",
        "MOVE.w #5,$100",
        "MOVEQ #-1,d0",
        "ADDQ.l #8,a0",
        "MOVEM.l d0-d7/a0-a6,-(a7)",
        "MOVEM.l (a7)+,d0-d7/a0-a6",
        "MOVE usp,a0",
        "MOVE a0,usp",
        "MOVE.w sr,d0",
        "ANDI.b #1,ccr",
        "ASL.w #2,d0",
        "ASL (a0)",
        "BTST #3,(a0)",
        "TRAP #4",
        "x:\nLEA x(pc),a0\nBRA x\nDBRA d0,x\nJSR x\nJMP (a0)",
        "x:\nMOVE.b x(pc,d0.w),d1",
        "CMPM.b (a0)+,(a1)+",
        "ABCD -(a0),-(a1)",
        "LINK a5,#-8",
        "EXG d0,a0",
    ]);
}

#[test]
fn an_instruction_refuses_other_operands() {
    let message = "this instruction does not take these operands";
    both_say("MOVE.l d0,#5", "MOVE.l d0,#5", message);
    both_say("NOP d0", "NOP d0", message);
    both_say("LEA d0,a0", "LEA d0,a0", message);
    both_say("ASL d0", "ASL d0", message);
    let message = "this instruction does not take this size";
    both_say("MOVEQ.b #1,d0", ".b", message);
    both_say("LEA.w (a0),a1", ".w", message);
    both_refuse(&[
        "ADD (a0),(a1)",
        "ABCD d0,-(a0)",
        "ANDI.w #1,ccr",
        "ANDI.b #1,sr",
        "BTST.l #1,(a0)",
        "MOVE usp,d0",
        "MOVE sr,ccr",
        "MOVEM.l d0,d1",
        "SWAP a0",
    ]);
}

#[test]
fn numbers_fit_the_instruction() {
    both_say("ADDQ #9,d0", "#9", "this must be from 1 to 8");
    both_say("MOVEQ #200,d0", "#200", "this must be from -128 to 127");
    both_say("TRAP #16", "#16", "this must be from 0 to 15");
    let message = "this must be from -32768 to 32767";
    both_say("MOVE 40000(a0),d0", "40000(a0)", message);
    let message = "this must be from -128 to 127";
    both_say("MOVE 200(a0,d0),d1", "200(a0,d0)", message);
    both_say("BRA 100", "100", "this instruction needs a label");
    // The value of a constant is not worked out.
    both_accept(&["#a=9\nADDQ #a,d0"]);
}

#[test]
fn a_mistake_in_an_operand_is_at_its_place() {
    both_say(
        "MOVE (d0),d1",
        "d0",
        "a register from a0 to a7 is needed here",
    );
    both_say("MOVE (a0,d1", ",", "a closing bracket is missing");
    both_say("MOVEM.l d0-5,(a0)", "5", "a register is missing");
    both_say("MOVE.q d0,d1", "q", "this is not a size");
    both_say("MOVE 4(a0,5),d0", "5", "a register is missing");
    both_refuse(&[
        "MOVE d0,",
        "MOVE #,d0",
        "MOVE.w d0,d1,d2",
        "Dc.b 1,",
        "Dcb.b 5",
    ]);
}

#[test]
fn some_assembly_is_only_in_amiblitz() {
    let sources = [
        "MULS.l d0,d1",
        "BRA.s x\nx:",
        "MOVE 4(a0,d0.w*2),d1",
        "Dc.s 1.5",
        "MOVE.l x@(a5),d0\nx.l=5",
        "NEWTYPE .t\nx.w\ny.w[2]\nEnd NEWTYPE\nMOVE.w .t\\x(a0),.t\\y[1](a1)",
        "x:\n'1:\nBRA '1\n'32bit:\nBRA '32bit",
    ];
    accepts(AB3, &sources);
    for source in &sources[..5] {
        assert!(kinds(source, BB2).contains(&Invalid), "{source}");
    }
    // Two instructions have other names in AmiBlitz 3.
    accepts(BB2, &["TAS d0", "MOVEP d0,4(a0)"]);
    accepts(AB3, &["BSS", "Chip"]);
}

#[test]
fn a_variable_has_a_place_in_amiblitz() {
    accepts(
        AB3,
        &[
            "x$=\"a\"\nNPrint x@",
            "Dim x.l(4)\nMOVE.l x@+4(a5),d0",
            "*x.l=5\nMOVE.l x@(a5),d0",
            "Statement go{}\nSHARED x\nMOVE.l x@(a5),d0\nEnd Statement",
        ],
    );
    let message = "the main program has no variable x";
    for source in [
        "x:\nMOVE.l x@(a5),d0",
        "Statement go{}\nx.l=5\nMOVE.l x@(a5),d0\nEnd Statement",
    ] {
        let expected = [(Invalid, "x".to_owned(), message.to_owned())];
        assert_eq!(found(source, AB3), expected, "{source}");
    }
    assert_eq!(
        kinds("INCLUDE \"a\"\nNPrint x@", AB3).last(),
        Some(&Unknown)
    );
    refuses(AB3, &["x$=\"a\"\nNPrint x$@"]);
    // The `#` hides the word, so this is only a name.
    let source = "NEWTYPE .t\nx.w\nEnd NEWTYPE\nMOVE.l #SizeOf.t,d0";
    assert_eq!(kinds(source, AB3), [Invalid]);
}

#[test]
fn a_size_can_touch_what_follows() {
    both_accept(&["MOVE.ld0,a1", "MOVE.b(a0),d0"]);
}

#[test]
fn data_and_registers_have_statements() {
    both_accept(&[
        "Dc.b \"hello\",0",
        "Dc.w 1,2\nDc.l 3\nDc 4",
        "Ds.l 10\nEven",
        "Dcb.b 5,0",
        "GetReg d0,a+1",
        "PutReg d0,a.l",
        "SysJsr $8000",
    ]);
    both_say(
        "GetReg 5,a",
        "5",
        "a register from d0 to d7 or a0 to a7 is needed here",
    );
    both_say("SysJsr 70000", "70000", "this must be from 0 to 65535");
}

#[test]
fn names_in_assembly_are_labels() {
    // Nothing says whether another file has it.
    for profile in [AB3, BB2] {
        assert_eq!(kinds("JSR there", profile), [Invalid]);
        assert_eq!(
            kinds("INCLUDE \"x\"\nJSR there", profile).last(),
            Some(&Unknown)
        );
    }
    both_accept(&["#n=5\nMOVE #n,d0", "MOVE x,d0\nx:\nDc 1"]);
}

#[test]
fn assembly_has_views() {
    let source = "MOVEM.l d0-d2/a0,-(a7)\nMOVE #5,4(a0,d1.w)\nBRA.w x\nx:Dc.b 1,2\nGetReg d3,a+1\n";
    let result = parse(source, AB3).expect("a tree");
    let file = SourceFile::cast(result.tree().root()).expect("a program");
    let all: Vec<_> = file.statements().collect();
    let [
        Statement::Instruction(movem),
        Statement::Instruction(mov),
        Statement::Instruction(bra),
        Statement::Label(_),
        Statement::AssemblyData(data),
        Statement::RegisterStatement(get),
    ] = &all[..]
    else {
        panic!("{all:?}")
    };
    assert_eq!(movem.name().expect("a name").text(), "MOVEM");
    assert_eq!(
        movem.size().and_then(|size| size.name()).as_deref(),
        Some("l")
    );
    let operands: Vec<_> = movem.operands().collect();
    let [Operand::RegisterList(list), Operand::Indirect(to)] = &operands[..] else {
        panic!("{operands:?}")
    };
    let names = list
        .registers()
        .map(|one| one.name().expect("a name").text().to_owned());
    assert_eq!(names.collect::<Vec<_>>(), ["d0", "d2", "a0"]);
    assert_eq!((to.offset(), to.registers().count()), (None, 1));

    let operands: Vec<_> = mov.operands().collect();
    let [Operand::Immediate(five), Operand::Indirect(to)] = &operands[..] else {
        panic!("{operands:?}")
    };
    assert_eq!(five.value().expect("a value").syntax().text(), "5");
    assert_eq!(to.offset().expect("a value").syntax().text(), "4");
    assert_eq!(to.registers().count(), 2);

    let Some(Operand::Address(to)) = bra.operands().next() else {
        panic!("{bra:?}")
    };
    assert!(matches!(to.value(), Some(Expression::LabelName(_))));

    assert_eq!(data.name().expect("a name").text(), "Dc");
    assert_eq!(
        data.size().and_then(|size| size.name()).as_deref(),
        Some("b")
    );
    assert_eq!(data.values().count(), 2);
    assert_eq!(get.name().expect("a name").text(), "GetReg");
    let register = get
        .register()
        .and_then(|one| one.name())
        .expect("a register");
    assert_eq!(register.text(), "d3");
    assert_eq!(get.value().expect("a value").syntax().text(), "a+1");
}

#[test]
fn equ_and_set_make_a_constant_in_amiblitz() {
    accepts(
        AB3,
        &[
            "width equ 320\nNPrint #width",
            "a SET 1\na SET 2\nNPrint #a",
        ],
    );
    refuses(BB2, &["width equ 320", "width SET 320"]);
    let result = parse("width EQU 320", AB3).expect("a tree");
    let file = SourceFile::cast(result.tree().root()).expect("a program");
    let Some(Statement::ConstantDefinition(one)) = file.statements().next() else {
        panic!("a constant")
    };
    assert_eq!(one.name(), "width");
}

#[test]
fn a_constant_comes_first() {
    both_accept(&["#k=5\nNPrint #k"]);
    let message = "there is no constant #k before this";
    for profile in [AB3, BB2] {
        let expected = [(Unknown, "#k".to_owned(), message.to_owned())];
        assert_eq!(found("NPrint #k", profile), expected);
    }
}

#[test]
fn numbers_have_limits() {
    both_refuse(&[
        "a=99999999999",
        "a=$123456789",
        "a=%111111111111111111111111111111111",
    ]);
    both_refuse(&["Data.w 70000", "Data.b 300", "Data 32768.5"]);
    accepts(BB2, &["Data.b 1.5"]);
    refuses(AB3, &["Data.b 1.5"]);
    both_accept(&["a=4294967295", "a=$FFFFFFFF", "Data.w 40000", "Data 1.5"]);
    // An option of AmiBlitz 3 allows more digits beside a point.
    assert_eq!(kinds("a=9999999.5", AB3), [Unknown]);
    refuses(BB2, &["a=9999999.5"]);
}

#[test]
fn operators_need_the_right_types() {
    both_refuse(&[
        "a.f=1.5\nNPrint a & 1",
        "a$=\"x\"\nNPrint a$+1",
        "a.w=1\na=\"x\"",
        "a$=5",
    ]);
    both_accept(&["a.f=1.5\nIf a AND a<2 Then NPrint 1", "a.w=5\nNPrint a & 1"]);
    both_accept(&["Statement hi{a.l}\nEnd Statement\nhi{\"x\"}"]);
    both_refuse(&["Dim b.w(3)\nNPrint SizeOf b(1)"]);
    // A string gives its address to a long in Blitz Basic 2.
    accepts(BB2, &["a.l=\"x\""]);
}

#[test]
fn a_path_is_a_variable_in_use() {
    let before = "NEWTYPE .t\nx.w\nEnd NEWTYPE\na.t\\x=1\n";
    for profile in [AB3, BB2] {
        let say = |rest: &str| found(&format!("{before}{rest}"), profile);
        assert_eq!(say("USEPATH a\n\\x=2\n"), []);
        let message = "the type .t has no item y";
        let expected = [(Invalid, "y".to_owned(), message.to_owned())];
        assert_eq!(say("USEPATH a\n\\y=2\n"), expected);
        // A macro could choose another path, so only the macro is unknown.
        let kinds: Vec<_> = say("USEPATH a\n!m\n\\y=2\n")
            .into_iter()
            .map(|one| one.0)
            .collect();
        assert_eq!(kinds, [Unknown]);
    }
}

#[test]
fn a_label_belongs_to_its_procedure() {
    let source = "Statement go{}\nx:\nEnd Statement\nGoto x\n";
    // AmiBlitz 3 has an option that allows it.
    assert_eq!(kinds(source, AB3), [Unknown]);
    assert_eq!(kinds(source, BB2), [Invalid]);
}

#[test]
fn a_label_before_a_command_needs_a_colon() {
    let source = "MOVE x,d0\nx Ds.w 4\n";
    // AmiBlitz 3 has an option that allows it, and its own source uses that.
    assert_eq!(kinds(source, AB3), [Unknown]);
    assert_eq!(kinds(source, BB2).first(), Some(&Invalid));
    accepts(AB3, &["x:\n'l NOP\nBRA 'l"]);
}

#[test]
fn a_register_takes_a_number_in_amiblitz() {
    refuses(AB3, &["GetReg d0,\"abc\"", "GetReg d0,a$"]);
    both_refuse(&["x:\nMOVE.w x.w,d0", "MOVE.l $4.w,a6"]);
    accepts(BB2, &["GetReg d0,\"abc\"", "GetReg d0,a$"]);
}
