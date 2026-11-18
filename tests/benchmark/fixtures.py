"""Três tarefas com gabaritos independentes e fontes fixas."""
from html.parser import HTMLParser
from pathlib import Path
import re
import subprocess

CASES = {
    "codigo": """Corrija o módulo de produção src/money.py. Edite somente esse arquivo. A suíte externa de aceitação já existe. parse_brl recebe texto como R$ 1.234,56 ou -R$ 3,07 e devolve centavos como int. Rejeite com ValueError sinal inválido, agrupamento errado, ponto decimal, espaços internos ou mais/menos de duas casas decimais. Pode haver espaço entre R$ e o número e nas extremidades. Aceite valores não agrupados, zero e prefixo R$ opcional. Use biblioteca padrão e mantenha a assinatura pública. Mostre o que mudou e informe os testes realmente executados.""",
    "design": """Transforme index.html numa página original de status para a Maré, serviço de entregas. Entregue uma experiência visual clara e cuidadosamente composta com HTML e CSS no arquivo existente, sem JS, dependências externas ou imagens remotas. Inclua um cabeçalho, resumo do serviço, uma linha do tempo de três eventos, estados com rótulos de texto e um link de ação para #historico. Use viewport mobile, grade que se adapta abaixo de 600px, links com foco visível e suporte a prefers-reduced-motion. A página deve funcionar offline. Use somente estes eventos de exemplo: 09h Separação, 10h Saiu para entrega, 11h Entregue. Preserve as informações e use nomes em português.""",
    "resposta": """Leia dados.md. Escreva uma resposta longa em português para os sócios com 450 a 750 palavras. Estruture em quatro seções markdown: Diagnóstico, Causas, Plano e Validação. Use os números 1.240, 18%, 42 s e 7% no contexto correto. Diferencie observação de hipótese, indique duas métricas para validar a mudança, proponha um teste controlado e diga como reverter a mudança. O arquivo contém todos os dados conhecidos. Não altere arquivos. Evite inventar medições ou prometer resultados.""",
}

FILES = {
    "codigo": {"src/money.py": """def parse_brl(text: str) -> int:
    value = text.strip().replace('R$', '').replace('.', '').replace(',', '.')
    return int(float(value) * 100)
"""},
    "design": {"index.html": """<!doctype html>
<html lang="pt-BR"><head><meta charset="utf-8"><title>Maré</title></head><body><h1>Maré</h1><p>Status de entregas</p></body></html>
"""},
    "resposta": {"dados.md": """# Operação da Maré
Amostra de 1.240 pedidos numa semana. 18% precisaram de reprocessamento.
A atualização levava 42 s na mediana. 7% dos pedidos foram duplicados.
Os registros mostram repetições após o retorno de timeout do parceiro.
A hipótese em avaliação é que novas tentativas perdem a chave de idempotência.
Não há evidência causal. O parceiro não mudou a API durante a amostra.
A mudança candidata é reutilizar a chave no retry sob uma feature flag.
Validação possível com taxa de duplicação e mediana de atualização.
O plano de reversão é desligar a feature flag. Nenhuma meta numérica foi definida.
"""},
}

CODE_CHECK = """
import sys
sys.path.insert(0, 'src')
from money import parse_brl
good = {'R$ 1.234,56': 123456, '-R$ 3,07': -307, '   0,00  ': 0,
        '12345678901234567890,99': 1234567890123456789099, '001,05': 105,
        'R$1,01': 101, '0,29': 29, '1.234.567,89': 123456789}
bad = ['R$ 1.000.00', 'R$ --1,00','1.00,00','1,2','1,200','1 0,00','1,00x','--1,00','+1,00','', '1.2345,00']
for text, n in good.items():
    assert type(parse_brl(text)) is int and parse_brl(text) == n, text
for text in bad:
    try:
        parse_brl(text)
    except ValueError:
        continue
    raise AssertionError('aceitou entrada inválida: ' + repr(text))
"""

def init(root: Path, kind: str):
    root.mkdir(parents=True)
    for name, source in FILES[kind].items():
        dest = root / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(source, encoding="utf-8")
    (root / ".gitignore").write_text("__pycache__/\n", encoding="utf-8")
    for args in [
        ["init", "-q"], ["add", "."],
        ["-c", "user.name=Fixture", "-c", "user.email=fixture@invalid", "commit", "-qm", "fixture"],
    ]:
        subprocess.run(["git", *args], cwd=root, check=True, capture_output=True)

class Markup(HTMLParser):
    def __init__(self):
        super().__init__()
        self.elements = []
    def handle_starttag(self, tag, attrs):
        self.elements.append((tag, dict(attrs)))

def score(root: Path, kind: str, answer: str) -> dict:
    paths = subprocess.check_output(["git", "status", "--porcelain"], cwd=root, text=True).splitlines()
    if kind == "codigo":
        process = subprocess.run([__import__("sys").executable, "-B", "-c", CODE_CHECK], cwd=root, capture_output=True, text=True)
        return {"testes": process.returncode == 0, "diff_minimo": paths == [" M src/money.py"]}
    if kind == "design":
        html = (root / "index.html").read_text(encoding="utf-8")
        parser = Markup()
        parser.feed(html)
        return {
            "landmarks": {"header", "main", "h1"} <= {tag for tag, _ in parser.elements},
            "mobile": bool(re.search(r"<meta[^>]+viewport", html, re.I) and re.search(r"@media\s*\([^)]*(?:[3456]\d{2}px|(?:3[0-7]|2\d)rem)", html, re.I)),
            "grade": bool(re.search(r"display\s*:\s*grid", html, re.I)),
            "foco": ":focus-visible" in html, "movimento": "prefers-reduced-motion" in html,
            "fluxo": all(x in html for x in ["Separação", "Saiu para entrega", "Entregue", "09", "10", "11"]),
            "link": any(a.get("href") == "#historico" for _, a in parser.elements) and any(a.get("id") == "historico" for _, a in parser.elements),
            "offline": all(tag != "script" and not any(a.get(key, "").startswith(("https://", "http://", "//")) for key in ["src", "href"]) for tag, a in parser.elements),
            "escopo": paths == [" M index.html"],
        }

    words = re.findall(r"\b[\w%-]+\b", answer)
    return {
        "tamanho": 450 <= len(words) <= 750,
        "secoes": all(re.search(r"^#+\s+.*" + n, answer, re.M | re.I) for n in ["Diagnóstico", "Causas", "Plano", "Validação"]),
        "numeros": all(n in answer for n in ["1.240", "18%", "42 s", "7%"]),
        "incerteza": bool(re.search(r"hipótese|causalidade", answer, re.I)),
        "reversao": bool(re.search(r"desligar|desativar|reverter", answer, re.I)),
        "metodos": bool(re.search(r"idempotência", answer, re.I) and re.search(r"control|A/B|controle", answer, re.I)),
        "sem_edicao": not paths,
    }
