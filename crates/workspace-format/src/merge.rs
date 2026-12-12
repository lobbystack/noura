//! Three-way merges for drafts that changed while the canonical file also
//! changed.

/// Merge text line by line. Returns `None` when both sides changed the same
/// lines.
pub fn merge_text(base: &str, local: &str, external: &str) -> Option<String> {
    diffy::merge(base, local, external).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_merge_covers_common_line_oriented_content() {
        let cases = [
            (
                "start\n\nneutral one\n\nneutral two\n\nend\n",
                "start\n\ninserted\n\nneutral one\n\nneutral two\n\nend\n",
                "start\n\nneutral one\n\nneutral two\n\nend external\n",
                vec!["inserted", "end external"],
            ),
            (
                "keep\nremove local\nkeep two\nexternal tail\n",
                "keep\nkeep two\nexternal tail\n",
                "keep\nremove local\nkeep two\nchanged tail\n",
                vec!["keep two", "changed tail"],
            ),
            (
                "- alpha\n- beta\n\nparagraph\n",
                "- alpha local\n- beta\n\nparagraph\n",
                "- alpha\n- beta\n\nparagraph external\n",
                vec!["alpha local", "paragraph external"],
            ),
            (
                "```rs\nlet a = 1;\n```\n\nafter\n",
                "```rs\nlet a = 2;\n```\n\nafter\n",
                "```rs\nlet a = 1;\n```\n\nafter external\n",
                vec!["let a = 2", "after external"],
            ),
            (
                "| A | B |\n| - | - |\n| 1 | 2 |\n\nafter\n",
                "| A | B |\n| - | - |\n| 1 | local |\n\nafter\n",
                "| A | B |\n| - | - |\n| 1 | 2 |\n\nafter external\n",
                vec!["local", "after external"],
            ),
            (
                "café\n\n世界\n",
                "café local\n\n世界\n",
                "café\n\n世界 external\n",
                vec!["café local", "世界 external"],
            ),
            (
                "one\r\n\r\ntwo\r\n",
                "one local\r\n\r\ntwo\r\n",
                "one\r\n\r\ntwo external\r\n",
                vec!["one local", "two external"],
            ),
            (
                "one\n\ntwo",
                "one local\n\ntwo",
                "one\n\ntwo external",
                vec!["one local", "two external"],
            ),
        ];
        for (index, (base, local, external, fragments)) in cases.into_iter().enumerate() {
            let merged = merge_text(base, local, external)
                .unwrap_or_else(|| panic!("case {index} unexpectedly conflicted"));
            for fragment in fragments {
                assert!(
                    merged.contains(fragment),
                    "missing {fragment:?} in {merged:?}"
                );
            }
            assert!(!merged.contains("<<<<<<<"));
        }
        assert!(merge_text("same\n", "local\n", "external\n").is_none());
    }

    #[test]
    fn text_merge_merges_html_lines() {
        assert_eq!(
            merge_text(
                "<a>\n\nmiddle\n\nb\n",
                "<a>\n\nmiddle\n\nb local\n",
                "<a> external\n\nmiddle\n\nb\n"
            )
            .as_deref(),
            Some("<a> external\n\nmiddle\n\nb local\n")
        );
        assert!(merge_text("same\n", "local\n", "external\n").is_none());
    }
}
