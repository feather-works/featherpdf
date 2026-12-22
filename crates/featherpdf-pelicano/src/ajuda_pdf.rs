//! Conteúdo próprio do FeatherPDF dentro do componente F1 compartilhado.
//! A primeira linha de cada tópico vira o resumo do cartão: curta, para caber em três colunas.
//! Ids como "comecar", "dados", "formulas" e "tabelas" ficam de fora de propósito: o componente
//! liga a eles guias rápidos de planilha ("Criar planilha", "Inserir função"…).
use std::sync::OnceLock;
use feather_ui::ajuda::{Catalogo, Linha, Secao, Topico};
use crate::idioma::tr;

fn t(s: &str) -> Linha { Linha::Texto(tr(s).into()) }
fn m(s: &str) -> Linha { Linha::Marcador(tr(s).into()) }
fn a(descricao: &str, tecla: &str) -> Linha { Linha::Atalho { descricao: tr(descricao).into(), tecla: tecla.into() } }
fn topico(id: &str, titulo: &str, linhas: Vec<Linha>) -> Topico { Topico { id: id.into(), titulo: tr(titulo).into(), linhas } }

/// Um catálogo por idioma: trocar o idioma nas Configurações já mostra a ajuda nele.
pub fn modelo() -> &'static Catalogo {
    static CATALOGO: [OnceLock<Catalogo>; 3] = [const { OnceLock::new() }; 3];
    let i = crate::idioma::IDIOMAS.iter().position(|(c, _)| *c == crate::idioma::atual()).unwrap_or(0);
    CATALOGO[i].get_or_init(|| Catalogo {
        titulo: tr("Ajuda do FeatherPDF").into(),
        busca_rotulo: tr("Pesquisar na ajuda").into(),
        nada_encontrado: tr("Nenhum tópico encontrado. Tente outra palavra, como “tarja”, “OCR” ou “senha”.").into(),
        anterior: tr("Anterior").into(),
        proximo: tr("Próximo").into(),
        nesta_secao: tr("Nesta seção").into(),
        secoes: vec![
            Secao {
                id: "inicio".into(),
                titulo: tr("Como usar").into(),
                introducao: tr("Abra, edite, comente, proteja e converta PDFs sem internet. O arquivo salvo continua vetorial: textos e desenhos não viram imagem.").into(),
                topicos: vec![
                    topico("arquivos", "Abrir, criar e salvar", vec![
                        t("Abrir (Ctrl+O), novo (Ctrl+N), salvar (Ctrl+S)."),
                        m("Arraste PDFs ou imagens (PNG, JPG, TIFF) para a janela: cada um abre numa aba. Imagem vira PDF de uma página; o TIFF de várias páginas do scanner vira um PDF com todas. Um arquivo de texto (.txt) vira PDF A4 com o texto corrido."),
                        m("PDF com senha pede a senha ao abrir."),
                        m("Ctrl+S grava por cima; Ctrl+Shift+S salva uma cópia com outro nome."),
                        m("PDF danificado (cortado ou com a tabela de objetos estragada) abre recuperado, como no Acrobat: confira as páginas; o Ctrl+S pede outro nome, para o original ficar como está."),
                        m("A gravação é segura: o arquivo novo é escrito à parte e só troca o antigo no fim, mantendo as permissões."),
                        m("PDF assinado não é regravado por cima: o app pede “Salvar como”, porque mudar o arquivo invalida as assinaturas."),
                        m("Fechar uma aba com alterações não salvas pede confirmação. Abrir um PDF que já está aberto leva à aba dele."),
                        m("Recuperação automática: a cada minuto, o documento com alteração por salvar ganha uma cópia de segurança. Se o app ou o computador cair, na próxima abertura ele volta numa aba como “nome (recuperado).pdf”, ainda não salvo. Salvar ou fechar apaga a cópia. PDF com senha não tem cópia."),
                        m("Ctrl+D (ou ☰ Menu ▸ Propriedades do documento): título, autor, assunto e palavras-chave editáveis, e o programa que gerou, datas, versão, páginas e tamanho."),
                        m("A página inicial mostra os recentes e atalhos para abrir, criar, converter, dividir e extrair páginas; ela aparece quando não há documento aberto."),
                        t("Os recentes ficam no menu Arquivo (☰ Menu)."),
                    ]),
                    topico("abas", "Páginas", vec![
                        t("Girar, excluir, juntar, extrair e dividir."),
                        m("Aba Páginas ou Organizar páginas: miniaturas para arrastar e mudar a ordem; Delete exclui as escolhidas."),
                        m("Juntar acrescenta outro PDF, com os marcadores, links e campos dele; Extrair e Dividir geram arquivos novos sem mexer no aberto."),
                        m("Copiar, Recortar e Colar páginas: as escolhidas vão para depois da última escolhida, neste ou em outro PDF aberto."),
                        m("Números de página, Numeração Bates (Remover numeração Bates tira), Marca d'água de texto ou imagem (por cima ou atrás do conteúdo), Cabeçalho e rodapé (o painel abre com o que o PDF já tem; Remover tira) e Fundo (uma cor clara por baixo das páginas escolhidas)."),
                        m("Numeração lógica: o nome que o leitor mostra para cada página (i, ii… no prefácio, A-1…), sem escrever na folha."),
                        m("Caixas da página, Padronizar tamanho, Frente e verso e Dividir colunas (scan com duas páginas lado a lado)."),
                        t("Sempre fica pelo menos uma página no documento."),
                    ]),
                    topico("texto", "Editar texto e objetos", vec![
                        t("Troque palavras e mova objetos no próprio PDF."),
                        m("A troca usa a fonte do arquivo. Se faltar alguma letra nela, a linha passa para a mesma família instalada no computador (embutida); sem nada parecido, vai em Helvetica. Letras que nem a Helvetica tem (→, ≥, ✓, outras escritas) saem com uma fonte do computador que as tenha, no mesmo lugar, tamanho e cor; vale também para texto novo. A mensagem diz qual entrou."),
                        m("A lista Fonte (aba Editar) traz as fontes TrueType (.ttf) e OpenType (.otf) do computador. Coleções (.ttc) e fontes variáveis ficam de fora: não dá para embuti-las no PDF."),
                        m("Texto novo: Negrito, Itálico e Sublinhado. Nas linhas escolhidas, Linhas mais separadas e Linhas mais juntas mudam o espaço entre elas."),
                        m("Ctrl+C com uma imagem escolhida copia os pixels originais dela; com linhas de texto escolhidas, o texto delas. ☰ Menu ▸ Novo da área de transferência faz um PDF com a imagem ou o texto copiado."),
                        m("Ctrl+H localiza e substitui em todas as páginas."),
                        m("Insira texto, imagem, tabela, equação, link, formas e ícones pela aba Editar. No link, um e-mail sozinho (fulano@site.com) vira link de e-mail."),
                        m("Escolha objetos para mover (setas; Shift move 10), alinhar, trazer para frente ou excluir (Delete)."),
                        m("Editar imagem gira 90°, ajusta brilho, contraste e recorte da foto escolhida."),
                        t("Ctrl+Z desfaz e Ctrl+Y refaz."),
                    ]),
                    topico("preencher", "Comentar e anotar", vec![
                        t("Destaque, risque, escreva notas e desenhe."),
                        m("Aba Comentar: Destacar, Sublinhar, Riscar, Ondular, Substituir, Inserir (^ com o texto sugerido), Nota, Caixa de texto, Desenhar, Retângulo, Elipse, Linha, Seta, Polígono, Polilinha, Nuvem, Carimbo e Anexo (um clipe no canto da página com o arquivo escolhido; o arquivo aparece no painel Anexos). Polígono, polilinha e nuvem: clique ponto a ponto; clique duplo ou Enter termina."),
                        m("Carimbos prontos: Aprovado, Revisado, Recebido, Pago, Conferido, Rascunho, Confidencial e Reprovado."),
                        m("No painel Comentários, os quadradinhos de cor trocam a cor de um comentário já feito; no desenho, Fino, Médio e Grosso trocam a espessura."),
                        m("O painel Comentários lista tudo: Responder, Editar (troca o texto de uma nota ou caixa de texto já criada) e a lixeira; a lista pode ir para CSV, para o FeatherSheet ou virar um PDF de resumo (Resumo PDF…: cada comentário com página, autor, data, estado e respostas, pronto para imprimir)."),
                    ]),
                    topico("formas", "Formulários", vec![
                        t("Preencha, crie campos e faça cálculos."),
                        m("Clique num campo para digitar."),
                        m("Crie campos de texto, caixa de marcar, opção, lista suspensa, caixa de lista (opções à vista), data, assinatura e botão (Limpar formulário ou Imprimir, que funciona também no Acrobat); Detectar campos acha linhas e caixas de um formulário impresso."),
                        m("Máscara (em Regras e Tab) aceita qualquer formato: 9 é número, A é letra, O é letra ou número, X é qualquer sinal; o resto entra como está (ex.: 999.999.999-99)."),
                        m("Campo de data: digite do jeito que vier (5/3/85, 05032026, 5 março 2026) ou escolha no calendário; ao sair do campo a data é escrita no formato dele (o do Acrobat, como aaaa-mm-dd, ou dd/mm/aaaa nos campos criados aqui). Data que não existe, como 31/02, é recusada."),
                        m("Regras e Tab: formato (CPF, CNPJ, CEP, telefone, moeda, e-mail, número), ordem do Tab e cálculos (soma, média, produto, menor, maior). As setas empurram o campo escolhido 1 mm; Duplicar faz uma cópia vazia logo abaixo e Excluir tira o campo."),
                        m("No mesmo painel: campo obrigatório (o painel avisa os que estão vazios), somente leitura e valor padrão (o que Limpar campos devolve)."),
                        m("Importar e exportar dados (JSON, XFDF, CSV) e Pasta de fichas para ler vários formulários de uma vez."),
                    ]),
                    topico("medir", "Medir e contar", vec![
                        t("Distâncias, áreas e perímetros em plantas."),
                        m("Escala… calibra pela cota do desenho (ex.: 1:50) ou por uma linha de tamanho conhecido."),
                        m("Clique ponto a ponto; Enter termina e Backspace desfaz o último ponto."),
                        m("Ímã: o ponto gruda nos cantos e pontas das linhas do desenho (marcador verde). Desligue no painel se atrapalhar."),
                        m("Segure Shift para travar o ângulo em passos de 45°."),
                        m("Área e perímetro fecham sozinhos: clique de novo no primeiro ponto ou use Fechar."),
                        m("Medidas lista tudo o que foi medido na página."),
                    ]),
                    topico("proteger", "Proteger e assinar", vec![
                        t("Senha, assinatura digital e limpeza."),
                        m("Senha: senha para abrir (AES-256) e permissões de imprimir, copiar e editar. A senha de dono precisa ser diferente da de abrir. Num PDF que já tem senha, a janela mostra a cifra e o que ele não deixa fazer."),
                        m("Assinar: certificado A1 (.pfx/.p12), visível ou não. Validar confere se o arquivo mudou depois de assinado e mostra a validade do certificado (avisa se já venceu)."),
                        m("O verificador não consulta a cadeia ICP-Brasil: identidade não verificada aparece em âmbar. Para valor jurídico, confira em validar.iti.gov.br."),
                        m("Limpar e sanitizar tira JavaScript, links externos, anexos (inclusive vídeo, som e 3D), metadados (inclusive EXIF de fotos), camadas ocultas e, se marcado, os comentários."),
                        m("Achatar transforma campos e comentários em desenho fixo."),
                        m("Preencher e assinar ▸ Rubricar todas as páginas põe a sua assinatura, pequena, no canto de baixo à direita de cada página."),
                    ]),
                    topico("tarja", "Tarja definitiva", vec![
                        t("Apague de verdade CPF, nomes e sigilos."),
                        m("Marcar área: arraste sobre o que quer apagar. Buscar e tarjar acha um texto; Padrões acha CPF, CNPJ, e-mail, telefone, CEP e nomes, também no valor dos campos e no texto dos comentários."),
                        m("Aplicar apaga o texto, as imagens e os comentários embaixo da tarja, não só cobre com preto. Letra meio coberta também sai, e o formulário XFA do campo tarjado sai junto."),
                        m("O resultado sai numa cópia “— tarjado.pdf”; o arquivo aberto não muda."),
                        m("Cor da tarja: preta, branca ou cinza. Código põe Dado pessoal, Confidencial ou Sigiloso como texto sobre a tarja (o campo continua livre)."),
                        m("“Também tirar metadados e anexos” tira autor, programa e datas do documento, das páginas e das imagens, e o EXIF das fotos (câmera, GPS)."),
                        m("Se o PDF era assinado, as assinaturas não valem na cópia tarjada."),
                    ]),
                    topico("converter", "Converter e exportar", vec![
                        t("Word, planilha, imagens, texto e mais."),
                        m("Word (.docx) e ODT, Excel (.xlsx) e CSV, apresentação (.pptx), texto, HTML e Markdown."),
                        m("Imagens: PNG, JPG, WebP, BMP, GIF, TIFF de várias páginas e SVG vetorial. Em Páginas, \"Escolher\" aceita intervalos como 1-3, 5."),
                        m("Fotos do PDF: tira as fotos de dentro do arquivo como estão (JPEG original ou WebP sem perda), sem desenhar a página."),
                        m("FeatherDocs e FeatherSheet abrem o resultado direto no app da suíte."),
                        m("Tabela do scan e Gráfico para dados: arraste em volta e os números vão para planilha."),
                        m("PDF/A para arquivamento (2b, ou 3b que guarda os anexos), Comprimir (fotos a menos dpi; scans sem cor em tons de cinza, com chave para desligar; a limpeza tira também links e marcadores que levam a página que não existe), Embutir fontes e Para a web (linearizar). Tirar pontinhos apaga o ruído solto do scan (ponto final e pingo do i ficam); Endireitar deixa reta a página escaneada torta (até 6°)."),
                    ]),
                    topico("ocr", "OCR", vec![
                        t("Texto de páginas escaneadas, sem internet."),
                        m("Converter → OCR abre a janela: escolha as páginas e clique em Reconhecer. Antes de aplicar, “Endireitar página torta” gira o scan inclinado (até 6°) e o texto invisível junto."),
                        m("Lê português e as línguas de escrita latina; o modelo vem dentro do app e nada é baixado."),
                        m("O resultado pode ser texto invisível atrás da imagem (busca e cópia passam a funcionar) ou texto editável no lugar da imagem."),
                        m("Corrija palavras clicando nelas; âmbar indica pouca certeza."),
                        m("OCR da área: arraste em volta de um trecho para ler só ele, copiar ou tornar pesquisável."),
                    ]),
                    topico("fluxos", "Fluxos em blocos", vec![
                        t("A mesma sequência em vários PDFs de uma vez."),
                        m("Converter → Fluxos em lote abre a janela de blocos."),
                        m("Entrada: arraste pastas, PDFs ou imagens para a janela, ou use o arquivo aberto. Saída: uma pasta (padrão: “processados” ao lado da entrada)."),
                        m("Um PDF danificado que só abre recuperado segue no lote, e o resultado diz quais foram, para conferir as páginas; a saída nunca grava por cima da entrada."),
                        m("Modelos prontos montam a sequência de uma vez; o modo diz se sai um arquivo por entrada, tudo junto num PDF, dividido, PNG, Word ou planilha."),
                        m("Juntar imagens: várias fotos viram um PDF com uma imagem por página."),
                        m("Blocos: girar (todas, pares, ímpares ou escolhidas), numerar, numeração Bates (segue de um arquivo para o outro), marca-d'água, cabeçalho, tirar páginas em branco, OCR, tarjar padrões, clarear fundo, limpar caderno, endireitar scan torto, tirar pontinhos, normalizar tamanho, apagar metadados, embutir fontes, comprimir, PDF/A e linearizar."),
                        m("Arraste os blocos para mudar a ordem. Para tirar: ×, Delete ou arraste para fora. Botão direito: subir, descer, duplicar, remover."),
                        m("Testar com 1 roda no primeiro arquivo sem gravar e mostra a prévia. Rodar grava todos; os originais não mudam."),
                    ]),
                    topico("scripts", "Scripts", vec![
                        t("Automatize tarefas com JavaScript."),
                        m("Converter → Script abre o editor ao lado da página."),
                        m("pdf.pages(), pdf.text(p), pdf.find(termo), pdf.addText(p, x, y, texto, tamanho), pdf.rotate(páginas, graus), pdf.deletePages(páginas), pdf.fields(), pdf.setField(nome, valor) e log(…)."),
                        m("O script não acessa arquivos nem a rede, e roda à parte: passou de 2 minutos ou de memória, ou você apertou Parar, ele é parado e o documento não muda. Ctrl+Z desfaz o que ele fez."),
                        Linha::Exemplo("for (let p = 1; p <= pdf.pages(); p++) {\n  pdf.addText(p, 500, 30, 'Pág. ' + p, 9);\n}".into()),
                    ]),
                    topico("versoes", "Versões e comparar", vec![
                        t("Versões guardadas no arquivo e diferenças."),
                        m("Converter → Versões lista as atualizações guardadas dentro do arquivo (comum em PDFs assinados); Comparar mostra o que mudou desde aquela versão. Salvar por cima grava o arquivo inteiro e as versões antigas saem dele."),
                        m("Comentar → Comparar mostra o que mudou entre o aberto e outro PDF: o que saiu, o que entrou e, junto, o que foi trocado (antes e depois); Relatório PDF… grava a lista com as páginas."),
                    ]),
                    topico("exibir", "Exibir e navegar", vec![
                        t("Zoom, leitura, apresentação e tela cheia."),
                        m("Ctrl++ e Ctrl+- mudam o zoom; Ctrl+0 volta a 100%. Ctrl+Shift+= e Ctrl+Shift+- (ou o botão de girar no rodapé) giram só a vista, de 90 em 90°, para ler uma planta deitada; o arquivo não muda (para girar de verdade, use Páginas → Girar). Na caixa do zoom dá para digitar o percentual (Enter aplica). Largura, Altura e Inteira ajustam à janela."),
                        m("Área: arraste um retângulo e ele passa a encher a tela (zoom por área)."),
                        m("Ctrl+G aceita o número da página ou o nome dela na numeração lógica (iv, A-3), sem diferenciar maiúsculas."),
                        m("Página a página (Exibir ou a barra de baixo) mostra só a página atual: a roda rola dentro dela e, chegando ao fim ou ao topo, passa para a seguinte ou a anterior; PageUp e PageDown trocam direto."),
                        m("Página escura inverte as cores para ler à noite: fotos ficam como são, mas logotipo em fundo branco e página escaneada escurecem junto. Leitura esconde as barras e deixa à mão A−/A+ (zoom), Página escura, Texto corrido (o texto da página em parágrafos, no tamanho do A−/A+, bom para tela pequena) e Ler em voz alta (a voz do sistema lê a página e segue para a próxima; para ao trocar de página você mesmo). Apresentar (F5) mostra uma página por vez em tela cheia: setas, espaço ou Page Down passam, Esc sai. Rolagem automática (Ctrl+Shift+H) desce o documento sozinha: ↓ acelera, ↑ desacelera, Esc para."),
                        m("Painéis: Miniaturas, Marcadores, Links da página, Comentários, Camadas e Anexos, na barra da direita."),
                        m("Anexos: Anexar arquivo… põe uma planilha, foto ou outro arquivo dentro do PDF (até 256 MB); a lixeira tira um anexo. Ctrl+Z desfaz."),
                        m("Links da página: para onde cada link vai; o lápis troca o destino (número = página, o resto = site ou e-mail) e a lixeira apaga."),
                        m("Camadas: as setas mudam a ordem; Juntar camadas passa o conteúdo de uma para a outra."),
                        m("Imprimir (Ctrl+P): Papel escolhe A4, Carta, Ofício/Legal, A3 ou A5 (ou deixa o da impressora); Comentários: Imprimir ou Só o documento; num formulário, Só os campos imprime só os valores preenchidos, para o formulário que já está no papel."),
                        m("Ctrl+F também procura nos campos de formulário (leva à página) e no nome e no texto dos anexos."),
                        m("Comentários: 100%, 70% e 40% mudam a opacidade de cada um. Configurações ▸ Documentos ▸ Links de sites liga ou desliga abrir o navegador pelo link."),
                        m("Configurações ▸ Documentos ▸ Reabrir as abas: abrir o FeatherPDF sem arquivo volta com os PDFs que estavam abertos, na mesma ordem (desligado por padrão)."),
                        m("Marcadores: + cria um na página atual (ou dentro do escolhido), o lápis renomeia, o elo faz o escolhido levar à página atual e a lixeira exclui (com os de dentro). A varinha, num PDF sem marcadores, cria todos pelos títulos (letra maior que o texto)."),
                        m("Clicar num marcador, num link do sumário ou num destino leva ao ponto da página para onde ele aponta, não só ao topo da página."),
                        m("As setas sobem e descem o marcador; recuar põe dentro do de cima e o outro botão tira de dentro."),
                        m("Procurar nos marcadores filtra a lista pelo título. No Ctrl+F: Maiúsculas/minúsculas, Palavra inteira, Acentos (sem ela, \"acao\" acha \"ação\"), Variações (contrato acha contratos, contratada) e salvar os achados em CSV ou num PDF (cada linha com a página, pronto para imprimir)."),
                        m("Ctrl+K pesquisa comandos pelo nome."),
                    ]),
                    topico("inspetor", "Inspetor (F12)", vec![
                        t("Objetos, fontes, problemas e desempenho."),
                        m("Desempenho mostra memória, CPU e o tempo de desenho de cada página."),
                        m("Console guarda o que o app fez nesta sessão, útil para relatar um erro."),
                        m("Preflight (Converter) aponta o que impede imprimir ou arquivar."),
                        m("Acessibilidade (aba Converter, ou Leitor de tela no Preflight) lista o que um leitor de tela precisa e o PDF não tem, e corrige ali: Criar tags (parágrafos, títulos pelo tamanho da letra, listas, figuras e campos), idioma, título na janela, descrição de figuras, campos e links, ordem do Tab. Salvar relatório grava a lista em texto."),
                    ]),
                    topico("configuracoes", "Configurações", vec![
                        t("A engrenagem no alto abre as Configurações."),
                        m("Aparência (tema) e preferências dos documentos."),
                        m("Leitor de PDF padrão ▸ Tornar padrão: no Linux os PDFs passam a abrir no FeatherPDF com dois cliques; no Windows abre a tela de Aplicativos padrão já no FeatherPDF, para escolher .pdf."),
                    ]),
                    topico("opiniao", "Enviar opinião", vec![
                        t("Conte o que ajuda, o que atrapalha ou uma ideia."),
                        m("☰ Menu ▸ Enviar opinião… (ou Configurações ▸ Sobre) abre um rascunho de e-mail ou de relato no GitHub, para você conferir e enviar; Copiar texto serve para mandar por outro caminho."),
                        m("Nada sai sozinho do computador: vão só o seu texto, a nota, a versão do app e o sistema, e nunca o PDF aberto. O app pergunta uma única vez, depois de algumas aberturas."),
                    ]),
                ],
            },
            Secao {
                id: "atalhos".into(),
                titulo: tr("Atalhos").into(),
                introducao: tr("Teclas do FeatherPDF e da suíte FeatherWorks.").into(),
                topicos: vec![
                    topico("globais", "Janelas e painéis", vec![
                        t("Ajuda, inspetor, faixa, comandos e tela cheia."),
                        a("Ajuda pesquisável", "F1"),
                        a("Inspetor e desempenho", "F12"),
                        a("Recolher ou expandir a faixa", "Ctrl+F1"),
                        a("Pesquisar comandos", "Ctrl+K"),
                        a("Tela cheia", "F11"),
                        a("Apresentar", "F5"),
                        a("Rolagem automática", "Ctrl+Shift+H"),
                        a("Fechar painel ou cancelar", "Esc"),
                    ]),
                    topico("teclas-arquivos", "Arquivos e abas", vec![
                        t("Novo, abrir, salvar, imprimir e trocar de aba."),
                        a("Novo PDF A4", "Ctrl+N"),
                        a("Juntar arquivos", "Ctrl+J"),
                        a("Abrir PDF", "Ctrl+O"),
                        a("Salvar", "Ctrl+S"),
                        a("Salvar como", "Ctrl+Shift+S"),
                        a("Imprimir", "Ctrl+P"),
                        a("Fechar documento", "Ctrl+W"),
                        a("Reabrir o documento fechado", "Ctrl+Shift+T"),
                        a("Próxima aba", "Ctrl+Tab"),
                        a("Aba anterior", "Ctrl+Shift+Tab"),
                    ]),
                    topico("teclas-editar", "Editar", vec![
                        t("Desfazer, localizar, copiar, colar e mover."),
                        a("Desfazer", "Ctrl+Z"),
                        a("Refazer", "Ctrl+Y / Ctrl+Shift+Z"),
                        a("Localizar", "Ctrl+F"),
                        a("Localizar e substituir", "Ctrl+H"),
                        a("Copiar texto, linhas ou imagem escolhidas", "Ctrl+C"),
                        a("Colar imagem ou texto", "Ctrl+V"),
                        a("Mover objeto (Shift: 10 pt)", "Setas"),
                        a("Excluir objeto ou página escolhida", "Delete"),
                        a("Escolher todas as páginas (Organizar)", "Ctrl+A"),
                    ]),
                    topico("teclas-exibir", "Navegar e zoom", vec![
                        t("Páginas, zoom e medidas."),
                        a("Página anterior", "PageUp"),
                        a("Próxima página", "PageDown"),
                        a("Primeira / última página", "Home / End"),
                        a("Página anterior / próxima (página a página e duas páginas)", "← / →"),
                        a("Ir para a página (também na leitura e na apresentação)", "Ctrl+G"),
                        a("Na apresentação: ir para a página N (digite o número)", "N + Enter"),
                        a("Voltar de onde veio (link, marcador, busca)", "Alt+←"),
                        a("Ir de novo para onde voltou", "Alt+→"),
                        a("Próximo / anterior comentário", "Alt+↓ / Alt+↑"),
                        a("Aumentar zoom", "Ctrl++"),
                        a("Diminuir zoom", "Ctrl+-"),
                        a("Zoom 100%", "Ctrl+0"),
                        a("Girar a vista (só na tela)", "Ctrl+Shift+= / Ctrl+Shift+-"),
                        a("Terminar medida / desfazer ponto", "Enter / Backspace"),
                    ]),
                ],
            },
        ],
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn ajuda_f1_e_f12_compartilhada() {
        let c = modelo();
        for termo in ["F1", "F12", "salvar", "tarja", "OCR", "fluxos", "senha", "assinatura"] {
            assert!(c.quantidade_encontrada(termo) > 0, "{termo}");
        }
    }

    #[test]
    fn resumo_dos_cartoes_cabe() {
        // O cartão corta em 84 letras; acima de ~48 o resumo passa da borda quando o título ocupa duas linhas.
        for t in &modelo().secoes[0].topicos {
            let Some(Linha::Texto(r)) = t.linhas.first() else { panic!("{} sem resumo", t.id) };
            assert!(r.chars().count() <= 48, "{}: {} letras", t.id, r.chars().count());
        }
    }
}
