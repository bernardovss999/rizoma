// O frontmatter vira espaço e o checkbox permanece no mesmo índice.
use crate::contratos::frontmatter::mask_markdown_frontmatter;

#[test]
fn mascara_o_bloco_inicial() {
    let markdown = "---\r\nname: skill\r\n---\r\n# Skill\n- [ ] item\n";
    let masked = mask_markdown_frontmatter(markdown);
    assert_eq!(masked, "   \r\n           \r\n   \r\n# Skill\n- [ ] item\n");
    assert_eq!(masked.find("[ ]"), markdown.find("[ ]"));
    assert_eq!(mask_markdown_frontmatter("\u{FEFF}---\na: 1\n---\n# Body"), "    \n    \n   \n# Body");
    assert_eq!(mask_markdown_frontmatter("---\ra: 1\r...\r# Body"), "   \r    \r   \r# Body");
    assert_eq!(mask_markdown_frontmatter("---\n---\n# Body"), "   \n   \n# Body");
    assert_eq!(mask_markdown_frontmatter("---\na: 1\n"), "---\na: 1\n");
    assert_eq!(mask_markdown_frontmatter("# A\n---\nb\n---\n"), "# A\n---\nb\n---\n");
    assert_eq!(mask_markdown_frontmatter("---\na: 1\n----\n"), "---\na: 1\n----\n");
}
