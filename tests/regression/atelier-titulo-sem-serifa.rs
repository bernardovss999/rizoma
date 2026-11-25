//! Regressão v0.1.6: depois da abertura as telas voltavam ao título em DM Sans negrito, sem a serifa nem o itálico da
//! página assentada; toda folha que o casco mostra tem o título na Rizoma Serifa com uma ou duas palavras em itálico na
//! cor de gravura do tema (nas páginas, o capítulo da história: "Uso, *o portal*").

use super::testes::*;
use super::*;

/// Palavras de verdade (com letra) num trecho: "Obsidian + AI" são duas, o "+" não conta.
fn palavras(texto: &str) -> usize {
    texto.split_whitespace().filter(|p| p.chars().any(char::is_alphabetic)).count()
}

#[test]
fn regressao_v016_toda_folha_tem_titulo_em_serifa_com_italico_na_cor_de_gravura() {
    // O app abre no tema salvo (o escuro); a trava segura o tema global enquanto as cores são conferidas.
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    let mut falhas = Vec::new();
    // v0.2.1 (mudança de propósito): as páginas trocaram o título em serifa ("Uso, *o portal*") pela migalha do T3 na
    // barra da página, e o rodapé perdeu a legenda com epígrafe. A serifa com itálico fica só na chamada do Início.
    for page in PAGINAS.into_iter().filter(|p| *p != Page::Home) {
        let h = folha_do_app(page, vec2(1280.0, 850.0));
        let serifas = trechos(&formas(&h.output().shapes)).into_iter().filter(|t| t.familia == SERIFA || t.familia == SERIFA_ITALICA).count();
        if serifas > 0 {
            falhas.push(format!("página {}: {serifas} trechos em serifa (a página usa a migalha do T3)", page as u8));
        }
    }
    for page in PAGINAS.into_iter().filter(|p| *p == Page::Home) {
        let h = folha_do_app(page, vec2(1280.0, 850.0));
        let c = cores();
        let trechos = trechos(&formas(&h.output().shapes));
        let serifa = |t: &&Trecho| t.familia == SERIFA || t.familia == SERIFA_ITALICA;
        // O título é a serifa no tamanho de título; a outra serifa da folha é a legenda do rodapé.
        let titulo: Vec<&Trecho> = trechos.iter().filter(serifa).filter(|t| (t.tamanho - TITULO).abs() < 0.01).collect();
        let romano: Vec<&&Trecho> = titulo.iter().filter(|t| t.familia == SERIFA && !t.texto.trim().is_empty()).collect();
        let italico: Vec<&&Trecho> = titulo.iter().filter(|t| t.familia == SERIFA_ITALICA).collect();
        let nome = page as u8;
        if romano.is_empty() {
            falhas.push(format!("página {nome}: nenhum título em Rizoma Serifa"));
        }
        let n = italico.iter().map(|t| palavras(&t.texto)).sum::<usize>();
        if !(1..=2).contains(&n) {
            falhas.push(format!("página {nome}: {n} palavras em itálico no título (a folha pede uma ou duas): {italico:?}"));
        }
        // Nas páginas com cabeçalho, o itálico é o capítulo da história; no Início, a chamada "trabalhar".
        let esperado = if page == Page::Home { "trabalhar".to_owned() } else { capitulo_da_pagina(page, false).no_titulo() };
        if !italico.iter().any(|t| t.texto == esperado) {
            falhas.push(format!("página {nome}: o itálico do título não é \"{esperado}\": {italico:?}"));
        }
        for t in &italico {
            if t.cor != c.gravura {
                falhas.push(format!("página {nome}: itálico \"{}\" em {:?}, não na cor de gravura {:?}", t.texto, t.cor, c.gravura));
            }
        }
        for t in &romano {
            if t.cor != c.tinta {
                falhas.push(format!("página {nome}: romano \"{}\" fora da tinta do tema: {:?}", t.texto, t.cor));
            }
        }
        // Nenhuma serifa solta em outro tamanho: só o título e a legenda.
        for t in trechos.iter().filter(serifa) {
            let no_degrau = (t.tamanho - TITULO).abs() < 0.01 || (t.tamanho - LEGENDA).abs() < 0.01;
            if !no_degrau {
                falhas.push(format!("página {nome}: \"{}\" em serifa com {} px, fora do título ({TITULO}) e da legenda ({LEGENDA})", t.texto, t.tamanho));
            }
        }
    }
    assert!(falhas.is_empty(), "{}", falhas.join("\n"));
}

#[test]
fn titulo_serifado_le_nos_dois_temas_e_as_fontes_tem_os_glifos() {
    for escuro in [false, true] {
        let c = cores_do_tema(escuro);
        assert!(crate::tema::contraste(c.tinta, c.papel) >= 7.0, "romano no papel ({escuro})");
        assert!(crate::tema::contraste(c.gravura, c.papel) >= 4.5, "itálico na cor de gravura no papel ({escuro})");
        assert!(crate::tema::contraste(c.suave, c.papel) >= 4.5, "legenda em cinza no papel ({escuro})");
    }
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let _ = ctx.run(egui::RawInput::default(), |_| {});
    let mut texto = String::from("Em que vamos trabalhar? Bots e automações, Memória, Uso, Configurações. · —");
    for capitulo in Capitulo::TODOS {
        texto.push_str(&format!(" {} {} {} {}", capitulo.numero(), capitulo.nome(), capitulo.no_titulo(), capitulo.epigrafe()));
    }
    for familia in [SERIFA, SERIFA_ITALICA] {
        let fonte = FontId::new(TITULO, FontFamily::Name(familia.into()));
        let mut faltam: Vec<char> = texto.chars().filter(|ch| !ch.is_whitespace() && !ctx.fonts(|f| f.has_glyph(&fonte, *ch))).collect();
        faltam.dedup();
        assert!(faltam.is_empty(), "{familia} sem glifo: {faltam:?}");
    }
}

/// O cabeçalho em serifa continua a faixa compacta da v0.1.2 (o teste `cabecalho_da_pagina_e_compacto_e_sem_enfeite`
/// mede o mesmo sem capítulo), agora com o título, o capítulo e o complemento numa frase só.
#[test]
fn cabecalho_serifado_cabe_compacto_e_numa_frase_so() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let mut vistos = Vec::new();
    let mut rotulo = String::new();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        let m = Momento { agora: 0.0, pagina: Portal, por_cima: None, conversa: None, trabalhando: false, rodando: false, gesto: false };
        virar_pagina(ctx, m);
        egui::CentralPanel::default().show(ctx, |ui| {
            for janela in [780.0_f32, 1200.0] {
                ui.allocate_ui(vec2(janela, 400.0), |ui| {
                    let topo = ui.cursor().top();
                    masthead(ui, "Uso", "contas, bots e ferramentas", "Assinaturas e uso lidos ao vivo, sem credenciais.", 2);
                    vistos.push((janela, ui.cursor().top() - topo));
                });
            }
            let mut job = job_cabecalho("Bots e automações", Some(Rede), "", &cores());
            job.wrap.max_width = 500.0;
            rotulo = ui.fonts(|f| f.layout_job(job)).text().to_owned();
        });
    });
    for (janela, altura) in vistos {
        assert!(altura <= 72.0, "cabeçalho alto demais em {janela}: {altura}");
    }
    assert_eq!(rotulo, "Bots e automações, a rede", "a frase continua inteira para leitores de tela");
    // Fora do casco (sem capítulo) fica só o nome, sem vírgula pendurada.
    assert_eq!(job_cabecalho("Configurações", None, "", &cores()).text, "Configurações");
}
