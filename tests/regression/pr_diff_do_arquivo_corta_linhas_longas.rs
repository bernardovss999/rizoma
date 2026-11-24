// A aba Código do PR mostra o diff de cada arquivo; linhas de mais de 1.000 caracteres são cortadas com a nota do corte (T3 cutLineNotes).
use crate::contratos::linhas_cortadas::cut_line_note_start;
use crate::desktop::paineis::{EstadoPr, desenhar_pr};
use crate::desktop::pr_diff_arquivo::{MAX_LINHA, cortar_linhas_longas, secao_do_arquivo, semear};
use crate::t3::paineis::pr_detalhe::{Aba, Arquivo, Detalhe};
use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use std::sync::{Arc, Mutex};

fn patch_de(linhas: &[&str]) -> String {
    format!("{}\n", linhas.join("\n"))
}

// Porte do diffFileRevisions.test.ts: a seção vale pelo destino, então um renome trocado não é lido como o par.
#[test]
fn secao_pelo_destino_do_arquivo() {
    let a_para_b = patch_de(&["diff --git a/a.ts b/b.ts", "rename from a.ts", "rename to b.ts"]);
    let b_para_a = patch_de(&["diff --git a/b.ts b/a.ts", "rename from b.ts", "rename to a.ts"]);
    let apagado = patch_de(&["diff --git a/gone.ts b/gone.ts", "deleted file mode 100644", "--- a/gone.ts", "+++ /dev/null"]);
    let patch = format!("{a_para_b}{b_para_a}{apagado}");
    assert_eq!(secao_do_arquivo(&patch, "a.ts").as_deref(), Some(b_para_a.as_str()));
    assert_eq!(secao_do_arquivo(&patch, "gone.ts").as_deref(), Some(apagado.as_str()));
    assert_eq!(secao_do_arquivo(&patch, "nada.ts"), None);
}

#[test]
fn corta_so_o_corpo_e_diz_quanto_saiu() {
    let longa = format!("+{}", "x".repeat(1_500));
    let cabecalho_longo = format!("diff --git a/{0} b/{0}", "c".repeat(1_200));
    let patch = [cabecalho_longo.as_str(), "@@ -1 +1 @@", longa.as_str(), "+curta"].join("\n");
    let cortado = cortar_linhas_longas(&patch, MAX_LINHA);
    let linhas: Vec<&str> = cortado.split('\n').collect();
    assert_eq!(linhas[0], cabecalho_longo, "cabeçalho fica inteiro");
    assert_eq!(linhas[2], format!("+{} …[500 more characters]", "x".repeat(1_000)));
    assert_eq!(cut_line_note_start(linhas[2]), Some(1_002), "a nota começa depois do espaço");
    assert_eq!(linhas[3], "+curta");
    // Exatamente no limite (o sinal + 1.000) não corta.
    let no_limite = format!("@@ -1 +1 @@\n+{}", "y".repeat(1_000));
    assert_eq!(cortar_linhas_longas(&no_limite, MAX_LINHA), no_limite);
}

#[test]
fn aba_codigo_abre_o_diff_do_arquivo_com_a_nota_do_corte() {
    let cwd = std::env::temp_dir().join(format!("rz-pr-diff-{}", std::process::id())).to_string_lossy().into_owned();
    let estado = Arc::new(Mutex::new(EstadoPr { cwd: cwd.clone(), pedido: cwd.clone(), carregado_do_disco: true, ..Default::default() }));
    {
        let mut e = estado.lock().unwrap();
        e.selecionado = Some(5);
        e.detalhe_em = 1.0e9;
        e.gravar_comandos = Some(Vec::new());
        e.aba = Some(Aba::Codigo);
        e.detalhe = Some(Detalhe {
            numero: 5,
            titulo: "Cinco".into(),
            estado: "OPEN".into(),
            arquivos: vec![Arquivo { caminho: "src/a.rs".into(), adicoes: 1, remocoes: 1 }, Arquivo { caminho: "src/c.rs".into(), adicoes: 1, remocoes: 0 }],
            ..Default::default()
        });
    }
    let longa = format!("+{}", "z".repeat(1_234));
    let patch = patch_de(&["diff --git a/src/a.rs b/src/a.rs", "--- a/src/a.rs", "+++ b/src/a.rs", "@@ -1 +1 @@", "-velha", longa.as_str()]);
    let (e2, c2) = (estado.clone(), cwd.clone());
    let mut h = Harness::new_ui(move |ui| {
        if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
            crate::desktop::install_fonts(ui.ctx());
            semear(ui.ctx(), &c2, 5, &patch);
            return;
        }
        desenhar_pr(ui, &e2, &c2, false)
    });
    h.run();
    h.get_by_label("Mostrar diff de a.rs").click();
    h.run();
    assert!(h.query_by_label_contains("…[234 more characters]").is_some(), "a linha longa aparece cortada, com a nota");
    assert!(h.query_by_label_contains("velha").is_some());
    assert!(h.query_by_label("Ocultar diff de a.rs").is_some());
    h.get_by_label("Mostrar diff de c.rs").click();
    h.run();
    assert!(h.query_by_label_contains("O diff do GitHub não traz src/c.rs.").is_some());
    h.get_by_label("Ocultar diff de a.rs").click();
    h.run();
    assert!(h.query_by_label_contains("more characters]").is_none(), "ocultar tira o diff");
}

#[test]
fn nota_do_corte_sai_em_tom_de_aviso_e_o_codigo_na_tinta() {
    let visto = Arc::new(Mutex::new(None));
    let v2 = visto.clone();
    let mut h = Harness::new_ui(move |ui| {
        let fonte = egui::FontId::monospace(12.0);
        let cortada = crate::desktop::pr_diff_arquivo::galeria_da_linha(ui, "let é = 1; …[1,234 more characters]", &fonte);
        let normal = crate::desktop::pr_diff_arquivo::galeria_da_linha(ui, "let x = 1;", &fonte);
        let secoes: Vec<(String, egui::Color32)> = cortada.job.sections.iter().map(|s| (cortada.job.text[s.byte_range.clone()].to_owned(), s.format.color)).collect();
        *v2.lock().unwrap() = Some((secoes, normal.job.sections.len()));
    });
    h.run();
    let (secoes, normal) = visto.lock().unwrap().clone().unwrap();
    assert_eq!(normal, 1);
    assert_eq!(secoes.len(), 2);
    assert_eq!(secoes[0], ("let é = 1; ".to_owned(), crate::tema::c_ink()));
    assert_eq!(secoes[1], ("…[1,234 more characters]".to_owned(), crate::tema::c_aviso()));
}
