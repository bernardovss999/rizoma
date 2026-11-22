// Trabalho em segundo plano (comando, monitor, tarefa), o modelo das tarefas e o anúncio da thread.
use super::{FotoFundo, MemoriaFundo, PedidoFundo, StatusRun, TarefaFundo, TipoTarefa, estado_da_tarefa, proximo_anuncio, segura_conclusao, tarefas_dos_passos, titulo_da_tarefa};
use std::collections::HashMap;

fn tarefa(tipo: TipoTarefa, aguardada: bool) -> TarefaFundo {
    TarefaFundo { id: "t".into(), tipo, comando: String::new(), descricao: String::new(), filha: String::new(), aguardada }
}

#[test]
fn modelo_separa_comando_monitor_tarefa_e_subagente() {
    let tarefas = tarefas_dos_passos(
        &[
            "fundo:command · npm run dev".into(),
            "monitor · tail -f log awaited".into(),
            "background_task · indexar o repositório".into(),
            "Read · src/main.rs".into(),
        ],
        &[("s1".into(), "Explore".into(), "filha-1".into())],
    );
    assert_eq!(tarefas.len(), 4);
    assert_eq!(tarefas[0].tipo, TipoTarefa::Subagente);
    assert_eq!(tarefas[0].filha, "filha-1");
    assert_eq!(titulo_da_tarefa(&tarefas[0]), "Explore");
    assert_eq!(tarefas[1].tipo, TipoTarefa::Comando);
    assert!(!tarefas[1].aguardada);
    assert_eq!(estado_da_tarefa(&tarefas[1]), "Rodando");
    assert_eq!(tarefas[2].tipo, TipoTarefa::Monitor);
    assert!(tarefas[2].aguardada);
    assert_eq!(estado_da_tarefa(&tarefas[2]), "Aguardando");
    assert_eq!(tarefas[3].tipo, TipoTarefa::Tarefa);
    assert!(segura_conclusao(&tarefas[3..]));
    assert!(!segura_conclusao(&[tarefa(TipoTarefa::Comando, false), tarefa(TipoTarefa::Monitor, false)]));
    assert!(segura_conclusao(&[tarefa(TipoTarefa::Comando, true)]));
    assert!(segura_conclusao(&[tarefa(TipoTarefa::Subagente, false)]));
}

fn foto(chave: &str, pedido: Option<PedidoFundo>, status: Option<StatusRun>, ativa: Option<&str>) -> FotoFundo {
    FotoFundo {
        chave: chave.into(),
        titulo: "Revisão".into(),
        pedido,
        pedido_id: pedido.map(|_| "p1".into()),
        run_id: Some("r1".into()),
        run_status: status,
        active_run_id: ativa.map(str::to_owned),
        adiada: false,
    }
}

#[test]
fn anuncio_cala_na_primeira_vista_e_fala_pedido_e_fim() {
    let memoria = HashMap::<String, MemoriaFundo>::new();
    let (memoria, fala) = proximo_anuncio(&memoria, &[foto("a", Some(PedidoFundo::Aprovacao), None, Some("r1"))], Some("aberta"));
    assert!(fala.is_none(), "abrir o app não lê todas as conversas");
    let (memoria, fala) = proximo_anuncio(&memoria, &[foto("a", Some(PedidoFundo::Aprovacao), None, Some("r1"))], Some("outra"));
    assert_eq!(fala.as_deref(), None);
    let mut mudou = foto("a", Some(PedidoFundo::Pergunta), None, Some("r1"));
    mudou.pedido_id = Some("p2".into());
    let (memoria, fala) = proximo_anuncio(&memoria, &[mudou], Some("outra"));
    assert_eq!(fala.as_deref(), Some("Pergunta pendente: Revisão"));
    let (memoria, fala) = proximo_anuncio(&memoria, &[foto("a", Some(PedidoFundo::Pergunta), Some(StatusRun::Concluida), None)], Some("a"));
    assert!(fala.is_none(), "a conversa aberta fica quieta");
    let mut falhou = foto("a", Some(PedidoFundo::Pergunta), Some(StatusRun::Falhou), None);
    falhou.run_id = Some("r2".into());
    falhou.pedido_id = Some("p1".into());
    let (_, fala) = proximo_anuncio(&memoria, &[falhou], None);
    assert_eq!(fala.as_deref(), Some("Falhou: Revisão"));
    let base = foto("b", None, Some(StatusRun::Concluida), Some("r-antiga"));
    let (memoria, _) = proximo_anuncio(&HashMap::new(), &[base.clone()], None);
    let mut fim = base;
    fim.run_id = Some("r-nova".into());
    fim.run_status = Some(StatusRun::Cancelada);
    let (_, fala) = proximo_anuncio(&memoria, &[fim], None);
    assert!(fala.is_none(), "o fim de uma execução na fila não fala enquanto outra ainda trabalha");
}
