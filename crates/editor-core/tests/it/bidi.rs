//! BiDi base direction detection, Markdown prefix stripping, frontmatter
//! `dir:` override parsing, and cursive script checks.

use editor_core::MdDoc;
use editor_core::bidi::{
    Direction, contains_cursive_script, contains_rtl_char, detect_paragraph_direction,
    is_arabic_left_joining_char, parse_frontmatter_direction, strip_leading_markdown_prefix,
};

#[test]
fn detects_first_strong_for_arabic_persian_hebrew_and_latin() {
    assert_eq!(
        detect_paragraph_direction("مرحبا بالعالم"),
        Some(Direction::Rtl)
    );
    assert_eq!(detect_paragraph_direction("سلام دنیا"), Some(Direction::Rtl));
    assert_eq!(
        detect_paragraph_direction("שלום עולם"),
        Some(Direction::Rtl)
    );
    assert_eq!(
        detect_paragraph_direction("Hello world"),
        Some(Direction::Ltr)
    );
    assert_eq!(
        detect_paragraph_direction("123 مرحبا Hello"),
        Some(Direction::Rtl)
    );
    assert_eq!(
        detect_paragraph_direction("123 Hello مرحبا"),
        Some(Direction::Ltr)
    );
    assert_eq!(detect_paragraph_direction("12345 !!!"), None);
    assert_eq!(detect_paragraph_direction(""), None);
}

#[test]
fn skips_leading_markdown_syntax_before_detecting_direction() {
    assert_eq!(strip_leading_markdown_prefix("# مرحبا"), "مرحبا");
    assert_eq!(strip_leading_markdown_prefix("###   Hello"), "Hello");
    assert_eq!(strip_leading_markdown_prefix("- [ ] مهمة"), "مهمة");
    assert_eq!(strip_leading_markdown_prefix("* [x] سلام"), "سلام");
    assert_eq!(strip_leading_markdown_prefix("1. خطوة"), "خطوة");
    assert_eq!(strip_leading_markdown_prefix("12) שלום"), "שלום");
    assert_eq!(strip_leading_markdown_prefix("> > اقتباس"), "اقتباس");

    assert_eq!(detect_paragraph_direction("# مرحبا"), Some(Direction::Rtl));
    assert_eq!(
        detect_paragraph_direction("- [ ] مهمة جديدة"),
        Some(Direction::Rtl)
    );
    assert_eq!(detect_paragraph_direction("1. سلام"), Some(Direction::Rtl));
    assert_eq!(
        detect_paragraph_direction("> שלום עולם"),
        Some(Direction::Rtl)
    );
    assert_eq!(
        detect_paragraph_direction("**مرحبا**"),
        Some(Direction::Rtl)
    );
    assert_eq!(
        detect_paragraph_direction("[رابط](https://example.com)"),
        Some(Direction::Rtl)
    );
    assert_eq!(
        detect_paragraph_direction("- English task"),
        Some(Direction::Ltr)
    );
}

#[test]
fn parses_frontmatter_dir_override() {
    assert_eq!(
        parse_frontmatter_direction("---\ndir: rtl\n---\n"),
        Some(Direction::Rtl)
    );
    assert_eq!(
        parse_frontmatter_direction("---\ndir: \"RTL\" # comment\n---\n"),
        Some(Direction::Rtl)
    );
    assert_eq!(
        parse_frontmatter_direction("---\ndir: 'ltr'\n---\n"),
        Some(Direction::Ltr)
    );
    assert_eq!(parse_frontmatter_direction("---\ndir: auto\n---\n"), None);
    assert_eq!(
        parse_frontmatter_direction("---\ntitle: demo\n  dir: rtl\n---\n"),
        None
    );
    assert_eq!(parse_frontmatter_direction("---\ntitle: demo\n---\n"), None);
}

#[test]
fn mddoc_frontmatter_and_host_override_precedence() {
    let mut doc = MdDoc::new("---\ndir: rtl\n---\n\nHello world\n");
    doc.with_ast(|_, _| {});
    assert_eq!(doc.bounds.doc_direction, Some(Direction::Rtl));
    assert_eq!(doc.block_direction_for_text("Hello world"), Direction::Rtl);

    doc.dir_override = Some(Direction::Ltr);
    assert_eq!(doc.block_direction_for_text("مرحبا"), Direction::Ltr);

    let mut auto_doc = MdDoc::new("---\ndir: auto\n---\n\nمرحبا\n");
    auto_doc.with_ast(|_, _| {});
    assert_eq!(auto_doc.bounds.doc_direction, None);
    assert_eq!(auto_doc.block_direction_for_text("مرحبا"), Direction::Rtl);
    assert_eq!(auto_doc.block_direction_for_text("Hello"), Direction::Ltr);
}

#[test]
fn cursive_and_rtl_char_detection() {
    assert!(contains_rtl_char("مرحبا"));
    assert!(contains_rtl_char("Hello שלום"));
    assert!(!contains_rtl_char("Hello world 123"));

    assert!(contains_cursive_script("مرحبا"));
    assert!(contains_cursive_script("سلام"));
    assert!(!contains_cursive_script("שלום עולם"));
    assert!(!contains_cursive_script("Hello world"));

    assert!(is_arabic_left_joining_char('ت'));
    assert!(is_arabic_left_joining_char('ک'));
    assert!(!is_arabic_left_joining_char('ا'));
    assert!(!is_arabic_left_joining_char('ر'));
    assert!(!is_arabic_left_joining_char('ژ'));
}
