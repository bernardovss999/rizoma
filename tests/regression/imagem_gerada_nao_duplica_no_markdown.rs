// Embeds de imagem gerada: um por arquivo salvo, sem repetir o que a resposta já mostra.
use crate::contratos::imagens_geradas::append_generated_image_embeds as ap;

fn confere(text: &str, saved: &[&str], esperado: &str) {
    let r = ap(text, saved);
    assert_eq!(r, esperado);
    assert_eq!(ap(&r, saved), r, "segunda passada não pode mudar nada");
}

#[test]
fn cada_imagem_nova_entra_uma_vez() {
    confere("Done.", &["/tmp/a.png", "/tmp/b.png", "/tmp/a.png"], "Done.\n\n![](</tmp/a.png>)\n\n![](</tmp/b.png>)");
}

#[test]
fn imagem_ja_mostrada_pula() {
    let texto = "![A](</tmp/a b.png>) ![B](c:\\Users\\me\\.codex\\b.png) ![C][a\\*b] ![D][unc]\n\n[a\\*b]: c:\\Users\\me\\.codex\\c.png\n[unc]: <\\\\HOST\\Share\\d.png>\n\n![E](file://host/share/e.png)";
    let salvas = ["/tmp/a b.png", "C:\\Users\\Me\\.codex\\b.png", "C:\\Users\\Me\\.codex\\c.png", "\\\\host\\share\\d.png", "\\\\HOST\\SHARE\\e.png", "/tmp/C.png"];
    confere(texto, &salvas, &format!("{texto}\n\n![](</tmp/C.png>)"));
}

#[test]
fn link_codigo_e_escape_ainda_pedem_previa() {
    let texto = "[open](/tmp/a.png) `![](/tmp/a.png)`\n\n```md\n![](/tmp/a.png)\n```\n\\![](/tmp/a.png)";
    confere(texto, &["/tmp/a.png"], &format!("{texto}\n\n![](</tmp/a.png>)"));
}

#[test]
fn cerca_comentario_e_html_abertos_fecham_antes() {
    confere("Created.\n\n~~~js\nconsole.log(\"done\");", &["/tmp/a.png"], "Created.\n\n~~~js\nconsole.log(\"done\");\n~~~\n\n![](</tmp/a.png>)");
    confere("<!--\n![](</tmp/a.png>)", &["/tmp/a.png"], "<!--\n![](</tmp/a.png>)\n-->\n\n![](</tmp/a.png>)");
    confere("<pre>\nlog", &["/tmp/a.png"], "<pre>\nlog\n</pre>\n\n![](</tmp/a.png>)");
}

#[test]
fn windows_unc_e_caracteres_reservados_mantem_o_caminho() {
    confere(
        "",
        &["C:\\Users\\me\\a b#1.png", "\\\\host\\share\\a.png", "/tmp/a#b?100%25&copy;\\!\n<x>.png"],
        "![](<C:/Users/me/a b%231.png>)\n\n![](<file://host/share/a.png>)\n\n![](</tmp/a%23b%3F100%2525%26copy;%5C!%0A\\<x\\>.png>)",
    );
}
